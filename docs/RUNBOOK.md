# Crossword Desktop — Implementation Runbook

**Spec:** [SPEC.md](SPEC.md) Draft v0.11 (source of truth)  
**Base:** branch `poc` at `dc7825d`  
**Repo:** `/Users/vijay/git/personal/crossword`  
**Goal:** Implement the spec in parallel work packages. Each package owns a disjoint set of files for its wave.

This runbook assigns files and acceptance checks. It does not restate the grid rules. Those are in SPEC.md §4–§6 and §8.7.

---

## 1. What already exists

Do not rewrite this code. Read it and call it.

| Path | State at `dc7825d` |
|------|--------------------|
| `core/src/template.rs`, `template_gen.rs`, `fill.rs`, `wordlist.rs`, `core/src/bin/fill_poc.rs` | Template generator, fill search, `WORD;score` index, and a small CLI. `cargo test -p xword-core --locked`: **30 passed**, 7 suites (2026-11-29) |
| `GenParams::for_size(10, 10)` | Falls through to the generic arm: 8%..=40% of the cells (8..=40 black squares). The decided floor is 20. SPEC.md §5.1 |
| `GenParams::for_size(15, 15)` | 36..=40 black squares, 3-letter cap 10. Leave this arm alone |
| `src-tauri/`, `ui-web/`, `Makefile`, `.gitignore` | Absent |
| Lexicon files | Not in git. Install downloads them. SPEC.md §8.7 |
| `docs/fill-search-speed.md`, `docs/wireframe.html` | Untracked. Do not delete, move, or stage them |

`fill_poc` reads a `WORD;score` file. It does not read CloudBytes and it does not check clues. Clue attachment is the lexicon cache, not this binary.

There is no desktop app.

---

## 2. Global rules

Every subagent follows these. The orchestrator rejects a package that breaks one.

1. **Ownership.** Edit only paths listed under Owned for your package. Read anything else. A change outside Owned is a report, not an edit. A path you created in an earlier wave is not yours once a later package lists it.
2. **Do not start early.** Wait until the orchestrator says your wave's base commit is merged.
3. **Spec wins,** except where §3 of this runbook records a decision. Do not edit anything under `docs/`.
4. **Unread files stay read-only.** That includes `core/src/fill.rs`, `core/src/wordlist.rs`, `core/src/template.rs`, `core/src/bin/fill_poc.rs`, and every file you do not own.
5. **Git root.** Every git command uses `git -C /Users/vijay/git/personal/crossword`. `/Users/vijay/git/personal` is a different repository. Never stage or commit from there. Never run git in a worktree with that parent as the discovered root.
6. **Branches.** No commits to `main` or `poc`. Your branch is `impl/wp-N` in your worktree. Commit only Owned paths. Do not push. Do not merge to `poc` or `main`.
7. **Worktree.** `/Users/vijay/git/personal/crossword-wt/wp-N`, created with `git -C /Users/vijay/git/personal/crossword worktree add -b impl/wp-N /Users/vijay/git/personal/crossword-wt/wp-N <base>`.
8. **Baseline.** `cargo test -p xword-core --locked` stays green. The count may rise from 30. It may not fall. Do not delete or weaken an existing test.
9. **No lexicon in the tree.** Do not commit `xwordlist.dict`, `dictionary.jsonl.gz`, `thesaurus.json`, a derived fill cache, or a WordNet download. Tests use fixtures under `data/fixtures/` or bytes in the test source.
10. **No network in tests.** Default `cargo test` and `npm test` must pass with the network off. Nobody but the orchestrator runs `make fill-check`.
11. **Lockfile.** Only WP-0 may change `Cargo.lock`, `core/Cargo.toml`, `src-tauri/Cargo.toml`, `ui-web/package.json`, or `ui-web/package-lock.json`.
12. **Core types.** `Puzzle`, `PlayState`, `Template`, and `Word` do not derive `Serialize` or `Deserialize`. There is no `Grid` struct. `puzzle_file.rs` and `persist.rs` may derive serde. The desktop wire types live in `src-tauri/src/dto.rs` only.
13. **Core MSRV.** `core` stays `rust-version = "1.75"`. `src-tauri` is `1.90`. If a new crate refuses 1.75, pin an older crate. Do not raise the core value.
14. **Timeouts.** Prefix long commands with `timeout` or `gtimeout` when that binary exists. Cargo commands use `--locked` after WP-0.
15. **No nested agents.** Do not spawn subagents.

Report, at most 15 lines: branch, Owned paths committed, tests run and their results, any contract mismatch marked `BLOCKED`.

---

## 3. Decisions

These close gaps an agent would otherwise invent. They override a conflicting sentence in the spec.

