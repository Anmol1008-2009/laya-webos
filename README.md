# laya-webos

Native Rust lossless FLAC music player for **LG webOS TV**, inspired by [Laya](https://github.com/impin2rex/Laya).

> **Status:** Early development (Phase 2 scaffold). No `.ipk` release is published yet — source and releases will be published together when ready.

## Stack
- **UI:** [Slint 1.19](https://slint.dev) + [`slint-webos`](https://github.com/sundermann/slint-webos) (SDL-webOS + FemtoVG / OpenGL ES)
- **Target:** `armv7-unknown-linux-gnueabi` (LG webOS 4.x+)
- **Audio (planned Phase 3):** `symphonia` → 10-band biquad parametric EQ (`src/audio.rs`) → `rubato` (48 kHz f32 stereo) → PulseAudio/SDL2, gapless & 0–12s crossfade
- **Theme & Lyrics:** Artwork-driven dark frosted-glass palette (`src/theme.rs`) and word/syllable-synced LRC model (`src/lyrics.rs`), modeled after Laya

## Build (Docker / GitHub Actions)
```bash
docker build -t laya-webos-build .
docker run --rm -v "$PWD:/work" laya-webos-build
```

## License
GNU General Public License v3.0 (GPL-3.0) — inspired by [impin2rex/Laya](https://github.com/impin2rex/Laya) and [danzig666/ytnative](https://github.com/danzig666/ytnative).
