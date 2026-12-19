use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

use crate::core::AppResult;

const TIMESCALE: u32 = 90_000;

/// Extracts individual NAL units from an H.264 Annex-B byte stream.
pub fn split_annex_b_nals(data: &[u8]) -> Vec<&[u8]> {
    let mut nals = Vec::new();
    let mut i = 0;
    let mut current_start: Option<usize> = None;

    while i < data.len() {
        let start_code_len = if i + 3 < data.len()
            && data[i] == 0x00
            && data[i + 1] == 0x00
            && data[i + 2] == 0x00
            && data[i + 3] == 0x01
        {
            4
        } else if i + 2 < data.len() && data[i] == 0x00 && data[i + 1] == 0x00 && data[i + 2] == 0x01
        {
            3
        } else {
            0
        };

        if start_code_len > 0 {
            if let Some(prev) = current_start {
                if i > prev {
                    nals.push(&data[prev..i]);
                }
            }
            i += start_code_len;
            current_start = Some(i);
        } else {
            i += 1;
        }
    }

    if let Some(prev) = current_start {
        if data.len() > prev {
            nals.push(&data[prev..]);
        }
    }

    nals
}

/// Converts Annex-B NAL units into MP4 AVCC length-prefixed format (`[u32 BE len][NAL]`).
/// Optionally extracts SPS (type 7) and PPS (type 8) if encountered.
pub fn annex_b_to_avcc(
    data: &[u8],
    sps_out: &mut Option<Vec<u8>>,
    pps_out: &mut Option<Vec<u8>>,
) -> Vec<u8> {
    let nals = split_annex_b_nals(data);
    let mut avcc = Vec::with_capacity(data.len() + 16);

    for nal in nals {
        if nal.is_empty() {
            continue;
        }
        let nal_type = nal[0] & 0x1F;
        if nal_type == 7 {
            *sps_out = Some(nal.to_vec());
            continue;
        }
        if nal_type == 8 {
            *pps_out = Some(nal.to_vec());
            continue;
        }
        let len = nal.len() as u32;
        avcc.extend_from_slice(&len.to_be_bytes());
        avcc.extend_from_slice(nal);
    }

    avcc
}

/// Streaming pure-Rust H.264 -> MP4 (ISO BMFF) muxer.
pub struct Mp4Muxer {
    writer: BufWriter<File>,
    width: u32,
    height: u32,
    mdat_offset: u64,
    mdat_bytes: u64,
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
    started_on_keyframe: bool,
    sample_sizes: Vec<u32>,
    sample_offsets: Vec<u32>,
    sample_pts_us: Vec<u64>,
    sync_samples: Vec<u32>,
}

impl Mp4Muxer {
    pub fn create(path: &Path, width: u32, height: u32) -> AppResult<Self> {
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);

        // 1. Write `ftyp` box (isom / iso2 / avc1 / mp41)
        let ftyp = build_box(b"ftyp", |buf| {
            buf.extend_from_slice(b"isom");
            buf.extend_from_slice(&0x0000_0200u32.to_be_bytes());
            buf.extend_from_slice(b"isom");
            buf.extend_from_slice(b"iso2");
            buf.extend_from_slice(b"avc1");
            buf.extend_from_slice(b"mp41");
        });
        writer.write_all(&ftyp)?;

        // 2. Write `mdat` header placeholder (size patched in `finish()`)
        let mdat_offset = ftyp.len() as u64;
        writer.write_all(&8u32.to_be_bytes())?;
        writer.write_all(b"mdat")?;

