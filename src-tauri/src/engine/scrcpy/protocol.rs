use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt};

use crate::core::{AppError, AppResult};

/// Pinned Genymobile/scrcpy server version.
pub const SCRCPY_SERVER_VERSION: &str = "2.7";
pub const SCRCPY_SERVER_SHA256: &str =
    "a23c5659f36c260f105c022d27bcb3eafffa26070e7baa9eda66d01377a1adba";
pub const SCRCPY_UPSTREAM_REPO: &str = "https://github.com/Genymobile/scrcpy";
pub const SCRCPY_LICENSE: &str = "Apache-2.0";

pub const DEVICE_NAME_FIELD_LENGTH: usize = 64;
pub const VIDEO_CODEC_META_LENGTH: usize = 12;
pub const PACKET_HEADER_LENGTH: usize = 12;
pub const MAX_PACKET_SIZE: usize = 16 * 1024 * 1024; // 16 MiB safety cap

pub const SC_PACKET_FLAG_CONFIG: u64 = 1u64 << 63;
pub const SC_PACKET_FLAG_KEY_FRAME: u64 = 1u64 << 62;
pub const SC_PACKET_PTS_MASK: u64 = SC_PACKET_FLAG_KEY_FRAME - 1;

pub const CODEC_ID_H264: u32 = 0x6832_3634; // "h264"
pub const CODEC_ID_H265: u32 = 0x6832_3635; // "h265"
pub const CODEC_ID_AV1: u32 = 0x0061_7631; // "av1"
pub const CODEC_ID_OPUS: u32 = 0x6f70_7573; // "opus"
pub const CODEC_ID_AAC: u32 = 0x0061_6163; // "aac"
pub const CODEC_ID_FLAC: u32 = 0x666c_6163; // "flac"
pub const CODEC_ID_RAW: u32 = 0x0072_6177; // "raw"

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioCodec {
    Opus,
    Aac,
    Flac,
    Raw,
    Unknown(u32),
}

impl AudioCodec {
    pub fn from_codec_id(id: u32) -> Self {
        match id {
            CODEC_ID_OPUS => Self::Opus,
            CODEC_ID_AAC => Self::Aac,
            CODEC_ID_FLAC => Self::Flac,
            CODEC_ID_RAW => Self::Raw,
            other => Self::Unknown(other),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Opus => "opus",
            Self::Aac => "aac",
            Self::Flac => "flac",
            Self::Raw => "raw",
            Self::Unknown(_) => "unknown",
        }
    }

