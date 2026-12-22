//! Word- and syllable-synced lyrics timeline model + enhanced LRC parser,
//! modeled after Laya's `LyricLine.kt` and `EnhancedLrc.kt`.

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
    #[allow(dead_code)]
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

/// Parse an `mm:ss.xx` or `mm:ss.xxx` LRC timestamp into milliseconds.
fn parse_timestamp_ms(tag: &str) -> Option<u64> {
    let (min_str, rest) = tag.split_once(':')?;
    let mins: u64 = min_str.trim().parse().ok()?;
    let (sec_str, frac_str) = match rest.split_once('.') {
        Some((s, f)) => (s, f),
        None => (rest, "0"),
    };
    let secs: u64 = sec_str.trim().parse().ok()?;
    let frac_digits = frac_str.trim();
    let ms: u64 = match frac_digits.len() {
        0 => 0,
        1 => frac_digits.parse::<u64>().ok()? * 100,
        2 => frac_digits.parse::<u64>().ok()? * 10,
        _ => frac_digits[..3].parse::<u64>().ok()?,
    };
    Some(mins * 60_000 + secs * 1000 + ms)
}

/// Parse enhanced word timestamps (`<mm:ss.xx>word`) inside a lyric line body.
fn parse_enhanced_words(body: &str, line_start_ms: u64) -> (String, Vec<LyricWord>) {
    if !body.contains('<') {
        return (body.trim().to_string(), Vec::new());
    }

    let mut plain = String::new();
    let mut words: Vec<LyricWord> = Vec::new();
    let mut rest = body;
    let mut current_start = line_start_ms;

    while let Some(open) = rest.find('<') {
        let before = &rest[..open];
        if !before.trim().is_empty() {
            let chunk = before.trim();
            if !plain.is_empty() {
                plain.push(' ');
            }
            plain.push_str(chunk);
            if let Some(prev) = words.last_mut() {
                prev.end_ms = current_start;
            }
            words.push(LyricWord {
                start_ms: current_start,
                end_ms: current_start + 500,
                text: chunk.to_string(),
                syllables: Vec::new(),
            });
        }
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('>') else {
            break;
        };
        let ts_str = &after_open[..close];
        if let Some(ts) = parse_timestamp_ms(ts_str) {
            current_start = ts;
        }
        rest = &after_open[close + 1..];
    }

    let tail = rest.trim();
    if !tail.is_empty() {
        if !plain.is_empty() {
            plain.push(' ');
        }
        plain.push_str(tail);
        if let Some(prev) = words.last_mut() {
            prev.end_ms = current_start;
        }
        words.push(LyricWord {
            start_ms: current_start,
            end_ms: current_start + 500,
            text: tail.to_string(),
            syllables: Vec::new(),
        });
    }

    (plain, words)
}

/// Parse standard or enhanced (word-synced) LRC text into sorted [`LyricLine`] entries.
pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut lines: Vec<LyricLine> = Vec::new();

    for raw in lrc.lines() {
        let trimmed = raw.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let Some(close) = trimmed.find(']') else {
            continue;
        };
        let tag = &trimmed[1..close];
        let Some(start_ms) = parse_timestamp_ms(tag) else {
            // Skip metadata tags like [ar:...], [ti:...], [al:...].
            continue;
        };
        let body = &trimmed[close + 1..];
        let (text, words) = parse_enhanced_words(body, start_ms);
        if text.is_empty() {
            continue;
        }
        lines.push(LyricLine {
            start_ms,
            end_ms: start_ms + 4000,
            text,
            words,
        });
    }

    lines.sort_by_key(|l| l.start_ms);
    for i in 0..lines.len().saturating_sub(1) {
        let next_start = lines[i + 1].start_ms;
        lines[i].end_ms = next_start.max(lines[i].start_ms);
    }
    lines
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

    #[test]
    fn parses_standard_and_enhanced_lrc() {
        let sample = "\
[ar:Laya]
[00:01.50]Hello world
[00:05.00]<00:05.00>Glow <00:05.45>tonight
";
        let parsed = parse_lrc(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].start_ms, 1500);
        assert_eq!(parsed[0].end_ms, 5000);
        assert_eq!(parsed[0].text, "Hello world");
        assert_eq!(parsed[1].text, "Glow tonight");
        assert_eq!(parsed[1].words.len(), 2);
        assert_eq!(parsed[1].words[1].start_ms, 5450);
    }
}
