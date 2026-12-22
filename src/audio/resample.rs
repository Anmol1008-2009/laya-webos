//! Streaming 4-point Hermite cubic resampler targeting LG webOS 48 kHz f32 stereo.

/// Target sample rate required by LG webOS PulseAudio mixer.
pub const OUTPUT_SAMPLE_RATE: u32 = 48_000;

/// Stateful interleaved-stereo resampler (supports 44.1 / 48 / 88.2 / 96 / 176.4 / 192 kHz).
pub struct StereoResampler {
    src_rate: u32,
    dst_rate: u32,
    phase: f64,
    hist: [(f32, f32); 4],
}

impl StereoResampler {
    pub fn new(src_rate: u32, dst_rate: u32) -> Self {
        Self {
            src_rate: src_rate.max(1),
            dst_rate: dst_rate.max(1),
            phase: 0.0,
            hist: [(0.0, 0.0); 4],
        }
    }

    pub fn set_source_rate(&mut self, src_rate: u32) {
        let clamped = src_rate.max(1);
        if clamped != self.src_rate {
            self.src_rate = clamped;
            self.phase = 0.0;
            self.hist = [(0.0, 0.0); 4];
        }
    }

    #[inline]
    fn hermite(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * t + c2) * t + c1) * t + c0
    }

    /// Resample input stereo frames and append output frames to `out`.
    pub fn process(&mut self, input: &[(f32, f32)], out: &mut Vec<(f32, f32)>) {
        if input.is_empty() {
            return;
        }
        if self.src_rate == self.dst_rate {
            out.extend_from_slice(input);
            return;
        }

        let step = self.src_rate as f64 / self.dst_rate as f64;
        for &frame in input {
            self.hist[0] = self.hist[1];
            self.hist[1] = self.hist[2];
            self.hist[2] = self.hist[3];
            self.hist[3] = frame;

            while self.phase < 1.0 {
                let t = self.phase as f32;
                let l = Self::hermite(
                    self.hist[0].0,
                    self.hist[1].0,
                    self.hist[2].0,
                    self.hist[3].0,
                    t,
                );
                let r = Self::hermite(
                    self.hist[0].1,
                    self.hist[1].1,
                    self.hist[2].1,
                    self.hist[3].1,
                    t,
                );
                out.push((l, r));
                self.phase += step;
            }
            self.phase -= 1.0;
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.hist = [(0.0, 0.0); 4];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_rate_passes_through_exact() {
        let mut rs = StereoResampler::new(48_000, 48_000);
        let input = vec![(0.1, -0.1), (0.2, -0.2)];
        let mut out = Vec::new();
        rs.process(&input, &mut out);
        assert_eq!(out, input);
    }

    #[test]
    fn downsamples_192k_to_48k_ratio() {
        let mut rs = StereoResampler::new(192_000, 48_000);
        let input: Vec<(f32, f32)> = (0..1920).map(|_| (0.5, -0.5)).collect();
        let mut out = Vec::new();
        rs.process(&input, &mut out);
        // Expect ~480 output frames (4:1 ratio).
        assert!((out.len() as i32 - 480).abs() <= 4);
    }
}
