//! Pluggable music provider interfaces and built-in demo/offline catalog.

pub mod lrclib;
pub mod mirrors;

use serde::{Deserialize, Serialize};

/// A playable track entry across Home shelves, Search, Album Detail, and Queue.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub quality_badge: String,
    pub art_url: Option<String>,
    pub local_path: Option<String>,
}

/// Curated catalog used immediately at boot before user configures remote mirrors/sources.
pub fn default_catalog() -> Vec<Track> {
    vec![
        Track {
            id: "demo-1".into(),
            title: "Midnight Echoes".into(),
            artist: "Studio Reference".into(),
            album: "Midnight Echoes".into(),
            duration_ms: 214_000,
            quality_badge: "24-bit / 192 kHz FLAC".into(),
            art_url: None,
            local_path: None,
        },
        Track {
            id: "demo-2".into(),
            title: "Velvet Horizon".into(),
            artist: "Analog Drift".into(),
            album: "Velvet Horizon".into(),
            duration_ms: 248_000,
            quality_badge: "24-bit / 96 kHz FLAC".into(),
            art_url: None,
            local_path: None,
        },
        Track {
            id: "demo-3".into(),
            title: "Quiet Signals".into(),
            artist: "Glass Harbor".into(),
            album: "Quiet Signals".into(),
            duration_ms: 196_000,
            quality_badge: "16-bit / 44.1 kHz FLAC".into(),
            art_url: None,
            local_path: None,
        },
        Track {
            id: "demo-4".into(),
            title: "Night Drive".into(),
            artist: "Nocturne".into(),
            album: "Afterglow".into(),
            duration_ms: 232_000,
            quality_badge: "24-bit / 192 kHz FLAC".into(),
            art_url: None,
            local_path: None,
        },
    ]
}

/// Case-insensitive search across the active catalog.
pub fn search_tracks(catalog: &[Track], query: &str) -> Vec<Track> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return catalog.to_vec();
    }
    catalog
        .iter()
        .filter(|t| {
            t.title.to_lowercase().contains(&q)
                || t.artist.to_lowercase().contains(&q)
                || t.album.to_lowercase().contains(&q)
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_filters_by_title_or_artist() {
        let cat = default_catalog();
        let hits = search_tracks(&cat, "velvet");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "demo-2");
    }
}
