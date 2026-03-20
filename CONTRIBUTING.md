# Contributing to Comma

Contributions are welcome. Here's how to get set up and what to keep in mind.

## Getting Started

1. Install Rust: https://rustup.rs
2. **Linux only**: `sudo apt install libasound2-dev pkg-config`
3. `cargo run` to build and launch

## Development

```bash
cargo run           # debug build
cargo run --release # release build (better audio performance)
cargo fmt           # format code
cargo clippy        # lint
```

There are no automated tests currently. Manual testing against real audio output is the main verification path.

## Making Changes

- Open an issue before starting large changes
- Keep PRs focused — one concern per PR
- The four source files map to four concerns (audio, app, keyboard layouts, config) — try to keep changes contained to the relevant file

## Architecture

See the [Architecture section in README.md](README.md#architecture) for an overview of the codebase.

## Reporting Bugs

Open a GitHub issue. Include your OS, what you did, and what you expected vs. what happened. Audio issues are often platform-specific, so OS details matter.
