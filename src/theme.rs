//! Dynamic artwork-driven theme palette, modeled after Laya's `ArtworkPalette`.

/// Finished theme color set derived from the active track/album artwork.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArtworkPalette {
    /// Primary background wash (near-black tint on TV).
    pub background: u32,
    /// Secondary translucent surface color for frosted-glass panels.
    pub surface: u32,
    /// Blurred artwork glow tint behind Now Playing and headers.
    pub ambient_glow: u32,
    /// Legible accent color tuned for contrast against `background`.
    pub accent: u32,
    /// Primary foreground text color.
    pub text_primary: u32,
    /// Secondary metadata text color.
    pub text_secondary: u32,
    /// Subtle hairline border color.
    pub hairline: u32,
}

impl ArtworkPalette {
    /// Default dark Laya TV palette (Apple Music-inspired charcoal + rose/pink accent).
    pub const fn laya_dark() -> Self {
        Self {
            background: 0x0B0B10FF,
            surface: 0x181822CC,
            ambient_glow: 0x4A1D4588,
            accent: 0xFA2D48FF,
            text_primary: 0xF5F5F7FF,
            text_secondary: 0xA1A1AAFF,
            hairline: 0xFFFFFF1F,
        }
    }

    /// Derive a TV-safe dark palette from a dominant RGB seed `(r, g, b)`.
    pub fn from_seed_rgb(r: u8, g: u8, b: u8) -> Self {
        let bg_r = (r as u32 / 14).clamp(8, 26);
        let bg_g = (g as u32 / 14).clamp(8, 26);
        let bg_b = (b as u32 / 14).clamp(12, 34);
        let background = (bg_r << 24) | (bg_g << 16) | (bg_b << 8) | 0xFF;

        let sr = (r as u32 / 7).clamp(18, 48);
        let sg = (g as u32 / 7).clamp(18, 48);
        let sb = (b as u32 / 7).clamp(24, 56);
        let surface = (sr << 24) | (sg << 16) | (sb << 8) | 0xCC;

        let gr = (r as u32 / 2).clamp(24, 128);
        let gg = (g as u32 / 2).clamp(16, 128);
        let gb = (b as u32 / 2).clamp(28, 128);
        let ambient_glow = (gr << 24) | (gg << 16) | (gb << 8) | 0x88;

        // Boost luminance if seed is too dark for legible UI highlights.
        let ar = (r as u32).max(120);
        let ag = (g as u32).max(70);
        let ab = (b as u32).max(96);
        let accent = (ar << 24) | (ag << 16) | (ab << 8) | 0xFF;

        Self {
            background,
            surface,
            ambient_glow,
            accent,
            text_primary: 0xF5F5F7FF,
            text_secondary: 0xA8A8B3FF,
            hairline: 0xFFFFFF22,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_seed_produces_legible_accent() {
        let p = ArtworkPalette::from_seed_rgb(10, 12, 20);
        assert_eq!(p.background & 0xFF, 0xFF);
        let accent_r = (p.accent >> 24) & 0xFF;
        assert!(accent_r >= 120);
    }
}
