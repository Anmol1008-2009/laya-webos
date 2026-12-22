//! Mirror rotation and track-duration verification, matching Laya's defensive source design.

use serde::{Deserialize, Serialize};

/// Configurable list of upstream lossless/API mirror base URLs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorPool {
    pub hosts: Vec<String>,
    #[serde(default)]
    cursor: usize,
}

impl Default for MirrorPool {
    fn default() -> Self {
        Self {
            hosts: vec![],
            cursor: 0,
        }
    }
}

impl MirrorPool {
    pub fn new(hosts: Vec<String>) -> Self {
        Self { hosts, cursor: 0 }
    }

    /// Return hosts in rotation order starting from the current cursor.
    #[allow(dead_code)]
    pub fn ordered_hosts(&self) -> Vec<&str> {
        if self.hosts.is_empty() {
            return Vec::new();
        }
        let n = self.hosts.len();
        (0..n)
            .map(|i| self.hosts[(self.cursor + i) % n].as_str())
            .collect()
    }

    /// Advance rotation cursor after a mirror failure or rate-limit.
    #[allow(dead_code)]
    pub fn rotate(&mut self) {
        if !self.hosts.is_empty() {
            self.cursor = (self.cursor + 1) % self.hosts.len();
        }
    }
}

/// Verify a candidate stream's duration matches the expected track metadata within `tolerance_ms`.
/// Prevents wrong covers, radio edits, or mismatched copies from playing.
#[allow(dead_code)]
pub fn duration_matches(expected_ms: u64, candidate_ms: u64, tolerance_ms: u64) -> bool {
    if expected_ms == 0 || candidate_ms == 0 {
        return true;
    }
    expected_ms.abs_diff(candidate_ms) <= tolerance_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirror_pool_rotates_round_robin() {
        let mut pool = MirrorPool::new(vec!["a.example".into(), "b.example".into()]);
        assert_eq!(pool.ordered_hosts(), vec!["a.example", "b.example"]);
        pool.rotate();
        assert_eq!(pool.ordered_hosts(), vec!["b.example", "a.example"]);
        pool.rotate();
        assert_eq!(pool.ordered_hosts(), vec!["a.example", "b.example"]);
    }

    #[test]
    fn duration_check_filters_mismatched_tracks() {
        assert!(duration_matches(200_000, 202_000, 5_000));
        assert!(!duration_matches(200_000, 260_000, 5_000));
        assert!(duration_matches(0, 180_000, 5_000));
    }
}
