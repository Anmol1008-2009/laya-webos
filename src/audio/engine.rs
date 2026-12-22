//! Thread-safe playback engine wiring `symphonia` → `StereoEq` → `StereoResampler` → `CrossfadeMixer` → SDL2 audio.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired};

use super::decoder::AudioDecoder;
use super::eq::{EqConfig, StereoEq};
use super::mixer::CrossfadeMixer;
use super::resample::{OUTPUT_SAMPLE_RATE, StereoResampler};

/// Snapshot pushed to the Slint UI thread.
#[derive(Debug, Clone)]
pub struct PlaybackSnapshot {
    pub is_playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub quality_badge: String,
    pub eq_preset: String,
    pub gapless: bool,
    pub crossfade_secs: f32,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            is_playing: true,
            position_ms: 0,
            duration_ms: 16_000,
            volume: 1.0,
            quality_badge: "24-bit / 192 kHz FLAC".into(),
            eq_preset: "Flat".into(),
            gapless: true,
            crossfade_secs: 3.0,
        }
    }
}

struct SharedState {
    is_playing: bool,
    volume: f32,
    played_frames: u64,
    duration_ms: u64,
    quality_badge: String,
    eq_preset: String,
    active_decoder: Option<AudioDecoder>,
    next_decoder: Option<AudioDecoder>,
    active_buf: VecDeque<(f32, f32)>,
    next_buf: VecDeque<(f32, f32)>,
    scratch_decoded: Vec<(f32, f32)>,
    scratch_resampled: Vec<(f32, f32)>,
    resampler: StereoResampler,
    eq: StereoEq,
    mixer: CrossfadeMixer,
}

impl SharedState {
    fn fill_buffer(
        decoder_opt: &mut Option<AudioDecoder>,
        buf: &mut VecDeque<(f32, f32)>,
        resampler: &mut StereoResampler,
        scratch_decoded: &mut Vec<(f32, f32)>,
        scratch_resampled: &mut Vec<(f32, f32)>,
        min_frames: usize,
    ) {
        while buf.len() < min_frames {
            let Some(dec) = decoder_opt.as_mut() else {
                break;
            };
            scratch_decoded.clear();
            match dec.next_frames(scratch_decoded) {
                Ok(Some(())) => {
                    resampler.set_source_rate(dec.info.sample_rate);
                    scratch_resampled.clear();
                    resampler.process(scratch_decoded, scratch_resampled);
                    buf.extend(scratch_resampled.drain(..));
                }
                Ok(None) | Err(_) => {
                    *decoder_opt = None;
                    break;
                }
            }
        }
    }
}

struct SdlAudioCallback {
    state: Arc<Mutex<SharedState>>,
}

impl AudioCallback for SdlAudioCallback {
    type Channel = f32;

    fn callback(&mut self, out: &mut [f32]) {
        let Ok(mut st) = self.state.lock() else {
            out.fill(0.0);
            return;
        };
        if !st.is_playing || st.active_decoder.is_none() && st.active_buf.is_empty() {
            out.fill(0.0);
            return;
        }

        let frames_needed = out.len() / 2;
        let SharedState {
            ref mut active_decoder,
            ref mut next_decoder,
            ref mut active_buf,
            ref mut next_buf,
            ref mut scratch_decoded,
            ref mut scratch_resampled,
            ref mut resampler,
            ref mut eq,
            ref mut mixer,
            volume,
            ref mut played_frames,
            ..
        } = *st;

        SharedState::fill_buffer(
            active_decoder,
            active_buf,
            resampler,
            scratch_decoded,
            scratch_resampled,
            frames_needed + 256,
        );

        let trigger_crossfade = active_decoder.is_none() && next_decoder.is_some();
        if trigger_crossfade && !mixer.is_fading() {
            mixer.begin_transition();
        }
        if mixer.is_fading() || next_decoder.is_some() && active_buf.len() < frames_needed {
            SharedState::fill_buffer(
                next_decoder,
                next_buf,
                resampler,
                scratch_decoded,
                scratch_resampled,
                frames_needed,
            );
        }

        for chunk in out.chunks_exact_mut(2) {
            let out_frame = active_buf.pop_front().unwrap_or((0.0, 0.0));
            let frame = if mixer.is_fading() {
                let in_frame = next_buf.pop_front().unwrap_or((0.0, 0.0));
                let (mixed, done) = mixer.mix_frame(out_frame, in_frame);
                if done {
                    *active_decoder = next_decoder.take();
                    std::mem::swap(active_buf, next_buf);
                    next_buf.clear();
                    *played_frames = 0;
                }
                mixed
            } else if active_buf.is_empty() && active_decoder.is_none() && !next_buf.is_empty() {
                // Gapless handoff with zero crossfade.
                *active_decoder = next_decoder.take();
                std::mem::swap(active_buf, next_buf);
                next_buf.clear();
                *played_frames = 0;
                active_buf.pop_front().unwrap_or(out_frame)
            } else {
                out_frame
            };

            let (el, er) = eq.process_frame(frame.0, frame.1);
            chunk[0] = (el * volume).clamp(-1.0, 1.0);
            chunk[1] = (er * volume).clamp(-1.0, 1.0);
            *played_frames += 1;
        }
    }
}