| ID | Decision |
|----|----------|
| D-1 | Plural stem, first candidate that is a CloudBytes headword with `pos == "noun"`. Gates: length ≥ 5 and `IES`→`Y`; else length ≥ 5 and drop `ES`; else length ≥ 4, drop a final `S` that is not `SS`. A miss, or a headword that is not a noun, is skipped and the next pattern is tried. A stem that is also a verb still counts. This is the rule that produces 51,210 plurals and a 201,520-word fill list. |
| D-2 | SPEC.md §10 says "Network: None." That row means play. The only network use is the install download in §8.7. `persist.rs`, `reduce`, and `dispatch` do not open sockets. |
| D-3 | `PlayState.seed` is the generator cursor. `puzzle_id` is `seed-{seed}` (example `seed-1`). `NewPuzzle { seed: Option<u64> }`: `Some` loads that seed; `None` is the new-puzzle key and scans forward from `seed + 1`. Startup uses `Some(saved)` or `Some(1)`, never `None`. The seed lives in `progress/current.json`. There is no second cursor file, no catalog, and no `defaultPuzzle` key. |
| D-4 | `GenParams::for_size(10, 10)` returns black squares 20..=40 and a 3-letter cap of 10. Do not change the `(15, 15)`, `(5, 5)`, or `(7, 7)` arms. |
| D-5 | `template::Dir` stays the across/down slot direction. Keyboard arrows are `play::Nav`. Do not edit `template.rs`. |
| D-6 | Check actions write `wrong` or `correct` marks and never return the expected letter. Reveal writes the solution letter into the cell and sets `helped`. `helped` is never cleared for that puzzle. |
| D-7 | Thesaurus results may contain the puzzle's answer (SPEC.md Q8). The reducer does not filter it out. |
| D-8 | Esc closes the thesaurus. It does not quit. Auto-advance defaults on. There is no Ctrl+R binding in the spec. Do not add one. |
| D-9 | WordNet's download URL is not pinned. Do not invent one. `build_thesaurus.py` reads a local `--wn-dir`. The installer does not fetch WordNet until SPEC.md §8.7 gains a URL and a hash. |
| D-10 | `LICENSE-DATA.md` and the Nexus `LICENSE` have no pinned hash. Save them on download. Do not treat a missing hash as a mismatch. The two SHA-256 values in §8.7 are hard failures. |
| D-11 | Gecode grids, `.puz` import, rebus, 21×21, and an in-app editor are out of scope. The §5.2 15×15 fill probe is not an exit test. |
| D-12 | Do not rewrite `Search::dfs`, the bitset walk, or `fill_poc`. The only edit to `template_gen.rs` is WP-4. |
| D-13 | Validation returns errors and warnings separately. V1–V7 are errors. V4 is always an error. V8 is a warning. A warning does not reject the file. |
| D-14 | The only session struct is `xword_core::app::Session`. Desktop `session.rs` stores `Mutex<app::Session>` inside `AppState`. It does not define another `Session`. `PlayState.direction` is `template::Dir`. |
| D-15 | The seed scan is single-threaded and ordered, so the grid shown is the lowest solved seed. Do not spawn the five-solver pool from SPEC.md §5.1. Each try uses 5 seconds and a node budget of 20_000. `Ctx.scan_attempts` caps the walk: production 50, tests that pass `NewPuzzle { seed: None }` use 1. `Some` does not scan. A new puzzle starts with `helped == false`. |
| D-16 | No package reads `~/.config/crossword/config.toml`. `Ctx.auto_advance` is true. Confirm UI lives in the render package. `keyToAction` still returns the action. The dialog consumes Esc while it is open. Reveal-puzzle is not a key. Meta+Q is not a key. |
| D-17 | `check_hashes(dir, pins)` takes the expected digests. `production_pins()` returns the two §8.7 SHA-256 values. A unit test passes digests of its fixture bytes. Accepting a fixture directory does not require the real lexicon. |
| D-18 | No `anyhow` crate. `from_path` and `from_json_str` return `Result<Self, ThesaurusError>`. `Pattern::parse` returns `Result<Pattern, PatternError>`. |

---

## 4. Frozen contracts

WP-0 puts these names in the tree as real definitions. Later packages fill function bodies. They do not rename types, fields, or serde tags.

### 4.1 Core

`Puzzle` fields, and no others: `id: String`, `title: String`, `author: String`, `rows: usize`, `cols: usize`, `solution: Vec<Option<char>>` (`None` is a block), `clues_across: Vec<Clue>`, `clues_down: Vec<Clue>`. `Clue` is `number: u16`, `text: String`. `grid.rs` is numbering helpers over that mask. It is not a second puzzle store.

`PlayState` fields: `puzzle_id: String`, `seed: u64`, `letters: Vec<Option<char>>`, `marks: Vec<Mark>`, `cursor: (usize, usize)`, `direction: template::Dir`, `phase` (`Playing` or `Solved`), `helped: bool`, `elapsed_ms: u64`. `letters` is row-major and the same length as `solution`.

`Mark`: `None`, `Wrong`, `Correct`, `Revealed`.

`app::Session` fields: `puzzle: Puzzle`, `state: PlayState`, `rng: rand::rngs::StdRng`, `panel: ThesaurusPanel`. Generation uses the `u64` seed. `Session::from_puzzle(puzzle, seed)` builds this without calling the solver. `helped` starts false.

