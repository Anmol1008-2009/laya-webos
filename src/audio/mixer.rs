//! Equal-power crossfade (0–12s) and gapless transition mixer.

use std::f32::consts::FRAC_PI_2;

/// Equal-power gain pair `(outgoing_gain, incoming_gain)` for normalized progress `0.0..=1.0`.
#[inline]
pub fn equal_power_gains(progress: f32) -> (f32, f32) {
    let t = progress.clamp(0.0, 1.0);
    let angle = t * FRAC_PI_2;
    (angle.cos(), angle.sin())
}

/// Mixes an outgoing frame with an optional incoming frame during crossfade.
#[derive(Debug, Clone)]
pub struct CrossfadeMixer {
    pub gapless: bool,
    pub crossfade_secs: f32,
    sample_rate: u32,
    fade_pos_frames: usize,
    fade_total_frames: usize,
    active: bool,
}

impl CrossfadeMixer {
    pub fn new(sample_rate: u32, gapless: bool, crossfade_secs: f32) -> Self {
        let mut m = Self {
            gapless,
            crossfade_secs: crossfade_secs.clamp(0.0, 12.0),
            sample_rate: sample_rate.max(1),
            fade_pos_frames: 0,
            fade_total_frames: 0,
            active: false,
        };
        m.recompute_total();
        m
    }

    pub fn set_crossfade_secs(&mut self, secs: f32) {
        self.crossfade_secs = secs.clamp(0.0, 12.0);
        self.recompute_total();
    }

    fn recompute_total(&mut self) {
        self.fade_total_frames = (self.crossfade_secs * self.sample_rate as f32) as usize;
    }

    /// Begin a transition to the queued next track.
    pub fn begin_transition(&mut self) {
        self.fade_pos_frames = 0;
        self.active = self.fade_total_frames > 0;
    }

    pub fn is_fading(&self) -> bool {
        self.active
    }

    /// Mix one outgoing and incoming stereo frame. Returns `(mixed, finished_transition)`.
    #[inline]
    pub fn mix_frame(&mut self, out_frame: (f32, f32), in_frame: (f32, f32)) -> ((f32, f32), bool) {
        if !self.active || self.fade_total_frames == 0 {
            return (in_frame, true);
        }
        let progress = self.fade_pos_frames as f32 / self.fade_total_frames as f32;
        let (go, gi) = equal_power_gains(progress);
        self.fade_pos_frames += 1;

        let mixed = (
            out_frame.0 * go + in_frame.0 * gi,
            out_frame.1 * go + in_frame.1 * gi,
        );
        if self.fade_pos_frames >= self.fade_total_frames {
            self.active = false;
            (mixed, true)
        } else {
            (mixed, false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_power_conserves_energy() {
        for p in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
            let (go, gi) = equal_power_gains(p);
            let energy = go * go + gi * gi;
            assert!((energy - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn zero_crossfade_switches_immediately() {
        let mut mixer = CrossfadeMixer::new(48_000, true, 0.0);
        mixer.begin_transition();
        let (mixed, done) = mixer.mix_frame((1.0, 1.0), (0.2, -0.2));
        assert!(done);
        assert_eq!(mixed, (0.2, -0.2));
    }
}
