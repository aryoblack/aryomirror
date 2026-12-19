use std::sync::{Arc, Mutex};

use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc};
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::Message;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use crate::core::AppResult;
use crate::engine::scrcpy::protocol::VideoPacket;
use crate::engine::stream::{DEFAULT_FRAME_QUEUE_CAPACITY, LOOPBACK_BIND_HOST};

pub const BINARY_FRAME_HEADER_LEN: usize = 13;
pub const FLAG_CONFIG: u8 = 0x01;
pub const FLAG_KEYFRAME: u8 = 0x02;

const MAX_CACHED_GOP_FRAMES: usize = 30;
const MAX_CACHED_GOP_BYTES: usize = 2 * 1024 * 1024; // 2 MiB safety cap

/// Encodes a `VideoPacket` into AryoMirror's compact 13-byte binary frame format:
/// [flags: u8][pts_us: u64 BE][payload_len: u32 BE][payload...]
pub fn encode_video_frame(pkt: &VideoPacket) -> Vec<u8> {
    let mut flags = 0u8;
    if pkt.header.is_config {
        flags |= FLAG_CONFIG;
    }
    if pkt.header.is_keyframe {
        flags |= FLAG_KEYFRAME;
    }

    let len = pkt.payload.len() as u32;
    let mut buf = Vec::with_capacity(BINARY_FRAME_HEADER_LEN + pkt.payload.len());
    buf.push(flags);
    buf.extend_from_slice(&pkt.header.pts_us.to_be_bytes());
    buf.extend_from_slice(&len.to_be_bytes());
    buf.extend_from_slice(&pkt.payload);
    buf
}

fn extract_query_token(uri: &str) -> Option<String> {
    let (_, query) = uri.split_once('?')?;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == "token" {
                return Some(v.to_string());
            }
        }
    }
    None
}

#[derive(Default)]
struct StreamCache {
    seq: u64,
    config: Option<Vec<u8>>,
    keyframe: Option<Vec<u8>>,
    deltas: Vec<Vec<u8>>,
    deltas_bytes: usize,
    deltas_complete: bool,
}

struct StreamSnapshot {
    after_seq: u64,
    frames: Vec<Vec<u8>>,
}

impl StreamCache {
    fn push(&mut self, pkt: &VideoPacket, encoded: Vec<u8>, cache_gop: bool) -> u64 {
        self.seq += 1;

        if pkt.header.is_config {
            self.config = Some(encoded);
            if cache_gop {
                self.keyframe = None;
                self.deltas.clear();
                self.deltas_bytes = 0;
                self.deltas_complete = false;
            }
        } else if cache_gop {
            if pkt.header.is_keyframe {
                self.keyframe = Some(encoded);
                self.deltas.clear();
                self.deltas_bytes = 0;
                self.deltas_complete = true;
            } else if self.deltas_complete {
                if self.deltas.len() < MAX_CACHED_GOP_FRAMES
                    && self.deltas_bytes + encoded.len() <= MAX_CACHED_GOP_BYTES
                {
                    self.deltas_bytes += encoded.len();
                    self.deltas.push(encoded);
                } else {
                    self.deltas.clear();
                    self.deltas_bytes = 0;
                    self.deltas_complete = false;
                }
            }
        }

        self.seq
    }

    fn snapshot(&self, cache_gop: bool) -> StreamSnapshot {
        let mut frames = Vec::new();
        if let Some(cfg) = &self.config {
            frames.push(cfg.clone());
        }
        if cache_gop {
            if let Some(kf) = &self.keyframe {
                frames.push(kf.clone());
                if self.deltas_complete {
                    for d in &self.deltas {
                        frames.push(d.clone());
                    }
                }
            }
        }
        StreamSnapshot {
            after_seq: self.seq,
            frames,
        }
    }
}