`ThesaurusPanel`: `open: bool`, `query: String`, `results: Option<SearchResult>`, `status: Option<String>`, `match_length: bool`, `match_pattern: bool`, `exclude_filled: bool`, `include_gloss: bool`. The first three default true. `include_gloss` defaults false.

`Action`:

- `NewPuzzle { seed: Option<u64> }`
- `Navigate(Nav)` with `Nav` = `Left`, `Right`, `Up`, `Down`
- `NextEntry`, `PrevEntry`, `ToggleDirection`, `SetCursor { row: usize, col: usize }`
- `TypeLetter(char)`, `Backspace`, `Delete`
- `CheckLetter`, `CheckWord`, `CheckPuzzle`
- `RevealLetter`, `RevealWord`, `RevealPuzzle`
- `ThesaurusOpen`, `ThesaurusClose`, `ThesaurusQuery(String)`, `ThesaurusPick(String)`, `ThesaurusSetFilter { name: String, value: bool }`

Filter names are `length`, `pattern`, `excludeFilled`, and `gloss`. The DTO rejects any other name with `DtoError::InvalidFilter` before `reduce`. `reduce` does not return `DtoError`.

```text
reduce(session: &mut app::Session, action: Action, ctx: &Ctx<'_>)
```

`Ctx<'a>` holds `lexicon: &'a Lexicon`, `thesaurus: &'a ThesaurusIndex`, `source: &'a dyn PuzzleSource`, `auto_advance: bool`, `scan_attempts: u32`. `PuzzleSource::puzzle_for_seed(&self, seed: u64) -> Result<Puzzle, GenStop>` is the only generation entry. The production type is `app::SeedSource`. `app::assemble(template, words, lexicon, seed)` is what `SeedSource` calls after `generate_template`. `GenStop` is `Timeout`, `Exhausted`, `NoTemplate`, `Unclued`, `NoLexicon`. `app::RejectingSource` returns `NoLexicon`. `Lexicon::empty()` and `ThesaurusIndex::empty()` build values with no entries. A phase that does not list the action is a no-op. Completion runs after a letter write, a reveal, and a thesaurus pick.

`ValidateOutcome { errors: Vec<String>, warnings: Vec<String> }`.

`puzzle_file::to_file(&Puzzle) -> PuzzleFile` and `puzzle_file::canonical_bytes(&PuzzleFile) -> Vec<u8>`. The digest of those bytes is `puzzleSha256`, lowercase hex. `PuzzleFile` field order is the SPEC.md §4.4 example: `schemaVersion`, `id`, `title`, `author`, `rows`, `cols`, `grid`, `rebus`, `clues`. `clues` is `{"across":[...],"down":[...]}`. `grid` uses `#` and uppercase letters. `rebus` is `{}`. `canonical_bytes` is compact JSON. `Puzzle` itself has no serde derive.

`ThesaurusIndex::from_path` and `from_json_str` return `Result<Self, ThesaurusError>` (D-18). No `from_embedded`. `search` limit is 50.

`ProgressFile` JSON names: `schemaVersion`, `puzzleId`, `puzzleSha256`, `seed`, `letters`, `marks`, `cursor`, `direction`, `helped`, `elapsedMs`, `completedAt`. `letters` are JSON `null` or a one-character string. `marks` are `none`, `wrong`, `correct`, `revealed`. `cursor` is `{"row":0,"col":0}`. `direction` is `across` or `down`. `completedAt` is an RFC3339 string or `null`. The clock is the caller's. Letters in the file are user or revealed letters only.

```text
persist::load(path, expected_sha256) -> Result<ProgressFile, PersistError>
persist::store(path, &ProgressFile) -> Result<(), PersistError>
```

`store` writes a temp file in the same directory and renames it. The same rule applies to `load_current(dir) -> Result<u64, PersistError>` and `store_current(dir, seed)`, whose file is `dir/current.json` with `schemaVersion` and `seed`. Puzzle progress is `dir/seed-{seed}.json`. A missing path is `PersistError::NotFound`. A digest that differs is `PersistError::HashMismatch`. The notice text is `saved progress did not match this puzzle`. Both errors mean the caller starts from an empty grid. Neither applies the file's letters.

```text
lexicon::production_pins() -> Pinned
lexicon::check_hashes(dir, pins) -> Result<(), LexiconError>
lexicon::load(dir) -> Result<Lexicon, LexiconError>
```

`load` gunzips `dictionary.jsonl.gz`, builds the clue cache, and writes `dir/fill-cache.txt` as `WORD;score` lines that `WordList::parse` and `fill_poc --words` can read. `Lexicon::clue(&self, word: &str) -> Option<&str>` and `Lexicon::word_list(&self) -> &WordList` are the reducer-facing API. `Pinned` is `xwordlist_sha256: String` and `dictionary_sha256: String`.

### 4.2 Desktop crate

`src-tauri` package name `xword-desktop`. It has both a lib and a bin:

```text
[lib]
name = "xword_desktop"
path = "src/lib.rs"

[[bin]]
name = "xword-desktop"
path = "src/main.rs"
test = false
```