        Ok(Self {
            writer,
            width: width.max(1),
            height: height.max(1),
            mdat_offset,
            mdat_bytes: 0,
            sps: None,
            pps: None,
            started_on_keyframe: false,
            sample_sizes: Vec::new(),
            sample_offsets: Vec::new(),
            sample_pts_us: Vec::new(),
            sync_samples: Vec::new(),
        })
    }

    /// Feeds a scrcpy video packet (config or media frame) into the MP4 stream.
    pub fn write_packet(
        &mut self,
        is_config: bool,
        is_keyframe: bool,
        pts_us: u64,
        payload: &[u8],
    ) -> AppResult<()> {
        let avcc = annex_b_to_avcc(payload, &mut self.sps, &mut self.pps);
        if is_config || avcc.is_empty() {
            return Ok(());
        }

        // Ensure the MP4 track always begins on an IDR keyframe after SPS/PPS are known
        if !self.started_on_keyframe {
            if !is_keyframe || self.sps.is_none() || self.pps.is_none() {
                return Ok(());
            }
            self.started_on_keyframe = true;
        }

        let sample_offset = (self.mdat_offset + 8 + self.mdat_bytes) as u32;
        self.writer.write_all(&avcc)?;

        let sample_size = avcc.len() as u32;
        self.mdat_bytes += u64::from(sample_size);

        self.sample_offsets.push(sample_offset);
        self.sample_sizes.push(sample_size);
        self.sample_pts_us.push(pts_us);

        if is_keyframe {
            self.sync_samples.push(self.sample_sizes.len() as u32);
        }

        Ok(())
    }

    /// Finalizes `mdat` size, writes the `moov` box, and flushes the MP4 file.
    pub fn finish(&mut self) -> AppResult<u64> {
        self.writer.flush()?;

        // Patch `mdat` box size
        let mdat_total = (8 + self.mdat_bytes) as u32;
        self.writer.seek(SeekFrom::Start(self.mdat_offset))?;
        self.writer.write_all(&mdat_total.to_be_bytes())?;
        self.writer.seek(SeekFrom::End(0))?;

        let moov = self.build_moov_box()?;
        self.writer.write_all(&moov)?;
        self.writer.flush()?;

        Ok(self.mdat_offset + 8 + self.mdat_bytes + moov.len() as u64)
    }

    fn build_moov_box(&self) -> AppResult<Vec<u8>> {
        let durations = compute_sample_durations_90k(&self.sample_pts_us);
        let total_duration: u32 = durations.iter().copied().sum();

        let sps = self
            .sps
            .as_deref()
            .unwrap_or(&[0x67, 0x42, 0xE0, 0x1E]);
        let pps = self.pps.as_deref().unwrap_or(&[0x68, 0xCE, 0x3C, 0x80]);

        let mvhd = build_full_box(b"mvhd", 0, 0, |b| {
            b.extend_from_slice(&0u32.to_be_bytes()); // creation_time
            b.extend_from_slice(&0u32.to_be_bytes()); // modification_time
            b.extend_from_slice(&TIMESCALE.to_be_bytes());
            b.extend_from_slice(&total_duration.to_be_bytes());
            b.extend_from_slice(&0x0001_0000u32.to_be_bytes()); // rate 1.0
            b.extend_from_slice(&0x0100u16.to_be_bytes()); // volume 1.0
            b.extend_from_slice(&[0u8; 10]); // reserved
            write_identity_matrix(b);
            b.extend_from_slice(&[0u8; 24]); // pre_defined
            b.extend_from_slice(&2u32.to_be_bytes()); // next_track_ID
        });

        let tkhd = build_full_box(b"tkhd", 0, 3, |b| {
            b.extend_from_slice(&0u32.to_be_bytes()); // creation_time
            b.extend_from_slice(&0u32.to_be_bytes()); // modification_time
            b.extend_from_slice(&1u32.to_be_bytes()); // track_ID
            b.extend_from_slice(&0u32.to_be_bytes()); // reserved
            b.extend_from_slice(&total_duration.to_be_bytes());
            b.extend_from_slice(&[0u8; 8]); // reserved
            b.extend_from_slice(&0u16.to_be_bytes()); // layer
            b.extend_from_slice(&0u16.to_be_bytes()); // alternate_group
            b.extend_from_slice(&0u16.to_be_bytes()); // volume
            b.extend_from_slice(&0u16.to_be_bytes()); // reserved
            write_identity_matrix(b);
            b.extend_from_slice(&(self.width << 16).to_be_bytes());
            b.extend_from_slice(&(self.height << 16).to_be_bytes());
        });

        let mdhd = build_full_box(b"mdhd", 0, 0, |b| {
            b.extend_from_slice(&0u32.to_be_bytes());
            b.extend_from_slice(&0u32.to_be_bytes());
            b.extend_from_slice(&TIMESCALE.to_be_bytes());
            b.extend_from_slice(&total_duration.to_be_bytes());
            b.extend_from_slice(&0x55C4u16.to_be_bytes()); // "und"
            b.extend_from_slice(&0u16.to_be_bytes());
        });

        let hdlr = build_full_box(b"hdlr", 0, 0, |b| {
            b.extend_from_slice(&0u32.to_be_bytes());
            b.extend_from_slice(b"vide");
            b.extend_from_slice(&[0u8; 12]);
            b.extend_from_slice(b"AryoMirror Video\0");
        });

        let vmhd = build_full_box(b"vmhd", 0, 1, |b| {
            b.extend_from_slice(&[0u8; 8]);
        });

        let url_box = build_full_box(b"url ", 0, 1, |_| {});
        let dref = build_full_box(b"dref", 0, 0, |b| {
            b.extend_from_slice(&1u32.to_be_bytes());
            b.extend_from_slice(&url_box);
        });
        let dinf = build_box(b"dinf", |b| b.extend_from_slice(&dref));

        let avcc = build_box(b"avcC", |b| {
            let profile = sps.get(1).copied().unwrap_or(0x42);
            let compat = sps.get(2).copied().unwrap_or(0xE0);
            let level = sps.get(3).copied().unwrap_or(0x1E);
            b.push(1); // configurationVersion
            b.push(profile);
            b.push(compat);
            b.push(level);
            b.push(0xFF); // 4-byte NAL length size
            b.push(0xE1); // 1 SPS
            b.extend_from_slice(&(sps.len() as u16).to_be_bytes());
            b.extend_from_slice(sps);
            b.push(1); // 1 PPS
            b.extend_from_slice(&(pps.len() as u16).to_be_bytes());
            b.extend_from_slice(pps);
        });

        let avc1 = build_box(b"avc1", |b| {
            b.extend_from_slice(&[0u8; 6]); // reserved
            b.extend_from_slice(&1u16.to_be_bytes()); // data_reference_index
            b.extend_from_slice(&[0u8; 16]); // pre_defined + reserved
            b.extend_from_slice(&(self.width as u16).to_be_bytes());
            b.extend_from_slice(&(self.height as u16).to_be_bytes());
            b.extend_from_slice(&0x0048_0000u32.to_be_bytes()); // horizresolution 72 dpi
            b.extend_from_slice(&0x0048_0000u32.to_be_bytes()); // vertresolution 72 dpi
            b.extend_from_slice(&0u32.to_be_bytes()); // reserved
            b.extend_from_slice(&1u16.to_be_bytes()); // frame_count
            b.extend_from_slice(&[0u8; 32]); // compressorname
            b.extend_from_slice(&0x0018u16.to_be_bytes()); // depth = 24
            b.extend_from_slice(&(-1i16).to_be_bytes()); // pre_defined
            b.extend_from_slice(&avcc);
        });

        let stsd = build_full_box(b"stsd", 0, 0, |b| {
            b.extend_from_slice(&1u32.to_be_bytes());
            b.extend_from_slice(&avc1);
        });

        let stts = build_full_box(b"stts", 0, 0, |b| {
            let runs = run_length_encode(&durations);
            b.extend_from_slice(&(runs.len() as u32).to_be_bytes());
            for (count, delta) in runs {
                b.extend_from_slice(&count.to_be_bytes());
                b.extend_from_slice(&delta.to_be_bytes());
            }
        });

        let stss = build_full_box(b"stss", 0, 0, |b| {
            b.extend_from_slice(&(self.sync_samples.len() as u32).to_be_bytes());
            for idx in &self.sync_samples {
                b.extend_from_slice(&idx.to_be_bytes());
            }
        });

        // One sample per chunk (`stsc`: first_chunk=1, samples_per_chunk=1, desc_idx=1)
        let stsc = build_full_box(b"stsc", 0, 0, |b| {
            if self.sample_sizes.is_empty() {
                b.extend_from_slice(&0u32.to_be_bytes());
            } else {
                b.extend_from_slice(&1u32.to_be_bytes());
                b.extend_from_slice(&1u32.to_be_bytes());
                b.extend_from_slice(&1u32.to_be_bytes());
                b.extend_from_slice(&1u32.to_be_bytes());
            }
        });

        let stsz = build_full_box(b"stsz", 0, 0, |b| {
            b.extend_from_slice(&0u32.to_be_bytes()); // variable sample sizes
            b.extend_from_slice(&(self.sample_sizes.len() as u32).to_be_bytes());
            for sz in &self.sample_sizes {
                b.extend_from_slice(&sz.to_be_bytes());
            }
        });

        let stco = build_full_box(b"stco", 0, 0, |b| {
            b.extend_from_slice(&(self.sample_offsets.len() as u32).to_be_bytes());
            for off in &self.sample_offsets {
                b.extend_from_slice(&off.to_be_bytes());
            }
        });

        let stbl = build_box(b"stbl", |b| {
            b.extend_from_slice(&stsd);
            b.extend_from_slice(&stts);
            if !self.sync_samples.is_empty() {
                b.extend_from_slice(&stss);
            }
            b.extend_from_slice(&stsc);
            b.extend_from_slice(&stsz);
            b.extend_from_slice(&stco);
        });

        let minf = build_box(b"minf", |b| {
            b.extend_from_slice(&vmhd);
            b.extend_from_slice(&dinf);
            b.extend_from_slice(&stbl);
        });

        let mdia = build_box(b"mdia", |b| {
            b.extend_from_slice(&mdhd);
            b.extend_from_slice(&hdlr);
            b.extend_from_slice(&minf);
        });

        let trak = build_box(b"trak", |b| {
            b.extend_from_slice(&tkhd);
            b.extend_from_slice(&mdia);
        });

        Ok(build_box(b"moov", |b| {
            b.extend_from_slice(&mvhd);
            b.extend_from_slice(&trak);
        }))
    }
}

