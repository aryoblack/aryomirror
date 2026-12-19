use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::core::{AppError, AppResult};
use crate::engine::scrcpy::control::{serialize_control_message, ControlMessage};
use crate::engine::scrcpy::deploy::{
    build_server_shell_args, generate_scid, push_server_to_device, remove_adb_forward,
    resolve_and_verify_server_binary, setup_adb_forward, ScrcpyLaunchConfig,
};
use crate::engine::scrcpy::mp4_muxer::Mp4Muxer;
use crate::utils::hidden_tokio_command;
use crate::engine::scrcpy::protocol::{
    read_audio_codec_meta, read_device_meta, read_dummy_byte, read_video_codec_meta,
    read_video_packet, AudioCodec, VideoCodec, VideoPacket,
};
use crate::engine::stream::DEFAULT_FRAME_QUEUE_CAPACITY;
use crate::security::validate_device_serial;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrcpySessionInfo {
    pub session_id: String,
    pub serial: String,
    pub device_name: String,
    pub codec: VideoCodec,
    pub width: u32,
    pub height: u32,
    pub local_port: u16,
    pub ws_port: u16,
    pub audio_ws_port: u16,
    pub audio_codec: Option<String>,
    pub stream_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrcpySessionStats {
    pub session_id: String,
    pub serial: String,
    pub packets_received: u64,
    pub bytes_received: u64,
    pub active: bool,
    pub last_error: Option<String>,
}

pub struct RecordingSink {
    pub file_path: PathBuf,
    pub muxer: Mp4Muxer,
    pub bytes_written: u64,
    pub started_at: Instant,
    pub wrote_config: bool,
}

pub struct ActiveScrcpySession {
    pub info: ScrcpySessionInfo,
    pub cancel_token: CancellationToken,
    pub packets_received: Arc<AtomicU64>,
    pub bytes_received: Arc<AtomicU64>,
    pub control_tx: Option<mpsc::Sender<ControlMessage>>,
    pub recording_sink: Arc<Mutex<Option<RecordingSink>>>,
    pub cached_config_payload: Arc<Mutex<Option<Vec<u8>>>>,
    pub last_error: Arc<Mutex<Option<String>>>,
}

fn allocate_ephemeral_loopback_port() -> AppResult<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    Ok(listener.local_addr()?.port())
}