`lib.rs` is `pub mod dto; pub mod session; pub mod install;` and `pub use session::reduce_dto;`. `main.rs` builds the Tauri app and calls those modules. Integration tests use `xword_desktop`, not a running process.

`get_state` and `dispatch` are the only play commands. `dispatch` returns `Result<UiState, String>` and does not download. A poisoned lock returns `"internal error"`.

```text
AppState { session: Mutex<app::Session>, lexicon_dir: PathBuf, pins: Option<Pinned> }
```

`install::lexicon_ready(dir, pins)` is true when `pins` is `None`, and otherwise when `check_hashes` succeeds. `dispatch` refuses `newPuzzle` while it is false, then calls `reduce`. The scan stays inside `reduce` (D-15). `session::production(dir) -> AppState` sets `pins` to `Some(production_pins())`. `main.rs` calls that. Tests build `AppState` with `pins: None`. `Notice { name, text }` is defined in `dto.rs`. `install::notices(dir) -> Vec<dto::Notice>` starts empty. `ui_state` leaves `notices` empty. `get_state` and `dispatch` then assign `install::notices`.

```text
pub fn reduce_dto(session: &mut app::Session, action: ActionDto, ctx: &Ctx<'_>) -> Result<UiState, String>
pub fn ui_state(session: &app::Session) -> UiState
```

`ui_state` lives in `dto.rs`. `UiState` derives `Serialize` there only. IPC tests call `reduce_dto` and serialize that value. They do not boot Tauri. They build the session with `Session::from_puzzle` and do not send `newPuzzle`.

### 4.3 Wire

`ActionDto` is `#[serde(tag = "type", rename_all = "camelCase")]`. The `type` strings are `newPuzzle`, `navigate`, `nextEntry`, `prevEntry`, `toggleDirection`, `setCursor`, `typeLetter`, `backspace`, `delete`, `checkLetter`, `checkWord`, `checkPuzzle`, `revealLetter`, `revealWord`, `revealPuzzle`, `thesaurusOpen`, `thesaurusClose`, `thesaurusQuery`, `thesaurusPick`, `thesaurusSetFilter`.

`navigate.dir` is `left`, `right`, `up`, or `down`. `typeLetter.letter` is one ASCII letter and is stored uppercase. Anything else is `DtoError::InvalidLetter`. `newPuzzle.seed` is an optional `u64`. Omitted means scan (D-3, D-15).

`UiState` fields: `phase` (`playing` or `solved`), `seed`, `puzzleId`, `rows`, `cols`, `cursor` (`row`, `col`), `direction` (`across` or `down`), `helped`, `autoAdvance`, `cells`, `clues`, `thesaurus`, `notices`. Each cell has `letter` (string or `null`), `mark` (`none`, `wrong`, `correct`, `revealed`), `number` (number or `null`), and `block`. Each clue has `direction`, `number`, and `text`. `thesaurus` has `open`, `query`, `status`, and `results`. A result candidate has `word`, `senseLabel`, and `source` (`synonym` or `gloss`). `truncated` and `totalBeforeLimit` sit on `results`, not on each candidate. `notices` is `{ name, text }[]`. There is no `solution`, `answer`, or puzzle-level `word` field. A candidate `word` is present only while the panel is open (SPEC.md §7.4). Check does not add the expected letter.

`ui-web/src/main.ts` calls `mountRender`, `mountThesaurus`, and `mountAbout`. Those functions live in `render/index.ts`, `thesaurus/index.ts`, and `about.ts`. WP-0 ships no-op bodies. Later packages replace the bodies and do not edit `main.ts`.

### 4.4 Lexicon directory

`<app_data_dir>/lexicon/` holds `xwordlist.dict`, `dictionary.jsonl.gz`, `LICENSE-DATA.md`, the Nexus `LICENSE`, `fill-cache.txt`, and `thesaurus.json` once D-9 is unblocked.

Hashes from SPEC.md §8.7:

- `xwordlist.dict`: `a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4`
- `dictionary.jsonl.gz`: `688939ede847d453bdfa3579f77f359923723b6b76f18af4bb6ddafbe7759554`

Download these §8.7 rows: `xwordlist.dict`, `dictionary.jsonl.gz`, `LICENSE-DATA.md`, and the Nexus `LICENSE`. Skip the WordNet row (D-9). Do not add a source.

### 4.5 Frontend mount

`ui-web/src/types.ts` holds the `ActionDto` union and `UiState`. Only WP-0 writes it. Other UI packages import it. A missing tag is `BLOCKED`, not a local edit.

---

## 5. Waves

```mermaid
flowchart LR
  W0[Wave 0: WP-0] --> W1
  subgraph W1[Wave 1]
    WP1[WP-1 puzzle model]
    WP2[WP-2 lexicon parse]
    WP3[WP-3 thesaurus]
    WP4[WP-4 10x10 floor]
    WP5[WP-5 progress files]
  end
  W1 --> W2
  subgraph W2[Wave 2]
    WP6[WP-6 reducer]
    WP7[WP-7 wire DTO]
    WP8[WP-8 keymap]
  end
  W2 --> W3
  subgraph W3[Wave 3]
    WP9[WP-9 session]
    WP10[WP-10 render and a11y]
    WP11[WP-11 thesaurus panel]
  end
  W3 --> W4
  subgraph W4[Wave 4]
    WP12[WP-12 IPC leak tests]
    WP13[WP-13 installer and About]
  end
  W4 --> W5[Wave 5: WP-14 gate]
```