fn build_box<F: FnOnce(&mut Vec<u8>)>(box_type: &[u8; 4], fill: F) -> Vec<u8> {
    let mut payload = Vec::new();
    fill(&mut payload);
    let total_len = (8 + payload.len()) as u32;
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&total_len.to_be_bytes());
    out.extend_from_slice(box_type);
    out.extend_from_slice(&payload);
    out
}

fn build_full_box<F: FnOnce(&mut Vec<u8>)>(
    box_type: &[u8; 4],
    version: u8,
    flags: u32,
    fill: F,
) -> Vec<u8> {
    build_box(box_type, |b| {
        b.push(version);
        b.push(((flags >> 16) & 0xFF) as u8);
        b.push(((flags >> 8) & 0xFF) as u8);
        b.push((flags & 0xFF) as u8);
        fill(b);
    })
}

fn write_identity_matrix(b: &mut Vec<u8>) {
    let matrix: [u32; 9] = [
        0x0001_0000,
        0,
        0,
        0,
        0x0001_0000,
        0,
        0,
        0,
        0x4000_0000,
    ];
    for val in matrix {
        b.extend_from_slice(&val.to_be_bytes());
    }
}

fn compute_sample_durations_90k(pts_us: &[u64]) -> Vec<u32> {
    if pts_us.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(pts_us.len());
    for i in 0..pts_us.len() {
        let dur = if i + 1 < pts_us.len() {
            let delta_us = pts_us[i + 1].saturating_sub(pts_us[i]);
            ((delta_us * u64::from(TIMESCALE)) / 1_000_000).max(1) as u32
        } else {
            out.last().copied().unwrap_or(3000)
        };
        out.push(dur);
    }
    out
}