/// Starts a scrcpy v2.7 server session on `serial`, performs the protocol handshake,
/// and spawns an isolated video packet demuxer loop.
pub async fn start_scrcpy_session(
    adb_path: &str,
    serial: &str,
    config: ScrcpyLaunchConfig,
) -> AppResult<(
    ActiveScrcpySession,
    mpsc::Receiver<VideoPacket>,
    Option<mpsc::Receiver<VideoPacket>>,
)> {
    let valid_serial = validate_device_serial(serial)?.to_string();
    let server_bin = resolve_and_verify_server_binary()?;
    let scid = generate_scid();
    let local_port = allocate_ephemeral_loopback_port()?;
    let session_id = Uuid::new_v4().to_string();

    push_server_to_device(adb_path, &valid_serial, &server_bin)?;
    setup_adb_forward(adb_path, &valid_serial, local_port, &scid)?;

    let shell_args = build_server_shell_args(&scid, &config);
    let mut cmd = hidden_tokio_command(adb_path);
    cmd.arg("-s")
        .arg(&valid_serial)
        .arg("shell")
        .args(&shell_args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            remove_adb_forward(adb_path, &valid_serial, local_port);
            return Err(AppError::Io(e));
        }
    };

    let (mut stream, audio_stream_opt, control_stream_opt, device_name, codec_meta, audio_codec) =
        match connect_and_handshake(local_port, config.audio, config.control, &mut child).await {
            Ok(res) => res,
            Err(err) => {
                let _ = child.kill().await;
                remove_adb_forward(adb_path, &valid_serial, local_port);
                return Err(err);
            }
        };

    info!(
        session_id = %session_id,
        serial = %valid_serial,
        device_name = %device_name,
        codec = %codec_meta.codec.as_str(),
        audio_codec = ?audio_codec.as_ref().map(|c| c.as_str()),
        width = codec_meta.width,
        height = codec_meta.height,
        "scrcpy v2.7 handshake succeeded"
    );

    let info = ScrcpySessionInfo {
        session_id: session_id.clone(),
        serial: valid_serial.clone(),
        device_name,
        codec: codec_meta.codec,
        width: codec_meta.width,
        height: codec_meta.height,
        local_port,
        ws_port: 0,
        audio_ws_port: 0,
        audio_codec: audio_codec.filter(AudioCodec::is_supported).map(|c| c.as_str().to_string()),
        stream_token: String::new(),
    };

    let cancel_token = CancellationToken::new();
    let last_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

    // Separate audio demuxer task (decoupled from video pipeline)
    let audio_rx = if let Some(mut a_stream) = audio_stream_opt {
        if info.audio_codec.is_some() {
            let (a_tx, a_rx) = mpsc::channel::<VideoPacket>(64);
            let a_cancel = cancel_token.clone();
            let a_sid = session_id.clone();
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = a_cancel.cancelled() => break,
                        pkt_res = read_video_packet(&mut a_stream) => {
                            match pkt_res {
                                Ok(pkt) => {
                                    if let Err(mpsc::error::TrySendError::Closed(_)) = a_tx.try_send(pkt) {
                                        break;
                                    }
                                }
                                Err(e) => {
                                    warn!(session_id = %a_sid, error = %e, "scrcpy audio stream ended");
                                    break;
                                }
                            }
                        }
                    }
                }
            });
            Some(a_rx)
        } else {
            None
        }
    } else {
        None
    };

    // Drain child stderr so the OS pipe buffer never fills up and capture diagnostics
    if let Some(mut stderr) = child.stderr.take() {
        let stderr_sid = session_id.clone();
        let stderr_cancel = cancel_token.clone();
        let stderr_err = Arc::clone(&last_error);
        tokio::spawn(async move {
            let mut buf = [0u8; 1024];
            loop {
                tokio::select! {
                    _ = stderr_cancel.cancelled() => break,
                    res = stderr.read(&mut buf) => {
                        match res {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                let msg = String::from_utf8_lossy(&buf[..n]);
                                let trimmed = msg.trim();
                                if !trimmed.is_empty() {
                                    warn!(session_id = %stderr_sid, stderr = %trimmed, "scrcpy-server stderr");
                                    if is_fatal_server_stderr(trimmed) {
                                        if let Ok(mut guard) = stderr_err.lock() {
                                            *guard = Some(format!("scrcpy-server: {}", trimmed));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });
    }

    let control_tx = if let Some(ctrl_stream) = control_stream_opt {
        let (mut ctrl_read, mut ctrl_write) = ctrl_stream.into_split();
        let (c_tx, mut c_rx) = mpsc::channel::<ControlMessage>(64);

        // Reader task: drain device messages sent back by scrcpy-server on the control socket
        let ctrl_read_cancel = cancel_token.clone();
        let ctrl_read_sid = session_id.clone();
        let ctrl_read_err = Arc::clone(&last_error);
        tokio::spawn(async move {
            let mut buf = [0u8; 1024];
            loop {
                tokio::select! {
                    _ = ctrl_read_cancel.cancelled() => break,
                    res = ctrl_read.read(&mut buf) => {
                        match res {
                            Ok(0) => {
                                warn!(session_id = %ctrl_read_sid, "Control socket closed by device");
                                if let Ok(mut guard) = ctrl_read_err.lock() {
                                    if guard.is_none() {
                                        *guard = Some("Control socket closed by device".to_string());
                                    }
                                }
                                break;
                            }
                            Err(e) => {
                                warn!(session_id = %ctrl_read_sid, error = %e, "Control socket read error");
                                if let Ok(mut guard) = ctrl_read_err.lock() {
                                    if guard.is_none() {
                                        *guard = Some(format!("Control socket read error: {}", e));
                                    }
                                }
                                break;
                            }
                            Ok(_) => {
                                // Drain incoming device messages (clipboard/ack) to keep socket healthy
                            }
                        }
                    }
                }
            }
        });

        // Writer task: serialize and flush control messages to the Android device
        let ctrl_cancel = cancel_token.clone();
        let ctrl_sid = session_id.clone();
        let ctrl_write_err = Arc::clone(&last_error);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = ctrl_cancel.cancelled() => break,
                    maybe_msg = c_rx.recv() => {
                        let Some(msg) = maybe_msg else { break };
                        let bytes = serialize_control_message(&msg);
                        if let Err(e) = ctrl_write.write_all(&bytes).await {
                            warn!(session_id = %ctrl_sid, error = %e, "Control socket write failed");
                            if let Ok(mut guard) = ctrl_write_err.lock() {
                                *guard = Some(format!("Control socket write failed: {}", e));
                            }
                            ctrl_cancel.cancel();
                            break;
                        }
                        if let Err(e) = ctrl_write.flush().await {
                            warn!(session_id = %ctrl_sid, error = %e, "Control socket flush failed");
                            if let Ok(mut guard) = ctrl_write_err.lock() {
                                *guard = Some(format!("Control socket flush failed: {}", e));
                            }
                            ctrl_cancel.cancel();
                            break;
                        }
                    }
                }
            }
        });
        Some(c_tx)
    } else {
        None
    };

    let task_token = cancel_token.clone();
    let packets_received = Arc::new(AtomicU64::new(0));
    let bytes_received = Arc::new(AtomicU64::new(0));
    let pkts_counter = Arc::clone(&packets_received);
    let bytes_counter = Arc::clone(&bytes_received);
    let recording_sink: Arc<Mutex<Option<RecordingSink>>> = Arc::new(Mutex::new(None));
    let cached_config_payload: Arc<Mutex<Option<Vec<u8>>>> = Arc::new(Mutex::new(None));
    let task_rec = Arc::clone(&recording_sink);
    let task_cfg = Arc::clone(&cached_config_payload);
    let task_err = Arc::clone(&last_error);
    let adb_owned = adb_path.to_string();

    let (tx, rx) = mpsc::channel::<VideoPacket>(DEFAULT_FRAME_QUEUE_CAPACITY);

    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = task_token.cancelled() => {
                    info!(session_id = %session_id, "scrcpy session cancelled");
                    break;
                }
                pkt_res = read_video_packet(&mut stream) => {
                    match pkt_res {
                        Ok(pkt) => {
                            pkts_counter.fetch_add(1, Ordering::Relaxed);
                            bytes_counter.fetch_add(pkt.payload.len() as u64, Ordering::Relaxed);

                            if pkt.header.is_config {
                                if let Ok(mut cfg_guard) = task_cfg.lock() {
                                    *cfg_guard = Some(pkt.payload.clone());
                                }
                            }

                            if let Ok(mut rec_guard) = task_rec.lock() {
                                if let Some(sink) = rec_guard.as_mut() {
                                    if !sink.wrote_config && !pkt.header.is_config {
                                        if let Ok(cfg_guard) = task_cfg.lock() {
                                            if let Some(cfg) = cfg_guard.as_ref() {
                                                let _ = sink.muxer.write_packet(true, false, 0, cfg);
                                            }
                                        }
                                        sink.wrote_config = true;
                                    } else if pkt.header.is_config {
                                        sink.wrote_config = true;
                                    }

                                    if sink
                                        .muxer
                                        .write_packet(
                                            pkt.header.is_config,
                                            pkt.header.is_keyframe,
                                            pkt.header.pts_us,
                                            &pkt.payload,
                                        )
                                        .is_ok()
                                    {
                                        sink.bytes_written += pkt.payload.len() as u64;
                                    }
                                }
                            }

                            // Bounded channel: drop non-blocking if consumer is not attached yet
                            if let Err(mpsc::error::TrySendError::Closed(_)) = tx.try_send(pkt) {
                                break;
                            }
                        }
                        Err(e) => {
                            warn!(session_id = %session_id, error = %e, "scrcpy video stream ended");
                            if let Ok(mut guard) = task_err.lock() {
                                if guard.is_none() {
                                    *guard = Some(format!("Video stream ended: {}", e));
                                }
                            }
                            break;
                        }
                    }
                }
            }
        }

        task_token.cancel();
        let _ = child.kill().await;
        remove_adb_forward(&adb_owned, &valid_serial, local_port);
        info!(session_id = %session_id, "scrcpy session resources cleaned up");
    });

    Ok((
        ActiveScrcpySession {
            info,
            cancel_token,
            packets_received,
            bytes_received,
            control_tx,
            recording_sink,
            cached_config_payload,
            last_error,
        },
        rx,
        audio_rx,
    ))
}