| Wave | Packages | Base | Gate |
|------|----------|------|------|
| 0 | WP-0 | `poc` at `dc7825d` | G0 |
| 1 | WP-1, WP-2, WP-3, WP-4, WP-5 | Wave 0 merge | G1 |
| 2 | WP-6, WP-7, WP-8 | Wave 1 merge | G2 |
| 3 | WP-9, WP-10, WP-11 | Wave 2 merge | G3 |
| 4 | WP-12, WP-13 | Wave 3 merge | G4 |
| 5 | WP-14, orchestrator | Wave 4 merge | G5 |

Inside a wave the Owned sets do not overlap, so the packages run at the same time. Your pre-merge `cargo test` uses the stub bodies from the wave base. The wave gate is the first test run that links the packages together.

---

## 6. Work packages

### WP-0 — Compiling shells

**Owned for this wave:** `.gitignore`, `Makefile`, `Cargo.toml`, `Cargo.lock`, `core/Cargo.toml`, `core/src/lib.rs`, and every stub listed in the next paragraph. `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/src/main.rs`, `src-tauri/tauri.conf.json`, `src-tauri/build.rs`, `src-tauri/capabilities/default.json`. `ui-web/package.json`, `ui-web/package-lock.json`, `ui-web/tsconfig.json`, `ui-web/vite.config.ts`, `ui-web/vitest.config.ts`, `ui-web/index.html`, `ui-web/src/main.ts`, `ui-web/src/types.ts`, `ui-web/src/ipc.ts`.

**Stubs you write now.** After wave 0, only the later package may edit a stub. `core/src/grid.rs`, `puzzle.rs`, `puzzle_file.rs`, `play.rs`, `app.rs`, `thesaurus.rs`, `persist.rs`, `lexicon.rs`. `src-tauri/src/dto.rs`, `session.rs`, `install.rs`. `ui-web/src/render/index.ts`, `ui-web/src/a11y.ts`, `ui-web/src/styles.css`, `ui-web/src/thesaurus/index.ts`, `ui-web/src/about.ts`, `ui-web/src/input/keymap.ts`.

**Do:**

- `.gitignore`: `target/`, `ui-web/node_modules/`, `ui-web/dist/`, `src-tauri/gen/`.
- Workspace `members`: `core` and `src-tauri`.
- Keep the existing `pub use` lines in `core/src/lib.rs`. Add `pub mod` for every new core stub. Core dependencies, all building on Rust 1.75: `serde` 1 with `derive`, `serde_json` 1, `sha2` 0.10, `rand` 0.8 with `std_rng`, `flate2` 1 with `default-features = false` and `rust_backend`. No `anyhow`. The lockfile is updated in this package. Later commands use `--locked`.
- Desktop crate layout from §4.2, with a path dependency on `xword-core`. Versions from SPEC.md §7.1: `tauri` 2.12.7, `tauri-build` 2.7.6, `tauri-plugin-dialog` 2.8.4, `rust-version = "1.90"`. Also add `reqwest` 0.12 with `default-features = false` and feature `rustls-tls`, so WP-13 can download without editing `Cargo.toml`.
- `tauri.conf.json`: identifier `dev.crossword.desktop`, product name and window title `Crossword`. CSP matches anagram: `default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:`. `capabilities/default.json` is `core:default` only. The dialog plugin is for the fatal startup dialog. Do not add a puzzle menu.
- `src-tauri/src/lib.rs` is `pub mod dto; pub mod session; pub mod install;` and `pub use session::reduce_dto;`. The session stub defines `reduce_dto`, `dispatch`, `get_state`, and `production` with the §4.2 signatures. `main.rs` calls `session::production`. `dto.rs` stubs `ui_state` and `Notice`. `install.rs` stubs `lexicon_ready` and `notices`. The bin sets `test = false`.
- Stubs define §4 types. Bodies that no test calls may be empty or return a default. No `unimplemented!()` on a path G0 executes. Stub modules contain no tests.
- `main.ts` calls the three mount functions. Their stubs do nothing.
- `types.ts` and `keymap.ts` compile. The keymap stub may return `null` for every event. WP-8 replaces it.
- Frontend versions from SPEC.md §7.1, plus dev dependencies `vitest` ^5.1.1 and `happy-dom`. Scripts: `typecheck` is `tsc --noEmit`, `test` is `vitest run --passWithNoTests`. Vitest `environment` is `happy-dom`, in `ui-web/vite.config.ts` or `ui-web/vitest.config.ts` (that file is owned here). `index.html` has an element with `id="app"`. `ipc.ts` is a FIFO queue around `invoke("get_state")` and `invoke("dispatch")`. `npm ci` must succeed. Port 1420, `strictPort`.
- Makefile `test` runs `cargo test --workspace --locked`. `validate-puzzles` runs `cargo test -p xword-core --locked --test puzzle --test grid` when those files exist, and exits 0 with a one-line skip when they do not. `data-thesaurus` runs `python3 scripts/build_thesaurus.py --wn-dir "$(WN_DIR)" --out "$(LEXICON_DIR)/thesaurus.json"` when `WN_DIR` and `LEXICON_DIR` are set and the script exists, and exits 0 with a one-line skip otherwise. Makefile `fill-check` runs the command below when `LEXICON_DIR` is set, and exits 0 with a one-line skip when it is not:

