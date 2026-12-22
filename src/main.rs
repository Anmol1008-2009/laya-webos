mod audio;
mod lyrics;
mod theme;

use std::time::Duration;

use slint::{ComponentHandle, PlatformError, Timer};

use crate::audio::EqConfig;
use crate::lyrics::LyricLine;
use crate::theme::ArtworkPalette;

slint::include_modules!();

fn main() -> Result<(), PlatformError> {
    slint_webos::init()?;

    let app = App::new()?;

    // Initialize dynamic Laya dark frosted-glass palette.
    let palette = ArtworkPalette::laya_dark();
    app.set_accent_color(slint::Color::from_argb_encoded(
        ((palette.accent & 0xFF) << 24) | (palette.accent >> 8),
    ));

    // Seed sample lyric lines for UI & timer verification on TV.
    let sample_lyrics = vec![
        LyricLine {
            start_ms: 0,
            end_ms: 4000,
            text: "Lossless sound across the quiet room".into(),
            words: vec![],
        },
        LyricLine {
            start_ms: 4000,
            end_ms: 8000,
            text: "Every note rendered clear and wide".into(),
            words: vec![],
        },
        LyricLine {
            start_ms: 8000,
            end_ms: 12000,
            text: "Glass and light glowing on your screen".into(),
            words: vec![],
        },
        LyricLine {
            start_ms: 12000,
            end_ms: 16000,
            text: "Stay inside the rhythm tonight".into(),
            words: vec![],
        },
    ];

    let app_weak = app.as_weak();
    app.on_toggle_play(move || {
        if let Some(ui) = app_weak.upgrade() {
            ui.set_is_playing(!ui.get_is_playing());
        }
    });

    let app_weak = app.as_weak();
    app.on_select_screen(move |idx| {
        if let Some(ui) = app_weak.upgrade() {
            ui.set_active_screen(idx);
        }
    });

    let app_weak = app.as_weak();
    app.on_cycle_eq(move || {
        if let Some(ui) = app_weak.upgrade() {
            let next = match ui.get_eq_preset().as_str() {
                "Flat" => "Warm",
                "Warm" => "Harman TV",
                "Harman TV" => "Vocal",
                _ => "Flat",
            };
            let cfg = EqConfig::preset(next);
            ui.set_eq_preset(cfg.preset_name.into());
        }
    });

    // Advance simulated playback clock & synced lyric highlight.
    let app_weak = app.as_weak();
    let timer = Timer::default();
    let mut pos_ms: u64 = 0;
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
        move || {
            if let Some(ui) = app_weak.upgrade() {
                if !ui.get_is_playing() {
                    return;
                }
                pos_ms = (pos_ms + 250) % 16_000;
                ui.set_progress(pos_ms as f32 / 16_000.0);
                let idx = LyricLine::active_index(&sample_lyrics, pos_ms);
                ui.set_active_lyric_index(idx as i32);
                ui.set_active_lyric_text(sample_lyrics[idx].text.clone().into());
            }
        },
    );

    app.run()
}