async fn connect_and_handshake(
    local_port: u16,
    enable_audio: bool,
    enable_control: bool,
    child: &mut tokio::process::Child,
) -> AppResult<(
    TcpStream,
    Option<TcpStream>,
    Option<TcpStream>,
    String,
    crate::engine::scrcpy::protocol::VideoCodecMeta,
    Option<AudioCodec>,
)> {
    let addr = format!("127.0.0.1:{}", local_port);

    for _ in 0..50 {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(AppError::Internal(format!(
                "scrcpy-server process exited prematurely with status {}",
                status
            )));
        }

        if let Ok(mut video_stream) = TcpStream::connect(&addr).await {
            let _ = video_stream.set_nodelay(true);
            if let Ok(Ok(_dummy)) =
                tokio::time::timeout(Duration::from_millis(500), read_dummy_byte(&mut video_stream))
                    .await
            {
                // scrcpy v2.7 socket accept order with tunnel_forward=true:
                // 1. Video, 2. Audio (if enabled), 3. Control (if enabled)
                let audio_stream = if enable_audio {
                    let aud = tokio::time::timeout(
                        Duration::from_secs(3),
                        TcpStream::connect(&addr),
                    )
                    .await
                    .map_err(|_| {
                        AppError::Internal("Timed out opening scrcpy audio socket".to_string())
                    })??;
                    let _ = aud.set_nodelay(true);
                    Some(aud)
                } else {
                    None
                };

                let control_stream = if enable_control {
                    let ctrl = tokio::time::timeout(
                        Duration::from_secs(3),
                        TcpStream::connect(&addr),
                    )
                    .await
                    .map_err(|_| {
                        AppError::Internal("Timed out opening scrcpy control socket".to_string())
                    })??;
                    let _ = ctrl.set_nodelay(true);
                    Some(ctrl)
                } else {
                    None
                };

                let dev_meta = tokio::time::timeout(
                    Duration::from_secs(5),
                    read_device_meta(&mut video_stream),
                )
                .await
                .map_err(|_| {
                    AppError::Internal("Timed out reading scrcpy device metadata".to_string())
                })??;

                let codec_meta = tokio::time::timeout(
                    Duration::from_secs(5),
                    read_video_codec_meta(&mut video_stream),
                )
                .await
                .map_err(|_| {
                    AppError::Internal("Timed out reading scrcpy video codec metadata".to_string())
                })??;

                let mut audio_codec = None;
                let mut ready_audio_stream = audio_stream;
                if let Some(ref mut a_stream) = ready_audio_stream {
                    match tokio::time::timeout(
                        Duration::from_secs(3),
                        read_audio_codec_meta(a_stream),
                    )
                    .await
                    {
                        Ok(Ok(ac)) => {
                            if ac.is_supported() {
                                audio_codec = Some(ac);
                            } else {
                                ready_audio_stream = None;
                            }
                        }
                        _ => {
                            ready_audio_stream = None;
                        }
                    }
                }

                return Ok((
                    video_stream,
                    ready_audio_stream,
                    control_stream,
                    dev_meta.device_name,
                    codec_meta,
                    audio_codec,
                ));
            }
        }

        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    error!(port = local_port, "Timed out waiting for scrcpy-server handshake");
    Err(AppError::Internal(
        "Timed out waiting for scrcpy-server socket handshake".to_string(),
    ))
}

fn is_fatal_server_stderr(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("error:")
        || lower.contains("exception")
        || lower.contains("stack corruption")
        || lower.contains("aborted")
        || lower.contains("fatal")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_non_fatal_server_warnings() {
        assert!(!is_fatal_server_stderr(
            "[server] WARN: Could not get initial audio timestamp"
        ));
        assert!(!is_fatal_server_stderr("[server] INFO: Device: Samsung"));
        assert!(is_fatal_server_stderr(
            "[server] ERROR: Exception on thread main"
        ));
        assert!(is_fatal_server_stderr(
            "stack corruption detected (-fstack-protector)"
        ));
    }
}