```text
cargo run -p xword-core --locked --bin fill_poc -- --generate 10x10 --words "$LEXICON_DIR/fill-cache.txt" --seed 1 --time 5 --node-budget 20000
```

**Done when:** `cargo test -p xword-core --locked` still passes the 30 tests from `dc7825d`. `cargo check -p xword-desktop --locked` succeeds. `npm --prefix ui-web run typecheck` succeeds.

### WP-1 — Puzzle model

**Owned:** `core/src/grid.rs`, `core/src/puzzle.rs`, `core/src/puzzle_file.rs`, `core/tests/grid.rs`, `core/tests/puzzle.rs`, `data/fixtures/puzzles/**`, `data/fixtures/invalid/**`.

**Do:** Numbering (SPEC.md §4.2) and V1–V8 (D-13) on the §4.1 `Puzzle` fields. One invalid fixture per rule. Golden numbering for the 3×3 in §4.4, plus a 5×5, a 7×7, and one 15×15 pattern from `generate_template` with a fixed seed. Commit that pattern as text. Do not draw a grid by hand and do not copy a third-party grid. Implement `to_file` and `canonical_bytes`. Do not edit `data/fixtures/fill_poc/`.

**Done when:** `cargo test -p xword-core --locked` passes. The V8 fixture is a warning. The V1–V7 fixtures are errors.

### WP-2 — Lexicon parse

**Owned:** `core/src/lexicon.rs`, `core/tests/lexicon.rs`.

**Do:** Implement §4.1 `production_pins`, `check_hashes`, and `load` using D-1, D-10, and D-17. Normalization is uppercase, then delete every character that is not `A`–`Z`. A headword clue is the first `oewn` definition, otherwise the first remaining definition. A plural with no row of its own uses the stem clue prefixed with `Plural. `. Keep Webster rows. Gunzip on load with the `flate2` dependency from WP-0. Keep `Lexicon::empty()`. Tests pass bytes or tiny gzip files in the test module. They do not download and they do not read a machine-wide copy of the real dictionary.

**Done when:** A fixture with one `oewn` row and one `webster1913`-only row keeps both. A word with both sources uses the `oewn` clue. A noun plural whose stem has an `oewn` noun tag gets the `Plural. ` prefix. `production_pins()` against the wrong bytes fails. The same bytes pass when the test supplies their own digests. `cargo test -p xword-core --locked` passes.

### WP-3 — Thesaurus index

**Owned:** `core/src/thesaurus.rs`, `core/tests/thesaurus.rs`, `scripts/build_thesaurus.py`, `data/fixtures/thesaurus_mini.json`.

**Do:** `from_path`, `from_json_str`, `empty`, pattern, length, exclude, limit 50, and ranking (SPEC.md §6, D-18). The mini fixture has about 30 headwords, including more than one `happy` sense. Gloss matches default off. The script accepts `--wn-dir` and `--out`, prints usage for `--help`, and does not download (D-9). If a WordNet `index.*` file is already on the machine, check the hex word-count field against a few lines. If it is not, report `BLOCKED` for that check only and do not fetch WordNet.

**Done when:** Ranking and pattern tests pass on the mini fixture. `python3 scripts/build_thesaurus.py --help` exits 0. No WordNet tarball is committed.

### WP-4 — 10×10 black-square floor

**Owned:** `core/src/template_gen.rs`, `core/tests/template_gen.rs`.

**Do:** D-4 only. Add a `(10, 10)` arm ahead of the generic arm. Update the `for_size` comment so 10×10 is not described as the generic 8% window. Add a test that seeds 1..=5 of `generate_template` at 10×10 have exactly 20 black squares. Do not change `fill.rs` or the other `for_size` arms. Do not delete tests already in `template_gen.rs`.

**Done when:** The new test passes and the existing template tests still pass.

### WP-5 — Progress files

**Owned:** `core/src/persist.rs`, `core/tests/persist.rs`.

**Do:** Implement `load`, `store`, `load_current`, and `store_current` from §4.1. Compare the caller's expected digest. Do not open the puzzle file and do not call `canonical_bytes`. Tests use a temporary directory. A failed write leaves no temp file. No network.

**Done when:** Round trip, `current.json`, `NotFound`, `HashMismatch`, and failed-write tests pass.

### WP-6 — Reducer

**Owned:** `core/src/play.rs`, `core/src/app.rs`, `core/tests/play.rs`, `core/tests/app.rs`.

