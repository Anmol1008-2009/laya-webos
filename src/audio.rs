//! Audio engine configuration and 10-band biquad parametric EQ core.
//!
//! Designed for LG webOS PulseAudio output (48 kHz, f32 stereo).
//! Phase 3 wires `symphonia` decoding, `rubato` resampling, and SDL2/PulseAudio output.

use std::f32::consts::PI;

/// Standard 10-band ISO center frequencies (Hz).
pub const EQ_BANDS_HZ: [f32; 10] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Direct Form I biquad filter coefficients & state (per channel).
#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    /// Build a peaking EQ filter (RBJ Audio EQ Cookbook).
    pub fn peaking(sample_rate: f32, freq_hz: f32, q: f32, gain_db: f32) -> Self {
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * (freq_hz / sample_rate).clamp(0.0001, 0.49);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    /// Process one sample through the filter.
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// 10-band parametric EQ settings for playback.
#[derive(Debug, Clone)]
pub struct EqConfig {
    pub enabled: bool,
    pub preset_name: String,
    pub gains_db: [f32; 10],
}

impl Default for EqConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preset_name: "Flat".into(),
            gains_db: [0.0; 10],
        }
    }
}

impl EqConfig {
    /// Named presets inspired by common AutoEQ / audiophile curves.
    pub fn preset(name: &str) -> Self {
        let gains_db = match name {
            "Warm" => [2.5, 2.0, 1.0, 0.5, 0.0, -0.5, -1.0, -0.5, 0.0, 0.5],
            "Harman TV" => [3.5, 2.5, 1.0, 0.0, -0.5, 0.0, 1.5, 2.0, 1.5, 1.0],
            "Vocal" => [-1.5, -1.0, 0.0, 1.0, 2.5, 3.0, 2.0, 1.0, 0.0, -0.5],
            _ => [0.0; 10],
        };
        Self {
            enabled: name != "Flat",
            preset_name: name.into(),
            gains_db,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_db_peaking_is_unity_passthrough() {
        let mut f = Biquad::peaking(48_000.0, 1000.0, 1.41, 0.0);
        for sample in [0.0_f32, 0.5, -0.5, 0.25, 0.0] {
            let out = f.process(sample);
            assert!((out - sample).abs() < 1e-5);
        }
    }

    #[test]
    fn preset_loads_expected_curve() {
        let p = EqConfig::preset("Harman TV");
        assert!(p.enabled);
        assert!(p.gains_db[0] > 0.0);
    }
}