fn run_length_encode(durations: &[u32]) -> Vec<(u32, u32)> {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for &d in durations {
        if let Some(last) = runs.last_mut() {
            if last.1 == d {
                last.0 += 1;
                continue;
            }
        }
        runs.push((1, d));
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_annex_b_to_avcc_and_extracts_sps_pps() {
        let sps_pps = [
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0xE0, 0x1E, // SPS
            0x00, 0x00, 0x00, 0x01, 0x68, 0xCE, 0x3C, 0x80, // PPS
        ];
        let mut sps = None;
        let mut pps = None;
        let avcc_cfg = annex_b_to_avcc(&sps_pps, &mut sps, &mut pps);
        assert!(avcc_cfg.is_empty());
        assert_eq!(sps.unwrap(), vec![0x67, 0x42, 0xE0, 0x1E]);
        assert_eq!(pps.unwrap(), vec![0x68, 0xCE, 0x3C, 0x80]);

        let idr = [0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84];
        let avcc_idr = annex_b_to_avcc(&idr, &mut None, &mut None);
        assert_eq!(avcc_idr, vec![0x00, 0x00, 0x00, 0x03, 0x65, 0x88, 0x84]);
    }

    #[test]
    fn writes_valid_mp4_file_structure() {
        let dir = tempfile::tempdir().unwrap();
        let mp4_path = dir.path().join("test.mp4");

        let mut muxer = Mp4Muxer::create(&mp4_path, 1080, 1920).unwrap();
        let cfg = [
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0xE0, 0x1E,
            0x00, 0x00, 0x00, 0x01, 0x68, 0xCE, 0x3C, 0x80,
        ];
        let idr = [0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84, 0x21];
        let delta = [0x00, 0x00, 0x00, 0x01, 0x41, 0x9A, 0x22];

        muxer.write_packet(true, false, 0, &cfg).unwrap();
        muxer.write_packet(false, true, 0, &idr).unwrap();
        muxer.write_packet(false, false, 33_333, &delta).unwrap();

        let total_size = muxer.finish().unwrap();
        let written = std::fs::read(&mp4_path).unwrap();
        assert_eq!(written.len() as u64, total_size);
        assert_eq!(&written[4..8], b"ftyp");
        assert!(written.windows(4).any(|w| w == b"moov"));
        assert!(written.windows(4).any(|w| w == b"avcC"));
        assert!(written.windows(4).any(|w| w == b"stss"));
    }
}
