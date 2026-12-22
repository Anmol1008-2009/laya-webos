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

fn rgba_to_slint(rgba: u32) -> slint::Color {
    slint::Color::from_argb_encoded(((rgba & 0xFF) << 24) | (rgba >> 8))
}

fn palette_for_index(idx: usize) -> ArtworkPalette {
    let seeds: [(u8, u8, u8); 4] = [
        (250, 45, 72),  // Rose / Midnight Echoes
        (59, 130, 246), // Cobalt / Velvet Horizon
        (20, 184, 166), // Teal / Quiet Signals
        (139, 92, 246), // Violet / Night Drive
    ];
    let (r, g, b) = seeds[idx % seeds.len()];
    ArtworkPalette::from_seed_rgb(r, g, b)
}

fn apply_palette(ui: &App, p: ArtworkPalette) {
    ui.set_bg_color(rgba_to_slint(p.background));
    ui.set_glow_color(rgba_to_slint(p.ambient_glow));
    ui.set_surface_color(rgba_to_slint(p.surface));
    ui.set_accent_color(rgba_to_slint(p.accent));
}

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

fn update_lyrics_view(ui: &App, lines: &[LyricLine], idx: usize) {
    let get = |i: Option<usize>| -> SharedString {
        i.and_then(|k| lines.get(k))
            .map(|l| l.text.clone().into())
            .unwrap_or_default()
    };
    ui.set_active_lyric_index(idx as i32);
    ui.set_prev_lyric_text(get(idx.checked_sub(1)));
    ui.set_active_lyric_text(get(Some(idx)));
    ui.set_next_lyric_text(get(idx.checked_add(1)));
    ui.set_next2_lyric_text(get(idx.checked_add(2)));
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
    let current_index = Rc::new(RefCell::new(0usize));
    let lyrics_state = Rc::new(RefCell::new(default_lyrics()));
    let (lyrics_tx, lyrics_rx) = mpsc::channel::<Vec<LyricLine>>();

    apply_palette(&app, palette_for_index(0));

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
        app.set_mirror_count(s.mirrors.hosts.len() as i32);
        app.set_queue_items(track_labels(&s.queue));
        app.set_search_results(track_labels(&s.queue));
        if let Some(first) = s.queue.first() {
            app.set_now_title(first.title.clone().into());
            app.set_now_artist(first.artist.clone().into());
            app.set_quality_badge(first.quality_badge.clone().into());
        }
    }

    let select_track_fn = {
        let app_weak = app.as_weak();
        let settings_sel = Rc::clone(&settings);
        let engine_sel = Rc::clone(&engine);
        let current_sel = Rc::clone(&current_index);
        let tx_sel = lyrics_tx.clone();
        Rc::new(move |idx: usize| {
            let queue_len = settings_sel.borrow().queue.len();
            if queue_len == 0 {
                return;
            }
            let clamped = idx % queue_len;
            *current_sel.borrow_mut() = clamped;
            let track = settings_sel.borrow().queue[clamped].clone();
            if let Some(ui) = app_weak.upgrade() {
                ui.set_now_title(track.title.clone().into());
                ui.set_now_artist(track.artist.clone().into());
                ui.set_quality_badge(track.quality_badge.clone().into());
                ui.set_active_screen(3);
                apply_palette(&ui, palette_for_index(clamped));
            }
            if let Some(ref path) = track.local_path {
                let _ = engine_sel.load_file(path);
            }
            let artist = track.artist.clone();
            let title = track.title.clone();
            let dur_secs = (track.duration_ms > 0).then_some(track.duration_ms / 1000);
            let tx_bg = tx_sel.clone();
            thread::spawn(move || {
                let fetched = fetch_lyrics(&artist, &title, dur_secs);
                if !fetched.is_empty() {
                    let _ = tx_bg.send(fetched);
                }
            });
        })
    };

    {
        let f = Rc::clone(&select_track_fn);
        app.on_select_track(move |idx| {
            if idx >= 0 {
                f(idx as usize);
            }
        });
    }
    {
        let f = Rc::clone(&select_track_fn);
        let settings_p = Rc::clone(&settings);
        let cur_p = Rc::clone(&current_index);
        app.on_prev_track(move || {
            let len = settings_p.borrow().queue.len();
            if len > 0 {
                let prev = (*cur_p.borrow() + len - 1) % len;
                f(prev);
            }
        });
    }
    {
        let f = Rc::clone(&select_track_fn);
        let cur_n = Rc::clone(&current_index);
        app.on_next_track(move || {
            let next = *cur_n.borrow() + 1;
            f(next);
        });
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
    let settings_move = Rc::clone(&settings);
    let cfg_move = cfg_path.clone();
    app.on_move_queue_item(move |from, to| {
        if from < 0 || to < 0 {
            return;
        }
        let mut s = settings_move.borrow_mut();
        let len = s.queue.len();
        let (f, t) = (from as usize, to as usize);
        if f >= len || t >= len || f == t {
            return;
        }
        s.queue.swap(f, t);
        let labels = track_labels(&s.queue);
        let _ = save_settings(&cfg_move, &s);
        if let Some(ui) = app_weak.upgrade() {
            ui.set_queue_items(labels);
        }
    });

    // Advance playback clock, ambient breathing phase, and multi-line lyrics.
    let app_weak = app.as_weak();
    let engine_tick = Rc::clone(&engine);
    let lyrics_tick = Rc::clone(&lyrics_state);
    let timer = Timer::default();
    let mut demo_pos_ms: u64 = 0;
    let mut tick_count: u64 = 0;
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
        move || {
            tick_count += 1;
            while let Ok(fetched) = lyrics_rx.try_recv() {
                *lyrics_tick.borrow_mut() = fetched;
                if let Some(ui) = app_weak.upgrade() {
                    let lines = lyrics_tick.borrow();
                    update_lyrics_view(&ui, &lines, 0);
                }
            }
            if let Some(ui) = app_weak.upgrade() {
                // Gentle sine sway for OLED burn-in safety on ambient glow.
                ui.set_ambient_phase((tick_count as f32 * 0.08).sin());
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
                    update_lyrics_view(&ui, &lines, idx);
                }
            }
        },
    );

    app.run()
}
