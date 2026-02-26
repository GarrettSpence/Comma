# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What This Is

Comma is a just-intonation digital keyboard synthesizer built in Rust. It explores microtonal music through isomorphic hexagonal keyboard layouts, allowing players to play and navigate ratio-based pitch systems in real time.

## Commands

```bash
cargo run           # Run in debug mode
cargo run --release # Run with full audio performance optimizations
cargo build --release
```

No tests are configured.

## Architecture

The app is structured around three concerns that communicate through shared state:

**Audio engine** ([src/audio.rs](src/audio.rs)): `cpal`-based real-time synthesis. Maintains a map of active notes by frequency, each with a phase accumulator. Fade-out envelopes on note release prevent clicks. The audio callback runs on a separate thread; notes are added/removed via an `Arc<Mutex<...>>` shared with the UI.

**Keyboard layouts** ([src/keyboard.rs](src/keyboard.rs), [src/hexlander.rs](src/hexlander.rs)): Two switchable layouts, both using pointy-top hexagons with axial coordinate math for hit detection.
- **Bosanquet** (`keyboard.rs`): 280-key 31-EDO grid. Fixed tuning: right = +2 EDO steps, up = +5 EDO steps.
- **Hexlander** (`hexlander.rs`): 52-key dual-hand layout (2 × 19 main keys + 2 × 7 thumb keys). User-configurable ratio assignments per key. Supports an edit mode for remapping keys. This is the default layout on startup.

**App/UI** ([src/app.rs](src/app.rs)): `eframe`/`egui` application. Owns all state and drives the render loop. Implements:
- Layout switching between Bosanquet and Hexlander
- **Harmonic mode**: 440 Hz fixed fundamental
- **Melodic mode**: last-played note becomes the new fundamental, shifting all future frequencies
- Frequency timeline visualization showing ratio markers (1:2 through 3:2 etc.)
- Edit mode UI for Hexlander key assignments

**Config persistence** ([src/config.rs](src/config.rs)): Saves/loads Hexlander key ratio assignments and thumb actions as JSON (`hexlander_map.json`). Includes migration logic for older config formats.

## Key Concepts

- **Ratio-based pitch**: Frequencies are expressed as rational ratios (e.g. `3/2`, `5/4`) relative to a fundamental. The Hexlander layout maps each key to a user-assigned ratio.
- **Melodic mode shifting**: When a new note is played in melodic mode, the fundamental updates to that note's frequency, and all key frequencies recalculate relative to it.
- **Axial hex coordinates**: Both layouts use axial (q, r) coordinates for hexagon positioning and collision detection. The `point_in_hex` function handles pointy-top orientation.