    pub fn is_supported(&self) -> bool {
        matches!(self, Self::Opus | Self::Aac | Self::Flac | Self::Raw)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VideoCodec {
    H264,
    H265,
    Av1,
    Unknown(u32),
}

impl VideoCodec {
    pub fn from_codec_id(id: u32) -> Self {
        match id {
            CODEC_ID_H264 => Self::H264,
            CODEC_ID_H265 => Self::H265,
            CODEC_ID_AV1 => Self::Av1,
            other => Self::Unknown(other),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::H264 => "h264",
            Self::H265 => "h265",
            Self::Av1 => "av1",
            Self::Unknown(_) => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceMeta {
    pub device_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoCodecMeta {
    pub codec: VideoCodec,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketHeader {
    pub pts_us: u64,
    pub is_config: bool,
    pub is_keyframe: bool,
    pub packet_size: u32,
}

#[derive(Debug, Clone)]
pub struct VideoPacket {
    pub header: PacketHeader,
    pub payload: Vec<u8>,
}

/// Parses the 64-byte null-padded UTF-8 device name sent by scrcpy-server.
pub fn parse_device_meta(buf: &[u8; DEVICE_NAME_FIELD_LENGTH]) -> DeviceMeta {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    let device_name = String::from_utf8_lossy(&buf[..end]).trim().to_string();
    DeviceMeta { device_name }
}

/// Parses the 12-byte big-endian video codec header (codec_id, width, height).
pub fn parse_video_codec_meta(buf: &[u8; VIDEO_CODEC_META_LENGTH]) -> AppResult<VideoCodecMeta> {
    let codec_id = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
    let width = u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]);
    let height = u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]);

    if width == 0 || height == 0 {
        return Err(AppError::Internal(format!(
            "Invalid video dimensions received from scrcpy server: {}x{}",
            width, height
        )));
    }

    Ok(VideoCodecMeta {
        codec: VideoCodec::from_codec_id(codec_id),
        width,
        height,
    })
}

/// Parses a 12-byte big-endian scrcpy v2.7 packet header.
pub fn parse_packet_header(buf: &[u8; PACKET_HEADER_LENGTH]) -> AppResult<PacketHeader> {
    let pts_and_flags = u64::from_be_bytes([
        buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
    ]);
    let packet_size = u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]);

    if (packet_size as usize) > MAX_PACKET_SIZE {
        return Err(AppError::Internal(format!(
            "scrcpy packet size {} exceeds safety cap {}",
            packet_size, MAX_PACKET_SIZE
        )));
    }

    let is_config = (pts_and_flags & SC_PACKET_FLAG_CONFIG) != 0;
    let is_keyframe = (pts_and_flags & SC_PACKET_FLAG_KEY_FRAME) != 0;
    let pts_us = if is_config {
        0
    } else {
        pts_and_flags & SC_PACKET_PTS_MASK
    };

    Ok(PacketHeader {
        pts_us,
        is_config,
        is_keyframe,
        packet_size,
    })
}

pub async fn read_dummy_byte<R: AsyncRead + Unpin>(reader: &mut R) -> AppResult<u8> {
    let mut byte = [0u8; 1];
    reader.read_exact(&mut byte).await?;
    Ok(byte[0])
}

pub async fn read_device_meta<R: AsyncRead + Unpin>(reader: &mut R) -> AppResult<DeviceMeta> {
    let mut buf = [0u8; DEVICE_NAME_FIELD_LENGTH];
    reader.read_exact(&mut buf).await?;
    Ok(parse_device_meta(&buf))
}

pub async fn read_video_codec_meta<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> AppResult<VideoCodecMeta> {
    let mut buf = [0u8; VIDEO_CODEC_META_LENGTH];
    reader.read_exact(&mut buf).await?;
    parse_video_codec_meta(&buf)
}

pub async fn read_audio_codec_meta<R: AsyncRead + Unpin>(reader: &mut R) -> AppResult<AudioCodec> {
    let mut buf = [0u8; 4];
    reader.read_exact(&mut buf).await?;
    Ok(AudioCodec::from_codec_id(u32::from_be_bytes(buf)))
}

pub async fn read_video_packet<R: AsyncRead + Unpin>(reader: &mut R) -> AppResult<VideoPacket> {
    let mut hdr_buf = [0u8; PACKET_HEADER_LENGTH];
    reader.read_exact(&mut hdr_buf).await?;
    let header = parse_packet_header(&hdr_buf)?;

    let mut payload = vec![0u8; header.packet_size as usize];
    if header.packet_size > 0 {
        reader.read_exact(&mut payload).await?;
    }

    Ok(VideoPacket { header, payload })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parses_device_meta_null_padded() {
        let mut buf = [0u8; DEVICE_NAME_FIELD_LENGTH];
        let name = b"Pixel 8 Pro";
        buf[..name.len()].copy_from_slice(name);
        let meta = parse_device_meta(&buf);
        assert_eq!(meta.device_name, "Pixel 8 Pro");
    }

    #[test]
    fn parses_video_codec_meta_h264() {
        let mut buf = [0u8; VIDEO_CODEC_META_LENGTH];
        buf[0..4].copy_from_slice(&CODEC_ID_H264.to_be_bytes());
        buf[4..8].copy_from_slice(&1080u32.to_be_bytes());
        buf[8..12].copy_from_slice(&2400u32.to_be_bytes());

        let meta = parse_video_codec_meta(&buf).unwrap();
        assert_eq!(meta.codec, VideoCodec::H264);
        assert_eq!(meta.width, 1080);
        assert_eq!(meta.height, 2400);
    }

    #[test]
    fn parses_packet_headers_config_and_keyframe() {
        let mut cfg_buf = [0u8; PACKET_HEADER_LENGTH];
        cfg_buf[0..8].copy_from_slice(&SC_PACKET_FLAG_CONFIG.to_be_bytes());
        cfg_buf[8..12].copy_from_slice(&29u32.to_be_bytes());
        let cfg = parse_packet_header(&cfg_buf).unwrap();
        assert!(cfg.is_config);
        assert!(!cfg.is_keyframe);
        assert_eq!(cfg.pts_us, 0);
        assert_eq!(cfg.packet_size, 29);

        let mut kf_buf = [0u8; PACKET_HEADER_LENGTH];
        let pts_flags = SC_PACKET_FLAG_KEY_FRAME | 123_456u64;
        kf_buf[0..8].copy_from_slice(&pts_flags.to_be_bytes());
        kf_buf[8..12].copy_from_slice(&4096u32.to_be_bytes());
        let kf = parse_packet_header(&kf_buf).unwrap();
        assert!(!kf.is_config);
        assert!(kf.is_keyframe);
        assert_eq!(kf.pts_us, 123_456);
        assert_eq!(kf.packet_size, 4096);
    }

    #[tokio::test]
    async fn reads_full_scrcpy_v27_handshake_and_packet() {
        let mut stream = Vec::new();
        // 1. Dummy byte
        stream.push(0x00);
        // 2. Device name (64 bytes)
        let mut name_buf = [0u8; DEVICE_NAME_FIELD_LENGTH];
        name_buf[..10].copy_from_slice(b"Galaxy S23");
        stream.extend_from_slice(&name_buf);
        // 3. Video codec meta (12 bytes)
        stream.extend_from_slice(&CODEC_ID_H264.to_be_bytes());
        stream.extend_from_slice(&1080u32.to_be_bytes());
        stream.extend_from_slice(&2340u32.to_be_bytes());
        // 4. Config packet (12-byte header + 4-byte payload)
        stream.extend_from_slice(&SC_PACKET_FLAG_CONFIG.to_be_bytes());
        stream.extend_from_slice(&4u32.to_be_bytes());
        stream.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);

        let mut cursor = Cursor::new(stream);
        assert_eq!(read_dummy_byte(&mut cursor).await.unwrap(), 0x00);
        let dev = read_device_meta(&mut cursor).await.unwrap();
        assert_eq!(dev.device_name, "Galaxy S23");
        let codec = read_video_codec_meta(&mut cursor).await.unwrap();
        assert_eq!(codec.width, 1080);
        assert_eq!(codec.height, 2340);
        let pkt = read_video_packet(&mut cursor).await.unwrap();
        assert!(pkt.header.is_config);
        assert_eq!(pkt.payload, vec![0x00, 0x00, 0x00, 0x01]);
    }
}
