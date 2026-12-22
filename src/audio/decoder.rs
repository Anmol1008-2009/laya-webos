//! Pure-Rust audio decoder powered by `symphonia` (FLAC, ALAC, AAC, MP3, Ogg/Vorbis, WAV).

use std::fs::File;
use std::io::Cursor;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, Decoder, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Stream metadata reported to the Now Playing UI ("Stats for nerds").
#[derive(Debug, Clone)]
pub struct StreamInfo {
    pub codec: String,
    pub sample_rate: u32,
    pub bit_depth: u32,
    pub channels: u32,
    pub duration_ms: Option<u64>,
}

impl StreamInfo {
    /// Human-readable quality badge (e.g. `"24-bit / 192 kHz FLAC"`).
    pub fn badge(&self) -> String {
        let rate_khz = self.sample_rate as f32 / 1000.0;
        let rate_str = if self.sample_rate.is_multiple_of(1000) {
            format!("{} kHz", self.sample_rate / 1000)
        } else {
            format!("{rate_khz:.1} kHz")
        };
        if self.bit_depth > 0 {
            format!("{}-bit / {} {}", self.bit_depth, rate_str, self.codec)
        } else {
            format!("{} {}", rate_str, self.codec)
        }
    }
}

/// Active `symphonia` track decoder yielding interleaved f32 stereo frames.
pub struct AudioDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    pub info: StreamInfo,
}

impl AudioDecoder {
    /// Open a local audio file path with an optional extension hint.
    pub fn open_file(path: &str) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("open {path}: {e}"))?;
        let mut hint = Hint::new();
        if let Some(ext) = std::path::Path::new(path).extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        Self::open_source(Box::new(file), hint)
    }

    /// Open an in-memory audio buffer (used for tests and pre-buffered streams).
    #[allow(dead_code)]
    pub fn open_bytes(bytes: Vec<u8>, ext_hint: Option<&str>) -> Result<Self, String> {
        let mut hint = Hint::new();
        if let Some(ext) = ext_hint {
            hint.with_extension(ext);
        }
        Self::open_source(Box::new(Cursor::new(bytes)), hint)
    }

    fn open_source(source: Box<dyn MediaSource>, hint: Hint) -> Result<Self, String> {
        let mss = MediaSourceStream::new(source, Default::default());
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .map_err(|e| format!("probe failed: {e}"))?;

        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| "no supported audio track found".to_string())?;

        let track_id = track.id;
        let params = track.codec_params.clone();
        let decoder = symphonia::default::get_codecs()
            .make(&params, &DecoderOptions::default())
            .map_err(|e| format!("codec init failed: {e}"))?;

        let sample_rate = params.sample_rate.unwrap_or(48_000);
        let bit_depth = params.bits_per_sample.unwrap_or(0);
        let channels = params.channels.map(|c| c.count() as u32).unwrap_or(2);
        let duration_ms = params
            .n_frames
            .zip(params.time_base)
            .map(|(frames, tb)| {
                let t = tb.calc_time(frames);
                t.seconds * 1000 + (t.frac * 1000.0) as u64
            });

        let codec = format!("{:?}", params.codec)
            .trim_start_matches("CODEC_TYPE_")
            .to_string();

        Ok(Self {
            format,
            decoder,
            track_id,
            info: StreamInfo {
                codec,
                sample_rate,
                bit_depth,
                channels,
                duration_ms,
            },
        })
    }

    /// Decode the next packet into stereo `(left, right)` f32 frames.
    /// Returns `Ok(None)` at clean end-of-stream.
    pub fn next_frames(&mut self, out: &mut Vec<(f32, f32)>) -> Result<Option<()>, String> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymphoniaError::IoError(ref e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(SymphoniaError::ResetRequired) => return Ok(None),
                Err(e) => return Err(format!("read packet failed: {e}")),
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            let decoded = match self.decoder.decode(&packet) {
                Ok(buf) => buf,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(e) => return Err(format!("decode failed: {e}")),
            };

            let spec = *decoded.spec();
            let ch = spec.channels.count().max(1);
            let mut sbuf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            sbuf.copy_interleaved_ref(decoded);
            let samples = sbuf.samples();

            if ch == 1 {
                for &s in samples {
                    out.push((s, s));
                }
            } else {
                for frame in samples.chunks_exact(ch) {
                    out.push((frame[0], frame[1]));
                }
            }
            return Ok(Some(()));
        }
    }
}