/// High-level audio engine handle owned by the main thread.
pub struct AudioEngine {
    state: Arc<Mutex<SharedState>>,
    _device: Option<AudioDevice<SdlAudioCallback>>,
}

impl AudioEngine {
    /// Initialize the engine and attempt to open an SDL2 48 kHz f32 stereo device.
    /// Falls back gracefully to silent/no-device mode if audio output is unavailable.
    pub fn new() -> Self {
        let eq_cfg = EqConfig::default();
        let state = Arc::new(Mutex::new(SharedState {
            is_playing: true,
            volume: 1.0,
            played_frames: 0,
            duration_ms: 16_000,
            quality_badge: "24-bit / 192 kHz FLAC".into(),
            eq_preset: eq_cfg.preset_name.clone(),
            active_decoder: None,
            next_decoder: None,
            active_buf: VecDeque::with_capacity(8192),
            next_buf: VecDeque::with_capacity(8192),
            scratch_decoded: Vec::with_capacity(4096),
            scratch_resampled: Vec::with_capacity(4096),
            resampler: StereoResampler::new(OUTPUT_SAMPLE_RATE, OUTPUT_SAMPLE_RATE),
            eq: StereoEq::new(OUTPUT_SAMPLE_RATE as f32, eq_cfg),
            mixer: CrossfadeMixer::new(OUTPUT_SAMPLE_RATE, true, 3.0),
        }));

        let device = sdl2::init()
            .ok()
            .and_then(|ctx| ctx.audio().ok())
            .and_then(|audio| {
                let desired = AudioSpecDesired {
                    freq: Some(OUTPUT_SAMPLE_RATE as i32),
                    channels: Some(2),
                    samples: Some(1024),
                };
                audio
                    .open_playback(None, &desired, |_spec| SdlAudioCallback {
                        state: Arc::clone(&state),
                    })
                    .ok()
            });

        if let Some(ref dev) = device {
            dev.resume();
        }

        Self {
            state,
            _device: device,
        }
    }

    #[allow(dead_code)]
    pub fn load_file(&self, path: &str) -> Result<(), String> {
        let dec = AudioDecoder::open_file(path)?;
        let mut st = self.state.lock().map_err(|_| "audio lock poisoned")?;
        st.quality_badge = dec.info.badge();
        st.duration_ms = dec.info.duration_ms.unwrap_or(0);
        st.played_frames = 0;
        st.active_buf.clear();
        st.resampler.reset();
        st.eq.reset();
        st.active_decoder = Some(dec);
        Ok(())
    }

    #[allow(dead_code)]
    pub fn queue_next_file(&self, path: &str) -> Result<(), String> {
        let dec = AudioDecoder::open_file(path)?;
        let mut st = self.state.lock().map_err(|_| "audio lock poisoned")?;
        st.next_buf.clear();
        st.next_decoder = Some(dec);
        Ok(())
    }

    pub fn set_playing(&self, playing: bool) {
        if let Ok(mut st) = self.state.lock() {
            st.is_playing = playing;
        }
    }

    pub fn set_eq_preset(&self, preset_name: &str) -> EqConfig {
        let cfg = EqConfig::preset(preset_name);
        if let Ok(mut st) = self.state.lock() {
            st.eq_preset = cfg.preset_name.clone();
            st.eq.apply_config(cfg.clone());
        }
        cfg
    }

    pub fn set_crossfade_secs(&self, secs: f32) {
        if let Ok(mut st) = self.state.lock() {
            st.mixer.set_crossfade_secs(secs);
        }
    }

    pub fn set_gapless(&self, gapless: bool) {
        if let Ok(mut st) = self.state.lock() {
            st.mixer.gapless = gapless;
        }
    }

    pub fn set_volume(&self, volume: f32) {
        if let Ok(mut st) = self.state.lock() {
            st.volume = volume.clamp(0.0, 1.0);
        }
    }

    pub fn has_live_decoder(&self) -> bool {
        self.state
            .lock()
            .map(|st| st.active_decoder.is_some())
            .unwrap_or(false)
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        let Ok(st) = self.state.lock() else {
            return PlaybackSnapshot::default();
        };
        PlaybackSnapshot {
            is_playing: st.is_playing,
            position_ms: st.played_frames * 1000 / OUTPUT_SAMPLE_RATE as u64,
            duration_ms: st.duration_ms.max(1),
            volume: st.volume,
            quality_badge: st.quality_badge.clone(),
            eq_preset: st.eq_preset.clone(),
            gapless: st.mixer.gapless,
            crossfade_secs: st.mixer.crossfade_secs,
        }
    }
}
