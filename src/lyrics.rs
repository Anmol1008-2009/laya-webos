//! Word- and syllable-synced lyrics timeline model, ported from Laya's `LyricLine.kt`.

/// Timing span for a single syllable within a [`LyricWord`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricSyllable {
    pub start_ms: u64,
    pub end_ms: u64,
    pub start_char: usize,
    pub end_char: usize,
}

/// One word in a synced lyric line, optionally split into syllable timings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricWord {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub syllables: Vec<LyricSyllable>,
}

impl LyricWord {
    /// Returns how many characters of `text` have been sung at `position_ms`.
    pub fn chars_sung_at(&self, position_ms: u64) -> f32 {
        let total = self.text.chars().count();
        if position_ms <= self.start_ms {
            return 0.0;
        }
        if position_ms >= self.end_ms {
            return total as f32;
        }
        if self.syllables.is_empty() {
            let span = self.end_ms.saturating_sub(self.start_ms).max(1);
            let progress = (position_ms - self.start_ms) as f32 / span as f32;
            return progress * total as f32;
        }
        for syl in &self.syllables {
            if position_ms < syl.start_ms {
                return syl.start_char as f32;
            }
            if position_ms < syl.end_ms {
                let span = syl.end_ms.saturating_sub(syl.start_ms).max(1);
                let through = (position_ms - syl.start_ms) as f32 / span as f32;
                return syl.start_char as f32
                    + through * (syl.end_char.saturating_sub(syl.start_char)) as f32;
            }
        }
        total as f32
    }
}

/// One lyric line with optional word-level timing spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricLine {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub words: Vec<LyricWord>,
}

impl LyricLine {
    /// Find the index of the active line at `position_ms`.
    pub fn active_index(lines: &[LyricLine], position_ms: u64) -> usize {
        if lines.is_empty() {
            return 0;
        }
        let mut idx = 0;
        for (i, line) in lines.iter().enumerate() {
            if position_ms >= line.start_ms {
                idx = i;
            } else {
                break;
            }
        }
        idx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_sweep_handles_boundaries_and_syllables() {
        let word = LyricWord {
            start_ms: 1000,
            end_ms: 2000,
            text: "enough".into(),
            syllables: vec![
                LyricSyllable {
                    start_ms: 1000,
                    end_ms: 1200,
                    start_char: 0,
                    end_char: 1,
                },
                LyricSyllable {
                    start_ms: 1200,
                    end_ms: 2000,
                    start_char: 1,
                    end_char: 6,
                },
            ],
        };
        assert_eq!(word.chars_sung_at(500), 0.0);
        assert!((word.chars_sung_at(1100) - 0.5).abs() < 0.01);
        assert!((word.chars_sung_at(1600) - 3.5).abs() < 0.01);
        assert_eq!(word.chars_sung_at(2500), 6.0);
    }

    #[test]
    fn active_index_tracks_position() {
        let lines = vec![
            LyricLine {
                start_ms: 0,
                end_ms: 4000,
                text: "First".into(),
                words: vec![],
            },
            LyricLine {
                start_ms: 4000,
                end_ms: 8000,
                text: "Second".into(),
                words: vec![],
            },
        ];
        assert_eq!(LyricLine::active_index(&lines, 1000), 0);
        assert_eq!(LyricLine::active_index(&lines, 4000), 1);
        assert_eq!(LyricLine::active_index(&lines, 9000), 1);
    }
}
