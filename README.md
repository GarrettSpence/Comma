# Comma

A just-intonation microtonal synthesizer with an isomorphic hexagonal keyboard, built in Rust.

Comma lets you play and explore ratio-based pitch systems in real time. Instead of fixed 12-tone equal temperament, every note is tuned to a pure mathematical ratio relative to a shifting fundamental — so the harmonic relationships between notes are always exact.

![screenshot placeholder](docs/screenshot.png)

## Features

- **Two keyboard layouts**: Bosanquet-Wilson (31-EDO grid) and Hexlander (dual-hand, fully remappable)
- **Harmonic and melodic modes**: In melodic mode, each note you play becomes the new fundamental, shifting all future pitches relative to it
- **Editable key mappings**: Assign any ratio to any key in the Hexlander layout; mappings persist across sessions
- **Frequency timeline**: Visual display showing ratio markers within the 1:2 octave range
- **Polyphonic**: Multiple simultaneous notes with fade-out envelopes to prevent clicks on release

## Getting Started

### Prerequisites

- [Rust](https://rustup.rs) (stable)
- **Linux only**: `sudo apt install libasound2-dev pkg-config`

### Run

```bash
cargo run --release
```

> Use `--release` for best audio performance. Debug builds may cause audio glitches under load.

## Usage

| Action | Description |
|---|---|
| Click / tap keys | Play notes |
| Switch layout | Toggle between Bosanquet and Hexlander |
| Switch mode | Toggle between Harmonic (fixed 440 Hz root) and Melodic (shifting root) |
| Edit mode | Reassign ratios to Hexlander keys |

Key bindings are shown in the UI.

## Layouts

**Hexlander** (default) — A 52-key split layout designed for two-handed play. 19 main keys per hand plus 7 thumb keys per hand. Each key is assigned a ratio (e.g. `3/2`, `5/4`) relative to the current fundamental. Fully remappable.

**Bosanquet** — A 280-key grid tuned to 31-EDO. Right = +2 steps, up-right = +5 steps. Good for exploring the full 31-tone system.

## Configuration

Key ratio assignments are saved to `hexlander_map.json` in the working directory. You can edit this file directly or use the in-app edit mode.

## Tech Stack

- [Rust](https://www.rust-lang.org/)
- [cpal](https://github.com/RustAudio/cpal) — cross-platform audio
- [egui](https://github.com/emilk/egui) / [eframe](https://github.com/emilk/egui/tree/master/crates/eframe) — immediate-mode UI

## Architecture

The app is structured around four source files, each owning a distinct concern:

**[src/audio.rs](src/audio.rs)** — `cpal`-based real-time synthesis. Maintains a map of active notes by frequency, each with a phase accumulator. Fade-out envelopes on note release prevent clicks. The audio callback runs on a separate thread; notes are added/removed via an `Arc<Mutex<...>>` shared with the UI.

**[src/keyboard.rs](src/keyboard.rs) / [src/hexlander.rs](src/hexlander.rs)** — The two switchable layouts, both using pointy-top hexagons with axial coordinate math for hit detection.
- **Bosanquet** (`keyboard.rs`): 280-key 31-EDO grid. Fixed tuning: right = +2 EDO steps, up-right = +5 EDO steps.
- **Hexlander** (`hexlander.rs`): 52-key dual-hand layout (2 × 19 main keys + 2 × 7 thumb keys). User-configurable ratio assignments per key. Default layout on startup.

**[src/app.rs](src/app.rs)** — `eframe`/`egui` application. Owns all state and drives the render loop. Handles layout switching, harmonic/melodic mode, the frequency timeline, and the Hexlander edit mode UI.

**[src/config.rs](src/config.rs)** — Saves/loads Hexlander key ratio assignments and thumb actions as JSON (`hexlander_map.json`). Includes migration logic for older config formats.

### Key Concepts

- **Ratio-based pitch**: Frequencies are expressed as rational ratios (e.g. `3/2`, `5/4`) relative to a fundamental.
- **Melodic mode shifting**: When a note is played in melodic mode, the fundamental updates to that note's frequency and all key frequencies recalculate relative to it.
- **Axial hex coordinates**: Both layouts use axial (q, r) coordinates for hexagon positioning and hit detection. `point_in_hex` handles pointy-top orientation.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).
