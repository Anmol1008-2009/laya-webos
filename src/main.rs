mod audio;
mod lyrics;
mod provider;
mod store;
mod theme;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, PlatformError, SharedString, Timer, VecModel};

use crate::audio::{AudioEngine, EqConfig};
use crate::lyrics::LyricLine;
use crate::provider::lrclib::fetch_lyrics;
use crate::provider::{Track, search_tracks};
use crate::store::{load_settings, save_settings, settings_path};
use crate::theme::ArtworkPalette;

slint::include_modules!();

fn track_labels(tracks: &[Track]) -> ModelRc<SharedString> {
    let items: Vec<SharedString> = tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            format!(
                "{}. {} — {} ({})",
                i + 1,
                t.title,
                t.artist,
                t.quality_badge
            )
            .into()
        })
        .collect();
    ModelRc::new(VecModel::from(items))
}

fn default_lyrics() -> Vec<LyricLine> {
    vec![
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
    ]
}

fn main() -> Result<(), PlatformError> {
    slint_webos::init()?;

    let app = App::new()?;
    let engine = Rc::new(AudioEngine::new());
    let cfg_path = settings_path();
    let settings = Rc::new(RefCell::new(load_settings(&cfg_path)));
    let lyrics_state = Rc::new(RefCell::new(default_lyrics()));
    let (lyrics_tx, lyrics_rx) = mpsc::channel::<Vec<LyricLine>>();

    // Apply persisted settings & palette at startup.
    let palette = ArtworkPalette::laya_dark();
    app.set_accent_color(slint::Color::from_argb_encoded(
        ((palette.accent & 0xFF) << 24) | (palette.accent >> 8),
    ));

    {
        let s = settings.borrow();
        let eq = engine.set_eq_preset(&s.eq_preset);
        engine.set_crossfade_secs(s.crossfade_secs);
        engine.set_gapless(s.gapless);
        engine.set_volume(s.volume);

        app.set_eq_preset(eq.preset_name.into());
        app.set_crossfade_sec(s.crossfade_secs);
        app.set_gapless(s.gapless);
        app.set_volume(s.volume);
        app.set_queue_items(track_labels(&s.queue));
        app.set_search_results(track_labels(&s.queue));
        if let Some(first) = s.queue.first() {
            app.set_now_title(first.title.clone().into());
            app.set_now_artist(first.artist.clone().into());
            app.set_quality_badge(first.quality_badge.clone().into());
        }
    }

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
    let settings_eq = Rc::clone(&settings);
    let cfg_eq = cfg_path.clone();
    app.on_cycle_eq(move || {
        if let Some(ui) = app_weak.upgrade() {
            let next = EqConfig::next_preset_name(ui.get_eq_preset().as_str());
            let cfg = engine_eq.set_eq_preset(next);
            ui.set_eq_preset(cfg.preset_name.clone().into());
            let mut s = settings_eq.borrow_mut();
            s.eq_preset = cfg.preset_name;
            let _ = save_settings(&cfg_eq, &s);
        }
    });

    let engine_xfade = Rc::clone(&engine);
    let settings_xfade = Rc::clone(&settings);
    let cfg_xfade = cfg_path.clone();
    app.on_crossfade_changed(move |secs| {
        engine_xfade.set_crossfade_secs(secs);
        let mut s = settings_xfade.borrow_mut();
        s.crossfade_secs = secs;
        let _ = save_settings(&cfg_xfade, &s);
    });

    let app_weak = app.as_weak();
    let engine_gapless = Rc::clone(&engine);
    let settings_gapless = Rc::clone(&settings);
    let cfg_gapless = cfg_path.clone();
    app.on_toggle_gapless(move || {
        if let Some(ui) = app_weak.upgrade() {
            let next = !ui.get_gapless();
            ui.set_gapless(next);
            engine_gapless.set_gapless(next);
            let mut s = settings_gapless.borrow_mut();
            s.gapless = next;
            let _ = save_settings(&cfg_gapless, &s);
        }
    });

    let engine_vol = Rc::clone(&engine);
    let settings_vol = Rc::clone(&settings);
    let cfg_vol = cfg_path.clone();
    app.on_volume_changed(move |vol| {
        engine_vol.set_volume(vol);
        let mut s = settings_vol.borrow_mut();
        s.volume = vol;
        let _ = save_settings(&cfg_vol, &s);
    });

    let app_weak = app.as_weak();
    let settings_search = Rc::clone(&settings);
    app.on_search_changed(move |query| {
        if let Some(ui) = app_weak.upgrade() {
            let hits = search_tracks(&settings_search.borrow().queue, query.as_str());
            ui.set_search_results(track_labels(&hits));
        }
    });

    let app_weak = app.as_weak();
    let settings_select = Rc::clone(&settings);
    let engine_select = Rc::clone(&engine);
    let tx_select = lyrics_tx.clone();
    app.on_select_track(move |index| {
        let Some(track) = settings_select.borrow().queue.get(index as usize).cloned() else {
            return;
        };
        if let Some(ui) = app_weak.upgrade() {
            ui.set_now_title(track.title.clone().into());
            ui.set_now_artist(track.artist.clone().into());
            ui.set_quality_badge(track.quality_badge.clone().into());
            ui.set_active_screen(3);
        }
        if let Some(ref path) = track.local_path {
            let _ = engine_select.load_file(path);
        }
        // Fetch synced lyrics from LRCLIB on a worker thread without blocking UI.
        let artist = track.artist.clone();
        let title = track.title.clone();
        let dur_secs = (track.duration_ms > 0).then_some(track.duration_ms / 1000);
        let tx_bg = tx_select.clone();
        thread::spawn(move || {
            let fetched = fetch_lyrics(&artist, &title, dur_secs);
            if !fetched.is_empty() {
                let _ = tx_bg.send(fetched);
            }
        });
    });

    // Advance playback clock & synced lyric highlight from live engine (or demo clock).
    let app_weak = app.as_weak();
    let engine_tick = Rc::clone(&engine);
    let lyrics_tick = Rc::clone(&lyrics_state);
    let timer = Timer::default();
    let mut demo_pos_ms: u64 = 0;
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
        move || {
            while let Ok(fetched) = lyrics_rx.try_recv() {
                *lyrics_tick.borrow_mut() = fetched;
                if let Some(ui) = app_weak.upgrade() {
                    ui.set_active_lyric_index(0);
                }
            }
            if let Some(ui) = app_weak.upgrade() {
                let snap = engine_tick.snapshot();
                if engine_tick.has_live_decoder() {
                    ui.set_quality_badge(snap.quality_badge.into());
                }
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
                let lines = lyrics_tick.borrow();
                if !lines.is_empty() {
                    let idx = LyricLine::active_index(&lines, pos_ms);
                    ui.set_active_lyric_index(idx as i32);
                    ui.set_active_lyric_text(lines[idx].text.clone().into());
                }
            }
        },
    );

    app.run()
}
