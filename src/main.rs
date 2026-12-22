mod audio;
mod lyrics;
mod theme;

use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, PlatformError, Timer};

use crate::audio::{AudioEngine, EqConfig};
use crate::lyrics::LyricLine;
use crate::theme::ArtworkPalette;

slint::include_modules!();

fn main() -> Result<(), PlatformError> {
    slint_webos::init()?;

    let app = App::new()?;
    let engine = Rc::new(AudioEngine::new());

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
    let engine_play = Rc::clone(&engine);
    app.on_toggle_play(move || {
        if let Some(ui) = app_weak.upgrade() {
            let next = !ui.get_is_playing();
            ui.set_is_playing(next);
            engine_play.set_playing(next);
        }
    });

    let app_weak = app.as_weak();
    app.on_select_screen(move |idx| {
        if let Some(ui) = app_weak.upgrade() {
            ui.set_active_screen(idx);
        }
    });

    let app_weak = app.as_weak();
    let engine_eq = Rc::clone(&engine);
    app.on_cycle_eq(move || {
        if let Some(ui) = app_weak.upgrade() {
            let next = EqConfig::next_preset_name(ui.get_eq_preset().as_str());
            let cfg = engine_eq.set_eq_preset(next);
            ui.set_eq_preset(cfg.preset_name.into());
        }
    });

    let engine_xfade = Rc::clone(&engine);
    app.on_crossfade_changed(move |secs| {
        engine_xfade.set_crossfade_secs(secs);
    });

    let app_weak = app.as_weak();
    let engine_gapless = Rc::clone(&engine);
    app.on_toggle_gapless(move || {
        if let Some(ui) = app_weak.upgrade() {
            let next = !ui.get_gapless();
            ui.set_gapless(next);
            engine_gapless.set_gapless(next);
        }
    });

    let engine_vol = Rc::clone(&engine);
    app.on_volume_changed(move |vol| {
        engine_vol.set_volume(vol);
    });

    // Advance playback clock & synced lyric highlight from live engine (or demo clock).
    let app_weak = app.as_weak();
    let engine_tick = Rc::clone(&engine);
    let timer = Timer::default();
    let mut demo_pos_ms: u64 = 0;
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
        move || {
            if let Some(ui) = app_weak.upgrade() {
                let snap = engine_tick.snapshot();
                ui.set_quality_badge(snap.quality_badge.into());
                if !snap.is_playing {
                    return;
                }
                let pos_ms = if engine_tick.has_live_decoder() {
                    ui.set_progress((snap.position_ms as f32 / snap.duration_ms as f32).min(1.0));
                    snap.position_ms
                } else {
                    demo_pos_ms = (demo_pos_ms + 250) % 16_000;
                    ui.set_progress(demo_pos_ms as f32 / 16_000.0);
                    demo_pos_ms
                };
                let idx = LyricLine::active_index(&sample_lyrics, pos_ms);
                ui.set_active_lyric_index(idx as i32);
                ui.set_active_lyric_text(sample_lyrics[idx].text.clone().into());
            }
        },
    );

    app.run()
}