/// Starts an authenticated loopback (`127.0.0.1:0`) WebSocket server that broadcasts
/// encoded binary frames from `rx` until `cancel` is triggered.
///
/// When `cache_gop` is `true` (used for video streams), the server retains the latest
/// SPS/PPS config packet, IDR keyframe, and bounded subsequent P-frames so clients
/// connecting after the stream started (common over Wi-Fi) render immediately without
/// staying black while waiting for the next keyframe.
pub async fn start_loopback_ws_server(
    mut rx: mpsc::Receiver<VideoPacket>,
    expected_token: String,
    cancel: CancellationToken,
    cache_gop: bool,
) -> AppResult<u16> {
    let bind_addr = format!("{}:0", LOOPBACK_BIND_HOST);
    let listener = TcpListener::bind(&bind_addr).await?;
    let port = listener.local_addr()?.port();

    let (bcast_tx, _) = broadcast::channel::<(u64, Vec<u8>)>(DEFAULT_FRAME_QUEUE_CAPACITY);
    let cache = Arc::new(Mutex::new(StreamCache::default()));

    // Task 1: Read packets from bounded mpsc, update GOP cache, and broadcast sequenced frames
    let pump_tx = bcast_tx.clone();
    let pump_cache = Arc::clone(&cache);
    let pump_cancel = cancel.clone();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = pump_cancel.cancelled() => break,
                maybe_pkt = rx.recv() => {
                    let Some(pkt) = maybe_pkt else { break };
                    let encoded = encode_video_frame(&pkt);
                    let seq = {
                        let Ok(mut guard) = pump_cache.lock() else { break };
                        let seq = guard.push(&pkt, encoded.clone(), cache_gop);
                        let _ = pump_tx.send((seq, encoded));
                        seq
                    };
                    let _ = seq;
                }
            }
        }
    });

    // Task 2: Accept authenticated loopback WebSocket clients
    let accept_cancel = cancel.clone();
    tokio::spawn(async move {
        info!(port = port, cache_gop = cache_gop, "Loopback binary WebSocket server listening");
        loop {
            tokio::select! {
                _ = accept_cancel.cancelled() => {
                    debug!(port = port, "Loopback WebSocket server shutting down");
                    break;
                }
                accept_res = listener.accept() => {
                    match accept_res {
                        Ok((stream, peer)) => {
                            let _ = stream.set_nodelay(true);
                            let token = expected_token.clone();
                            let bcast = bcast_tx.clone();
                            let client_cache = Arc::clone(&cache);
                            let client_cancel = accept_cancel.clone();
                            tokio::spawn(async move {
                                handle_ws_client(
                                    stream,
                                    peer.to_string(),
                                    token,
                                    bcast,
                                    client_cache,
                                    cache_gop,
                                    client_cancel,
                                ).await;
                            });
                        }
                        Err(e) => {
                            warn!(error = %e, "Loopback WebSocket accept error");
                            break;
                        }
                    }
                }
            }
        }
    });

    Ok(port)
}

