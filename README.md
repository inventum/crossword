# Crossword

A desktop crossword player built with Tauri 2: a pure Rust core, a TypeScript UI, and a Rust shell that connects them.

Each puzzle is a generated 10×10 grid in which every entry has a clue. A thesaurus panel suggests words that fit the active entry's length and filled letters.

> **Status:** in development. macOS first. The product and technical spec is in [docs/SPEC.md](docs/SPEC.md).

## Features

- Play generated 10×10 puzzles. No authored puzzle pack is bundled.
- Arrow-key and Tab navigation, with auto-advance to the next open entry.
- Check and reveal at letter, word, and puzzle scope.
- Completion detection, with progress saved and resumed on launch.
- Thesaurus panel constrained by the active entry, for example `_A_E`.
- Offline after first launch. The word list is downloaded once at install.

## Getting started

### Prerequisites

- Rust 1.90 or newer (the `src-tauri` crate; `core` targets 1.75)
- Node.js with npm
- Tauri 2 prerequisites for macOS, plus the Tauri CLI: `cargo install tauri-cli --version "^2"`
- Python 3, only for the thesaurus build script

### Install UI dependencies

```sh
npm --prefix ui-web install
```

### Run in development

```sh
cargo tauri dev
```

The UI is served by Vite on `http://localhost:1420`.

### Build the macOS app

```sh
cargo tauri build
```

Bundles are written under `target/release/bundle/`.

### First launch

On first launch the app downloads its word list and dictionary, then checks them against pinned hashes:

- `xwordlist.dict` from [Crossword-Nexus/collaborative-word-list](https://github.com/Crossword-Nexus/collaborative-word-list)
- `dictionary.jsonl.gz` and `LICENSE-DATA.md` from [CloudBytes-Academy/English-Dictionary-Open-Source](https://github.com/CloudBytes-Academy/English-Dictionary-Open-Source)

Later launches run offline.

### Browser

[inventum.github.io/crossword](https://inventum.github.io/crossword/) plays the UTC daily in the browser. The puzzle files are published on `gh-pages`. They are not in this repository.

## Development

### Make targets

| Target | What it runs |
|--------|--------------|
| `make build` | `npm --prefix ui-web ci` when `tsc` is missing, then `cargo tauri build --bundles app` |
| `make dmg` | Same UI install, then `cargo tauri build --bundles dmg`. The disk image is under `target/release/bundle/dmg/` |
| `make test` | `cargo test --workspace --locked` |
| `make validate-puzzles` | Puzzle and grid tests in `core` |
| `make data-thesaurus WN_DIR=... LEXICON_DIR=...` | Builds `thesaurus.json` from a local WordNet dictionary directory |
| `make fill-check LEXICON_DIR=...` | Runs the fill-search proof of concept on a 10×10 grid with a time budget |
| `make web` | `npm ci` when `tsc` is missing, then `npm run typecheck` and `npm test` in `ui-web` |
| `make wasm` | Builds `crossword-wasm` for `wasm32-unknown-unknown` and writes `ui-web/src/daily/pkg`. If the active `rustc` has no wasm32 standard library and `rustup` is not on `PATH`, this installs a private toolchain and the locked `wasm-bindgen` under `~/.cache/crossword-wasm-sdk` |
| `make daily LEXICON_DIR=...` | Writes the UTC window with `daily`. `DAILY_OUT` defaults to `daily-out`, `DAILY_DAYS` to 14, and `DAILY_FROM` sets `--from` |

Targets that need variables print a skip message when those variables are unset.

### Frontend checks

```sh
cd ui-web
npm run typecheck
npm test
```

### Repository layout

```
core/           Puzzle model, fill, thesaurus, wire types, daily bundle
src-tauri/      Tauri 2 shell: session, menu, first-launch lexicon install
ui-web/         TypeScript UI (Vite, Vitest): grid and clue rendering, thesaurus, keymap
wasm/           Browser host for one precomputed daily puzzle
scripts/        build_thesaurus.py, which builds thesaurus.json from WordNet
data/fixtures/  Test puzzles, invalid puzzle files, and a mini thesaurus
docs/           SPEC.md (product and technical spec), RUNBOOK.md (desktop plan), browser-daily.md (static daily demo)
```

### Design rules

- The Rust core has no Tauri dependency and holds the puzzle rules.
- The frontend renders state it receives. It does not hold game logic.
- The wire types live in `core/src/wire.rs`. The desktop shell re-exports them from `src-tauri/src/dto.rs` and adds notices and the clock.

## License

The source code is [MIT](LICENSE), copyright (c) 2026 Vijay Shastry.

The word list and dictionary are downloaded on first launch and are not covered by that license. Their notices are in [ATTRIBUTION.md](ATTRIBUTION.md).