**Do:** Navigation, typing, auto-advance, check, reveal, completion, and thesaurus open/close/query/pick/filter against `ThesaurusIndex::from_path` on the mini fixture. D-3, D-6, D-7, D-8, D-14, D-15. Play tests use `Session::from_puzzle` and the puzzle fixtures. `NewPuzzle { seed: Some }` goes through `PuzzleSource`. Test `assemble` on `data/fixtures/fill_poc/t5.txt` and `words_small.csv` with a tiny lexicon, and assert a solved puzzle whose clues came from that lexicon. Do not require a generated 10×10 to solve. Do not use the 201,520-word cache. Keep `RejectingSource` and the name `SeedSource`. Resume calls `persist::load` with `canonical_bytes`'s digest and applies the file only on `Ok`. Do not reimplement the temp-file write. Debounce stays in WP-9.

**Done when:** Tests cover every `Action` arm and the navigation edges in SPEC.md §9. `cargo test -p xword-core --locked` passes.

### WP-7 — Wire DTO

**Owned:** `src-tauri/src/dto.rs`.

**Do:** Map §4.3 one-to-one onto `Action`. Reject a non-letter and an unknown filter name. Implement `ui_state`. Tests live in `dto.rs` under `#[cfg(test)]`. Do not add a second test file. Do not edit `ui-web/src/types.ts`. If a tag or a `UiState` field differs from that file, stop and report `BLOCKED`.

**Done when:** A serde test round-trips every tag. JSON for a playing state does not contain the hidden solution string.

### WP-8 — Keymap

**Owned:** `ui-web/src/input/keymap.ts`, `ui-web/src/input/keymap.test.ts`.

**Do:** SPEC.md §9.2, D-8, and D-16. `keyToAction` is pure. Cover Esc, Enter in the grid and in the list, Tab wrap, arrows, Space, letters, Backspace, and Delete. Also Meta+L, Meta+Shift+L, Meta+Alt+L, Meta+E, Meta+Shift+E, and Meta+N, using `metaKey`. Do not bind Meta+Q or reveal-puzzle.

**Done when:** `npm --prefix ui-web run test` and `npm --prefix ui-web run typecheck` pass.

### WP-9 — Session

**Owned:** `src-tauri/src/session.rs`.

**Do:** §4.2 and D-14. One mutex inside `AppState`. `dispatch` and `reduce_dto` call `reduce` and return `dto::ui_state`. `production` sets `Some(production_pins())`. Tests build `AppState` with `pins: None` and pass a `PuzzleSource` that returns a fixture for seed 1. Startup reads `load_current` and dispatches `NewPuzzle { seed: Some(saved_or_1) }`. `get_state` and `dispatch` assign `install::notices` onto the `ui_state` value. Flush `store` and `store_current` on a 500 ms debounce and on shutdown. Tests call the flush directly. No second copy of the puzzle. Tests live in `session.rs`. They do not download and they do not call the real generator.

**Done when:** `cargo test -p xword-desktop --locked` passes. A rejected dispatch leaves state unchanged.

### WP-10 — Render and accessibility

**Owned:** `ui-web/src/render/**`, `ui-web/src/a11y.ts`, `ui-web/src/a11y.test.ts`, `ui-web/src/styles.css`.

**Do:** Replace the render stub. Render `UiState` only. Grid `role="grid"`, clue lists as buttons, marks not by color alone, focus trap on dialogs. No answer checking in TypeScript. Layout follows SPEC.md §9.1. An unfinished puzzle (any `cells[].letter` set) asks before `newPuzzle` is dispatched (D-16). You may read `docs/wireframe.html`. Do not edit or stage it.

**Done when:** `npm --prefix ui-web run test` and `npm --prefix ui-web run typecheck` pass.

### WP-11 — Thesaurus panel

**Owned:** `ui-web/src/thesaurus/**`.

**Do:** Replace the thesaurus stub. The panel dispatches `thesaurusQuery`, `thesaurusPick`, and `thesaurusSetFilter` for the four names in §4.1. It does not filter by pattern and it does not write cells. Debounce about 80 ms lives here. Tests sit inside this directory.

**Done when:** The panel tests pass without a Rust process. Typecheck passes.

### WP-12 — IPC leak tests

**Owned:** `src-tauri/tests/ipc_leak.rs`.

**Do:** Build the session with `xword_core::app::Session::from_puzzle` and a fixture puzzle. Seeded random actions through `xword_desktop::reduce_dto` with `Lexicon::empty()`, `ThesaurusIndex::empty()`, and `RejectingSource`. Serialize the returned `UiState`. Assert the JSON has no `solution` or `answer` key. A `word` key is allowed only under `thesaurus.results`. An unrevealed letter the user did not type or pick is absent. Check does not send the expected letter. A clue that contains its answer is a finding, not a failure (V8). Do not send `newPuzzle`. Do not read the lexicon directory and do not open a socket.

**Done when:** `cargo test -p xword-desktop --locked --test ipc_leak` passes.

### WP-13 — Installer and About