async fn handle_ws_client(
    stream: TcpStream,
    peer: String,
    expected_token: String,
    bcast_tx: broadcast::Sender<(u64, Vec<u8>)>,
    cache: Arc<Mutex<StreamCache>>,
    cache_gop: bool,
    cancel: CancellationToken,
) {
    let ws_stream = match tokio_tungstenite::accept_hdr_async(
        stream,
        |req: &Request, res: Response| -> Result<Response, ErrorResponse> {
            let supplied = extract_query_token(&req.uri().to_string());
            if supplied.as_deref() == Some(expected_token.as_str()) {
                Ok(res)
            } else {
                let mut err = ErrorResponse::new(Some("Unauthorized stream token".to_string()));
                *err.status_mut() = StatusCode::UNAUTHORIZED;
                Err(err)
            }
        },
    )
    .await
    {
        Ok(ws) => ws,
        Err(e) => {
            warn!(peer = %peer, error = %e, "WebSocket handshake rejected or failed");
            return;
        }
    };

    debug!(peer = %peer, "Authenticated WebSocket client connected");
    let (mut ws_sink, mut ws_source) = ws_stream.split();

    // Subscribe and snapshot atomically under the cache mutex so no keyframe or delta is lost
    // or duplicated between the cached replay and the live broadcast channel.
    let (mut rx, snapshot) = {
        let Ok(guard) = cache.lock() else { return };
        (bcast_tx.subscribe(), guard.snapshot(cache_gop))
    };

    for frame in snapshot.frames {
        if ws_sink.send(Message::Binary(frame)).await.is_err() {
            return;
        }
    }

    let mut last_seq = snapshot.after_seq;

    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                let _ = ws_sink.close().await;
                break;
            }
            incoming = ws_source.next() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Ping(p))) => {
                        if ws_sink.send(Message::Pong(p)).await.is_err() {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            frame_res = rx.recv() => {
                match frame_res {
                    Ok((seq, frame)) => {
                        if seq <= last_seq {
                            continue;
                        }
                        last_seq = seq;
                        if ws_sink.send(Message::Binary(frame)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(skipped)) => {
                        debug!(skipped = skipped, "WebSocket client lagged; skipped frames");
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }

    debug!(peer = %peer, "WebSocket client disconnected");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::scrcpy::protocol::PacketHeader;

    #[test]
    fn encodes_binary_video_frame_header() {
        let pkt = VideoPacket {
            header: PacketHeader {
                pts_us: 987_654,
                is_config: false,
                is_keyframe: true,
                packet_size: 4,
            },
            payload: vec![0xDE, 0xAD, 0xBE, 0xEF],
        };

        let encoded = encode_video_frame(&pkt);
        assert_eq!(encoded.len(), 17);
        assert_eq!(encoded[0], FLAG_KEYFRAME);
        assert_eq!(
            u64::from_be_bytes(encoded[1..9].try_into().unwrap()),
            987_654
        );
        assert_eq!(u32::from_be_bytes(encoded[9..13].try_into().unwrap()), 4);
        assert_eq!(&encoded[13..], &[0xDE, 0xAD, 0xBE, 0xEF]);
    }

    #[tokio::test]
    async fn loopback_ws_rejects_bad_token_and_streams_to_valid_token() {
        let (tx, rx) = mpsc::channel(8);
        let cancel = CancellationToken::new();
        let token = "secret-session-token-123".to_string();

        let port = start_loopback_ws_server(rx, token.clone(), cancel.clone(), true)
            .await
            .unwrap();

        // 1. Unauthorized token must fail handshake
        let bad_url = format!("ws://127.0.0.1:{}/?token=wrong", port);
        let bad_res = tokio_tungstenite::connect_async(&bad_url).await;
        assert!(bad_res.is_err());

        // 2. Authorized token connects and receives binary frame
        let ok_url = format!("ws://127.0.0.1:{}/?token={}", port, token);
        let (mut ws, _) = tokio_tungstenite::connect_async(&ok_url).await.unwrap();

        tx.send(VideoPacket {
            header: PacketHeader {
                pts_us: 42,
                is_config: true,
                is_keyframe: false,
                packet_size: 3,
            },
            payload: vec![1, 2, 3],
        })
        .await
        .unwrap();

        let msg = ws.next().await.unwrap().unwrap();
        match msg {
            Message::Binary(bytes) => {
                assert_eq!(bytes[0], FLAG_CONFIG);
                assert_eq!(&bytes[13..], &[1, 2, 3]);
            }
            other => panic!("Expected binary message, got {:?}", other),
        }

        cancel.cancel();
    }

    #[tokio::test]
    async fn late_video_client_receives_cached_config_keyframe_and_delta() {
        let (tx, rx) = mpsc::channel(8);
        let cancel = CancellationToken::new();
        let token = "late-join-token".to_string();

        let port = start_loopback_ws_server(rx, token.clone(), cancel.clone(), true)
            .await
            .unwrap();

        // Send config, keyframe, and delta BEFORE any client connects
        tx.send(VideoPacket {
            header: PacketHeader {
                pts_us: 0,
                is_config: true,
                is_keyframe: false,
                packet_size: 2,
            },
            payload: vec![0xAA, 0xBB],
        })
        .await
        .unwrap();
        tx.send(VideoPacket {
            header: PacketHeader {
                pts_us: 100,
                is_config: false,
                is_keyframe: true,
                packet_size: 2,
            },
            payload: vec![0x11, 0x22],
        })
        .await
        .unwrap();
        tx.send(VideoPacket {
            header: PacketHeader {
                pts_us: 200,
                is_config: false,
                is_keyframe: false,
                packet_size: 2,
            },
            payload: vec![0x33, 0x44],
        })
        .await
        .unwrap();

        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        let ok_url = format!("ws://127.0.0.1:{}/?token={}", port, token);
        let (mut ws, _) = tokio_tungstenite::connect_async(&ok_url).await.unwrap();

        let m1 = ws.next().await.unwrap().unwrap();
        let m2 = ws.next().await.unwrap().unwrap();
        let m3 = ws.next().await.unwrap().unwrap();

        match (m1, m2, m3) {
            (Message::Binary(b1), Message::Binary(b2), Message::Binary(b3)) => {
                assert_eq!(b1[0], FLAG_CONFIG);
                assert_eq!(&b1[13..], &[0xAA, 0xBB]);
                assert_eq!(b2[0], FLAG_KEYFRAME);
                assert_eq!(&b2[13..], &[0x11, 0x22]);
                assert_eq!(b3[0], 0);
                assert_eq!(&b3[13..], &[0x33, 0x44]);
            }
            _ => panic!("Expected three cached binary frames"),
        }

        cancel.cancel();
    }
}
