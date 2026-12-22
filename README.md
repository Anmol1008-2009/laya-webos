# laya-webos

Native Rust lossless FLAC music player for **LG webOS TV**, inspired by [Laya](https://github.com/impin2rex/Laya) and [ytnative](https://github.com/danzig666/ytnative).

No browser. No Android runtime. No JavaScript UI. GPU-rendered via **Slint 1.19 + `slint-webos` (SDL-webOS / OpenGL ES)** with pure-Rust audio decoding and TLS.

> **Status:** v0.1.0 ready for TV testing. CI builds and verifies the ARM `.ipk` artifact on every push; **no public GitHub Release is published until final sign-off**.

---

## Features Implemented
- **Laya-inspired frosted-glass TV UI (`ui/app.slint`)**
  - Dynamic artwork-driven theme palette (`src/theme.rs`) — backdrop gradient, radial ambient glow, frosted surfaces, and legible accent derived per track
  - 6 screens: **Home** (shelves), **Search** (webOS OSK-ready + live filter), **Album Detail** (tracklist + Play All), **Now Playing** (ambient cover, transport, multi-line synced lyrics), **Queue** (reorder `Up`/`Down` + play), and **Settings**
  - Remote-first navigation (`FocusScope`): D-pad Left/Right track skip on Now Playing, OK/Space play/pause, Back/Escape returns Home, Magic Remote pointer support
  - OLED burn-in friendly ambient breathing glow
- **Pure-Rust Audio Engine (`src/audio/`)**
  - Decoding via **`symphonia`** (FLAC, ALAC, AAC, MP3, Ogg/Vorbis, WAV, PCM) + live quality badge (e.g. `24-bit / 192 kHz FLAC`)
  - **10-band stereo biquad parametric EQ** (20 cascaded filters, click-free updates, soft-clip guard) with AutoEQ-style presets (`Flat`, `Warm`, `Harman TV`, `Vocal`, `Late Night`)
  - **4-point Hermite cubic stereo resampler** targeting LG webOS **48 kHz f32 stereo** (handles 44.1 / 48 / 88.2 / 96 / 176.4 / 192 kHz)
  - **Equal-power crossfade (0–12s)** and gapless handoff mixer
  - **SDL2 / PulseAudio** playback callback with graceful headless fallback
- **Metadata, Lyrics & Persistence (`src/provider/`, `src/lyrics.rs`, `src/store.rs`)**
  - Pure-Rust HTTPS via **`ureq` + `rustls`** (zero system OpenSSL dependency on webOS)
  - Standard & enhanced **word/syllable-synced LRC parser** (`[mm:ss.xx]` + `<mm:ss.xx>word`)
  - Background **LRCLIB** fetcher (`https://lrclib.net/api/get`) with synced → plain fallback
  - Round-robin **`MirrorPool`** + **`duration_matches`** verifier (mirrors Laya's defensive source design)
  - Atomic JSON persistence (`~/.config/laya-webos/settings.json`) for EQ preset, crossfade, gapless, volume, queue order, and mirror hosts

---

## Settings & Mirrors (`settings.json`)
Settings are stored atomically at `$XDG_CONFIG_HOME/laya-webos/settings.json` (or `$HOME/.config/laya-webos/settings.json`):

```json
{
  "eq_preset": "Harman TV",
  "crossfade_secs": 3.0,
  "gapless": true,
  "volume": 1.0,
  "mirrors": {
    "hosts": []
  },
  "queue": []
}
```

---

## Build from Source

### Cross-compile for LG webOS (`armv7-unknown-linux-gnueabi`)
```bash
docker build -t laya-webos-build .
docker run --rm -v "$PWD:/work" laya-webos-build \
  cargo build --release --target armv7-unknown-linux-gnueabi --bin laya-webos
```

### Package `.ipk`
See [webos/README.md](webos/README.md). Every push runs GitHub Actions (`.github/workflows/ci.yml`) to verify `cargo fmt`, unit tests, ARM ELF ABI/static linkage, and upload the `.ipk` CI artifact.

### Install on LG webOS TV
**Developer Mode (`ares-cli`):**
```bash
ares-install -d tv dist/io.github.anmol1008.laya_0.1.0_arm.ipk
ares-launch -d tv io.github.anmol1008.laya
```

**Rooted TV (SSH / Homebrew Channel):**
Copy the `.ipk` to `/tmp/` and run:
```bash
luna-send-pub -n 1 'luna://com.webos.appInstallService/dev/install' \
  '{"id":"io.github.anmol1008.laya","ipkUrl":"/tmp/io.github.anmol1008.laya_0.1.0_arm.ipk","subscribe":true}'
```

---

## Roadmap (Post-v0.1.0 TV Testing)
- Remote lossless stream adapter plugged into `MirrorPool` + `AudioEngine`
- Downscaled album art texture cache (320px shelf thumbs, 1280px Now Playing only)
- Optional dual-path `StarfishMediaAPIs` backend for Dolby Atmos / eARC passthrough
- Interactive per-band EQ sliders in Settings

---

## Credits & License
- Inspired by [impin2rex/Laya](https://github.com/impin2rex/Laya) (GPL-3.0)
- webOS platform & packaging powered by [sundermann/slint-webos](https://github.com/sundermann/slint-webos) (MIT) and [buildroot-nc4](https://github.com/openlgtv/buildroot-nc4)
- webOS architectural reference: [danzig666/ytnative](https://github.com/danzig666/ytnative) (GPL-3.0)

Licensed under the **GNU General Public License v3.0** — see [LICENSE](LICENSE).