**Owned:** `src-tauri/src/install.rs`, `ui-web/src/about.ts`.

**Do:** Replace `lexicon_ready` and `notices` without changing the `pins == None` rule in §4.2. Download the §8.7 files named in §4.4 into the lexicon directory, then call `lexicon::check_hashes(dir, &production_pins())` and `lexicon::load`. With `Some(production_pins())`, `lexicon_ready` is false until those two digests match. `notices` returns one `dto::Notice` for the Nexus `LICENSE` and one for `LICENSE-DATA.md`. `about.ts` renders `UiState.notices`. The Project Gutenberg credit is a link, and the product name stays `Crossword`. Leave `dictionary.jsonl.gz` as that gzip file on disk. Do not contact Project Gutenberg. Do not fetch WordNet (D-9). Do not run `cargo tauri build` or `cargo tauri dev`. Do not edit `Cargo.toml`, `session.rs`, or `dto.rs`. Do not print a public URL. Tests live in `install.rs` under `#[cfg(test)]`. Do not add a file under `src-tauri/tests/`.

**Done when:** A unit test feeds `install` a directory and a fake fetcher. `production_pins()` rejects the fixture bytes. `check_hashes` with the fixture's own digests accepts that directory. The test log shows no public URL.

### WP-14 — Integration gate

**Owner:** orchestrator. No feature edits.

**Do:** Run G5. If `lib.rs` gained a duplicate `pub mod`, keep one of each. Do not commit a lexicon file. Leave `docs/fill-search-speed.md` and `docs/wireframe.html` untracked. Run `make fill-check` only when `LEXICON_DIR` already points at a directory whose two pinned hashes match. `fill_poc` does not prove clues; the lexicon tests do.

---

## 7. Merge

1. Merge a wave only after every package in it has met Done when.
2. Merge order inside a wave is WP number ascending. The Owned sets do not overlap. The order is a tie-break, not a reason to share files.
3. A conflict in `core/src/lib.rs`, any `Cargo.toml`, `Cargo.lock`, `ui-web/package.json`, `ui-web/package-lock.json`, `ui-web/src/types.ts`, or `ui-web/src/main.ts` means someone edited outside Owned. Restore the earlier owner's text. Do not blend in the stray edit.
4. The integration branch is `impl`. This runbook does not merge `impl` to `poc` or `main`.

---

## 8. Gates

| Gate | Command | Pass |
|------|---------|------|
| G0 | `cargo test -p xword-core --locked`; `cargo check -p xword-desktop --locked`; `npm --prefix ui-web run typecheck` | The 30 baseline tests still pass. Both later commands exit 0 |
| G1 | `cargo test -p xword-core --locked` | Passes. Count is at least 30. Puzzle, lexicon, thesaurus, 10×10-floor, and progress tests ran |
| G2 | G1, plus `cargo test -p xword-desktop --locked`, plus `npm --prefix ui-web run test` | Passes |
| G3 | G2, plus `npm --prefix ui-web run typecheck` | Passes |
| G4 | G3, plus `cargo test -p xword-desktop --locked --test ipc_leak` | Passes. The test log has no `raw.githubusercontent.com` request |
| G5 | `cargo test --workspace --locked`; `npm --prefix ui-web run test`; `npm --prefix ui-web run build` | Passes. `git status --short` lists no lexicon file |

`make fill-check` is not part of G0–G4. An absent `LEXICON_DIR` is a skip, not a failed gate.

---

## 9. Subagent prompt

Copy this and fill `N` and the base commit.

```
You are WP-N for /Users/vijay/git/personal/crossword.
Worktree: /Users/vijay/git/personal/crossword-wt/wp-N
Branch: impl/wp-N
Base: <wave base sha>

Read docs/RUNBOOK.md sections 2, 3, 4, and the WP-N heading. Do not edit docs/.
Edit only the Owned paths. Commit them on impl/wp-N. Do not push.
Run the Done when check. Report branch, tests, and any BLOCKED line.
```

---

## 10. Orchestrator checklist

- [ ] `git -C /Users/vijay/git/personal/crossword rev-parse --show-toplevel` prints that path, not `/Users/vijay/git/personal`.
- [ ] Each worktree's `git status --short` contains only that package's Owned paths.
- [ ] No commit adds `xwordlist.dict`, `dictionary.jsonl`, `dictionary.jsonl.gz`, `fill-cache.txt`, `thesaurus.json`, or a `wn3` archive.
- [ ] `PlayState.direction` is `template::Dir`. Desktop has no second `Session` struct.
- [ ] `production_pins()` still returns the two §8.7 digests.
- [ ] `core` `rust-version` is still `1.75`.
- [ ] `Serialize` or `Deserialize` under `core/src` appears only in `puzzle_file.rs` and `persist.rs`.
- [ ] `for_size` still maps `(15, 15)` to `36, 40`.
- [ ] `docs/fill-search-speed.md` and `docs/wireframe.html` are still untracked.
- [ ] `ui-web/src/main.ts` and `ui-web/src/types.ts` match the WP-0 text.
