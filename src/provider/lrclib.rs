//! LRCLIB synced-lyrics client (`https://lrclib.net/api/get`).

use std::time::Duration;

use serde::Deserialize;

use crate::lyrics::{LyricLine, parse_lrc};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibResponse {
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

/// Fetch synced (or plain fallback) lyrics for a track from LRCLIB.
/// Intended to be called from a background thread so the UI loop stays smooth.
pub fn fetch_lyrics(artist: &str, title: &str, duration_secs: Option<u64>) -> Vec<LyricLine> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(6))
        .user_agent("laya-webos/0.1 (https://github.com/Anmol1008-2009/laya-webos)")
        .build();

    let mut req = agent
        .get("https://lrclib.net/api/get")
        .query("artist_name", artist)
        .query("track_name", title);

    if let Some(secs) = duration_secs {
        req = req.query("duration", &secs.to_string());
    }

    let Ok(resp) = req.call() else {
        return Vec::new();
    };
    let Ok(body) = resp.into_json::<LrcLibResponse>() else {
        return Vec::new();
    };

    if let Some(synced) = body.synced_lyrics {
        let parsed = parse_lrc(&synced);
        if !parsed.is_empty() {
            return parsed;
        }
    }

    if let Some(plain) = body.plain_lyrics {
        return plain
            .lines()
            .filter(|l| !l.trim().is_empty())
            .enumerate()
            .map(|(i, l)| LyricLine {
                start_ms: (i as u64) * 3500,
                end_ms: (i as u64 + 1) * 3500,
                text: l.trim().to_string(),
                words: Vec::new(),
            })
            .collect();
    }

    Vec::new()
}
