# Crossword Desktop — Implementation Runbook

**Spec:** [SPEC.md](SPEC.md) Draft v0.12 (source of truth)  
**Base:** branch `poc` at the commit that contains this file (D-26). Code snapshot for §1: `dc7825d`.  
**Repo:** `/Users/vijay/git/personal/crossword`  
**Goal:** Implement the spec in parallel work packages, then produce a macOS `.app` that downloads the lexicon on first launch and opens a puzzle (D-23, D-25). Each package owns a disjoint set of files for its wave.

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

Worktrees are cut from the `poc` commit that contains this file (D-26). `dc7825d` has no `docs/RUNBOOK.md`.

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
10. **No network in tests.** Default `cargo test` and `npm test` must pass with the network off. Nobody but the orchestrator runs `make fill-check`. Nobody but WP-15 runs `cargo tauri build` or `cargo tauri dev`.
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
| D-19 | The OS window in `tauri.conf.json` is label `main`, title `Crossword`, width 1240, height 720, resizable. WP-0 writes it. No later package edits that file. The page does not set the OS window size. |
| D-20 | `reduce` does not read a clock. `PlayState.elapsed_ms` is 0 after `NewPuzzle` and the file value after resume. `AppState` holds `started_ms: Option<u64>` and `now_ms: Box<dyn Fn() -> u64 + Send + Sync>`. Production `now_ms` is monotonic milliseconds. Tests pass their own function and do not sleep. While `started_ms` is `Some` and the phase is `Playing`, the live value is `elapsed_ms.saturating_add(now.saturating_sub(started))`. `get_state` and `dispatch` put that value in the returned `elapsedMs` and do not write it back. A successful `NewPuzzle` sets `started_ms` to `Some(now_ms())`. On `Solved`, write the live value into `elapsed_ms` once and set `started_ms` to `None`. `None` means the returned field is the stored value. `store` writes the live value and does not change either field. `reduce_dto` does not apply the clock. The page shows `m:ss` (724000 ms is `12:04`) and, while `playing`, adds the time since that payload. A new payload replaces the base. It does not call `get_state` on a timer. |
| D-21 | The native menu is Reveal Puzzle, About, Quit, in that order. It has no Check, Reveal letter, Reveal word, or New puzzle item. Quit is ⌘Q and exits. The other two have no shortcut. Reveal Puzzle emits `menu-reveal-puzzle`. About emits `menu-about`. No new capability. `item_labels()` returns those three strings. `attach` is `fn attach<R: tauri::Runtime>(app: &tauri::AppHandle<R>)`. `main.rs` calls it from `setup` as `menu::attach(app.handle())`. Tests do not call `attach`. |
| D-22 | v1 does not wait on WordNet (D-9). `lexicon::load` writes `thesaurus.json` from `dictionary.jsonl.gz`. A row is one JSON object with `word`, `pos`, `definition`, `source` (`oewn` or `webster1913`), and `synset_id` (README schema, fetched 2026-11-30). Ignore `id`, `wordtype`, `examples`, and `base_word`. `oewn` rows that share a non-null `synset_id` are one sense: `lemmas` are those `word` values that contain neither a space nor a hyphen, normalized to lowercase `a`–`z`, sorted alphabetically, dropping a lemma that is empty; `label` is the `pos` of the first row of that synset, or `""`; `gloss` is that row's `definition`; `rank` in the file is the 1-based order of that synset's first row in the dictionary. `from_json_str`, for each headword, sorts that headword's senses by this number and renumbers them from 1. A row with null `synset_id` is its own sense and its only lemma is its headword. The file is `{"senses":[{"rank":1,"label":"adjective","lemmas":["glad","happy"],"gloss":"enjoying pleasure"}]}`. `from_json_str` indexes every lemma. A synonym candidate is another lemma of a sense whose lemmas contain the query. The query word itself is not a synonym candidate. Gloss tokens are lowercase `[a-z]` runs of length at least 2. A gloss hit requires every such token of the query. `include_gloss` defaults true. The chip stays hidden. A fill-list noun plural with no dictionary row is inserted into every sense whose gloss equals the stem clue and whose lemmas contain the stem. If none do, `load` appends one noun sense with that gloss and both lemmas, after the dictionary senses, ordered by stem then gloss. A query whose trimmed text begins with `Plural.` (any case) ignores that prefix when taking gloss tokens. `build_thesaurus.py` is not called at install. |
| D-23 | First launch downloads, then generates. The `.app` contains no lexicon file. `main.rs` setup stores `session::production(app_data_dir)`, calls `menu::attach`, returns, and inside one `spawn_blocking` runs `ensure_production` then `startup`. `dispatch` and `get_state` do not open sockets (D-2). While `ready` is false, both return phase `installing`, `cells` `[]`, `clues` `[]`, and one notice `{name:"install", text}` from `status`. They do not lock `session` and do not call `reduce`. `ipc.ts` polls `get_state` every 500 ms only while the latest phase is `installing`. `ensure_production` sets status to `Downloading word list…`, then `Checking files…`. `startup` on `Ok` stores the lexicon and thesaurus, sets status to `Building the puzzle…`, calls `reduce` for `NewPuzzle { seed: Some(saved or 1) }` (not `dispatch`), then sets `ready`. License notices then replace the status notice. On `Err`, `ready` stays false and the notice text contains no URL. Relaunch tries the download again. |
| D-24 | `AppState` adds `lexicon`, `thesaurus`, `ready`, `status`, and `fixture_source` (§4.2). `production` stores `Session::installing()`, `Lexicon::empty()`, `ThesaurusIndex::empty()`, `ready` false, status `Downloading word list…`, `pins: Some(production_pins())`, and `fixture_source: None`. It does not dispatch. Tests set `ready: true`, `pins: None`, and `fixture_source` to a `PuzzleSource + Send` that returns a fixture for seed 1. When `pins` is `None`, `dispatch` and `startup` use `fixture_source`. When `pins` is `Some` and `ready`, `dispatch` builds `SeedSource` from `lexicon.word_list()` for that call. Lock `lexicon` and `thesaurus` before `session`. `started_ms` is read or written only while `session` is locked. The installing view returns `elapsedMs` 0 and does not read `started_ms`. |
| D-25 | After G5, WP-15 runs `cargo tauri build --bundles app`. The macOS `.app` under `src-tauri/target/release/bundle/` is the installable package. It contains none of the §4.4 lexicon filenames. Do not commit the bundle, `target/`, or `src-tauri/gen/`. Revert a Tauri CLI rewrite of `src-tauri/Cargo.toml` that the build does not need. |
| D-26 | Wave 0 base is the `poc` commit that contains this file. `dc7825d` is only the §1 code snapshot. Do not cut a worktree from `dc7825d` or from a dirty tree. The orchestrator commits `docs/RUNBOOK.md` and `docs/SPEC.md` on `poc` before wave 0. Package branches still do not commit to `poc` or `main`. |

---

## 4. Frozen contracts

WP-0 puts these names in the tree as real definitions. Later packages fill function bodies. They do not rename types, fields, or serde tags.

### 4.1 Core

`Puzzle` fields, and no others: `id: String`, `title: String`, `author: String`, `rows: usize`, `cols: usize`, `solution: Vec<Option<char>>` (`None` is a block), `clues_across: Vec<Clue>`, `clues_down: Vec<Clue>`. `Clue` is `number: u16`, `text: String`. `grid.rs` is numbering helpers over that mask. It is not a second puzzle store.

`PlayState` fields: `puzzle_id: String`, `seed: u64`, `letters: Vec<Option<char>>`, `marks: Vec<Mark>`, `cursor: (usize, usize)`, `direction: template::Dir`, `phase` (`Playing` or `Solved`), `helped: bool`, `elapsed_ms: u64`. `letters` is row-major and the same length as `solution`.

`Mark`: `None`, `Wrong`, `Correct`, `Revealed`.

`app::Session` fields: `puzzle: Puzzle`, `state: PlayState`, `rng: rand::rngs::StdRng`, `panel: ThesaurusPanel`. Generation uses the `u64` seed. `Session::from_puzzle(puzzle, seed)` builds this without calling the solver. `helped` starts false. `Session::installing()` is a 10×10 of blocks, empty clues, seed 0. `production` stores that session (D-24).

`ThesaurusPanel`: `open: bool`, `query: String`, `results: Option<SearchResult>`, `status: Option<String>`, `match_length: bool`, `match_pattern: bool`, `exclude_filled: bool`, `include_gloss: bool`. The first three default true. `include_gloss` defaults true (D-22).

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
reduce(session: &mut app::Session, action: Action, ctx: &Ctx<'_>) -> Result<(), GenStop>
```

Only `NewPuzzle` can return `Err`. Any other arm returns `Ok(())`. On `Err` the session is unchanged. `startup` then leaves `ready` false and sets status to `No puzzle. Relaunch to try again.` `dispatch`, when `ready` is already true, returns `Ok` and sets notice `{name:"generate", text:"No puzzle for the next seed."}`. Neither string contains a `GenStop` name or a URL.

`Ctx<'a>` holds `lexicon: &'a Lexicon`, `thesaurus: &'a ThesaurusIndex`, `source: &'a dyn PuzzleSource`, `auto_advance: bool`, `scan_attempts: u32`. `PuzzleSource::puzzle_for_seed(&self, seed: u64) -> Result<Puzzle, GenStop>` is the only generation entry. The production type is `app::SeedSource`. `app::assemble(template, words, lexicon, seed)` is what `SeedSource` calls after `generate_template`. `GenStop` is `Timeout`, `Exhausted`, `NoTemplate`, `Unclued`, `NoLexicon`. `app::RejectingSource` returns `NoLexicon`. `Lexicon::empty()` and `ThesaurusIndex::empty()` build values with no entries. A phase that does not list the action is a no-op. Completion runs after a letter write, a reveal, and a thesaurus pick.

`ValidateOutcome { errors: Vec<String>, warnings: Vec<String> }`.

`puzzle_file::to_file(&Puzzle) -> PuzzleFile` and `puzzle_file::canonical_bytes(&PuzzleFile) -> Vec<u8>`. The digest of those bytes is `puzzleSha256`, lowercase hex. `PuzzleFile` field order is the SPEC.md §4.4 example: `schemaVersion`, `id`, `title`, `author`, `rows`, `cols`, `grid`, `rebus`, `clues`. `clues` is `{"across":[...],"down":[...]}`. `grid` uses `#` and uppercase letters. `rebus` is `{}`. `canonical_bytes` is compact JSON. `Puzzle` itself has no serde derive.

`ThesaurusIndex::from_path` and `from_json_str` return `Result<Self, ThesaurusError>` (D-18). No `from_embedded`. `search` limit is 50. The install file (D-22) is `{"senses":[{"rank":1,"label":"adjective","lemmas":["glad","happy"],"gloss":"enjoying pleasure"}]}`. `from_json_str` accepts that shape and indexes both lemmas. A query `happy` with gloss matching off returns `glad` and not `happy`. A gloss query hits only when `include_gloss_matches` is true.

`ProgressFile` JSON names: `schemaVersion`, `puzzleId`, `puzzleSha256`, `seed`, `letters`, `marks`, `cursor`, `direction`, `helped`, `elapsedMs`, `completedAt`. `letters` are JSON `null` or a one-character string. `marks` are `none`, `wrong`, `correct`, `revealed`. `cursor` is `{"row":0,"col":0}`. `direction` is `across` or `down`. `completedAt` is an RFC3339 string or `null`. The clock is `session.rs` (D-20). `persist` stores the `elapsedMs` it is given and does not read a clock. Letters in the file are user or revealed letters only.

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

`load` gunzips `dictionary.jsonl.gz`, builds the clue cache, writes `dir/fill-cache.txt` as `WORD;score` lines that `WordList::parse` and `fill_poc --words` can read, and writes `dir/thesaurus.json` in the D-22 shape. `Lexicon::clue(&self, word: &str) -> Option<&str>` and `Lexicon::word_list(&self) -> &WordList` are the reducer-facing API. `Pinned` is `xwordlist_sha256: String` and `dictionary_sha256: String`.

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

`lib.rs` is `pub mod dto; pub mod session; pub mod install; pub mod menu;` and `pub use session::reduce_dto;`. `main.rs` builds the Tauri app and calls those modules. Integration tests use `xword_desktop`, not a running process.

`get_state` and `dispatch` are the only play commands. `dispatch` returns `Result<UiState, String>` and does not download. A poisoned lock returns `"internal error"`.

```text
AppState { session: Mutex<app::Session>, lexicon: Mutex<Lexicon>, thesaurus: Mutex<ThesaurusIndex>, ready: Mutex<bool>, status: Mutex<String>, fixture_source: Option<Box<dyn PuzzleSource + Send>>, lexicon_dir: PathBuf, pins: Option<Pinned>, started_ms: Option<u64>, now_ms: Box<dyn Fn() -> u64 + Send + Sync> }
```

`Prepared` is `{ lexicon: Lexicon, thesaurus: ThesaurusIndex }`. `install::ensure_with(dir, pins, fetch, status)` downloads nothing itself: `fetch` returns bytes for a URL, `status` receives `Downloading word list…` then `Checking files…`. `install::ensure_production(dir, status)` calls `ensure_with` with the §8.7 URLs and a reqwest fetcher. `session::startup(state, prepared)` is D-23. `install::lexicon_ready(dir, pins)` is true when `pins` is `None`, and otherwise when `check_hashes` succeeds. While `ready` is false, `get_state` and `dispatch` return the installing view and do not lock `session` (D-23). When `ready` is true, `dispatch` refuses `newPuzzle` while `lexicon_ready` is false, then calls `reduce`. The scan stays inside `reduce` (D-15). `session::production(dir)` follows D-24. `main.rs` setup manages that state, calls `menu::attach(app.handle())`, and inside one `spawn_blocking` closure runs `ensure_production` then `startup`. The status callback writes `AppState.status`. The app-data directory comes from Tauri `path().app_data_dir()`. The WP-0 stub sets `started_ms` to `None`, `now_ms` to a function that returns 0, and `ensure_production` to `Err` with text that has no URL. Tests build `AppState` with `pins: None` and `ready: true`. They do not call `ensure_production`. `Notice { name, text }` is defined in `dto.rs`. `install::notices(dir) -> Vec<dto::Notice>` starts empty. `ui_state` copies `PlayState.elapsed_ms` and leaves `notices` empty. When `ready` is true, `get_state` and `dispatch` assign `install::notices` and the live `elapsedMs` (D-20). `reduce_dto` does not apply the clock.

```text
pub fn reduce_dto(session: &mut app::Session, action: ActionDto, ctx: &Ctx<'_>) -> Result<UiState, String>
pub fn ui_state(session: &app::Session) -> UiState
```

`ui_state` lives in `dto.rs`. `UiState` derives `Serialize` there only. IPC tests call `reduce_dto` and serialize that value. They do not boot Tauri. They build the session with `Session::from_puzzle` and do not send `newPuzzle`.

### 4.3 Wire

`ActionDto` is `#[serde(tag = "type", rename_all = "camelCase")]`. The `type` strings are `newPuzzle`, `navigate`, `nextEntry`, `prevEntry`, `toggleDirection`, `setCursor`, `typeLetter`, `backspace`, `delete`, `checkLetter`, `checkWord`, `checkPuzzle`, `revealLetter`, `revealWord`, `revealPuzzle`, `thesaurusOpen`, `thesaurusClose`, `thesaurusQuery`, `thesaurusPick`, `thesaurusSetFilter`.

`navigate.dir` is `left`, `right`, `up`, or `down`. `typeLetter.letter` is one ASCII letter and is stored uppercase. Anything else is `DtoError::InvalidLetter`. `newPuzzle.seed` is an optional `u64`. Omitted means scan (D-3, D-15).

`UiState` fields: `phase` (`installing`, `playing`, or `solved`), `seed`, `puzzleId`, `rows`, `cols`, `cursor` (`row`, `col`), `direction` (`across` or `down`), `helped`, `autoAdvance`, `elapsedMs`, `cells`, `clues`, `thesaurus`, `notices`. `installing` is the first-launch view (D-23). `ui_state` does not set it. `get_state` does, while `ready` is false. Each cell has `letter` (string or `null`), `mark` (`none`, `wrong`, `correct`, `revealed`), `number` (number or `null`), and `block`. Each clue has `direction`, `number`, and `text`. `thesaurus` has `open`, `query`, `status`, `entryLabel`, `length`, `pattern`, and `results`. `elapsedMs` is the play clock. The toolbar reads `seed`, `rows`, `cols`, and `elapsedMs` (SPEC.md §9.1). A result candidate has `word`, `senseLabel`, and `source` (`synonym` or `gloss`). `truncated` and `totalBeforeLimit` sit on `results`, not on each candidate. `notices` is `{ name, text }[]`. There is no `solution`, `answer`, or puzzle-level `word` field. A candidate `word` is present only while the panel is open (SPEC.md §7.4). Check does not add the expected letter.

`ui-web/src/main.ts` calls `mountRender`, `mountThesaurus`, and `mountAbout`. Those functions live in `render/index.ts`, `thesaurus/index.ts`, and `about.ts`. WP-0 ships no-op bodies. Later packages replace the bodies and do not edit `main.ts`. `mountRender` owns `#app` and, once the phase is `playing` or `solved`, leaves an empty `#thesaurus-root` in the right column. While `installing`, it does not (D-23, §4.5). `mountThesaurus` fills `#thesaurus-root` only. `mountAbout` fills its own dialog root only. Neither replaces `#app`.

### 4.4 Lexicon directory

`<app_data_dir>/lexicon/` holds `xwordlist.dict`, `dictionary.jsonl.gz`, `LICENSE-DATA.md`, `LICENSE` (the Nexus MIT text), `fill-cache.txt`, and `thesaurus.json`. `lexicon::load` writes the last two (D-22). WordNet is not a file in this directory (D-9). If `path().app_data_dir()` fails, `main.rs` shows the fatal dialog with `Could not open the save folder.` and does not spawn the download.

Hashes from SPEC.md §8.7:

- `xwordlist.dict`: `a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4`
- `dictionary.jsonl.gz`: `688939ede847d453bdfa3579f77f359923723b6b76f18af4bb6ddafbe7759554`

Download these §8.7 rows: `xwordlist.dict`, `dictionary.jsonl.gz`, `LICENSE-DATA.md`, and the Nexus `LICENSE`. Skip the WordNet row (D-9). Do not add a source.

### 4.5 Frontend mount

`ui-web/src/types.ts` holds the `ActionDto` union and `UiState`. Only WP-0 writes it. Other UI packages import it. A missing tag is `BLOCKED`, not a local edit.

`ipc.ts` exports `subscribe(cb)` and `publish(state)`. `publish` delivers to subscribers and does not call `invoke`. `subscribe` calls `invoke` only when Tauri internals exist. There is one poll timer, not one per subscriber. The first successful subscribe fetches `get_state`. Every later `get_state` and `dispatch` result is delivered in subscription order. While the latest phase is `installing`, that timer fetches `get_state` again every 500 ms and stops once the phase is `playing` or `solved` (D-23). `mountRender` subscribes before `mountThesaurus`, because `main.ts` calls them in that order. On `installing`, render does not create `#thesaurus-root`. The thesaurus callback returns when that element is missing. On the next `playing` or `solved` delivery, render creates it and the thesaurus callback fills it. Render tests call `publish`.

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
  W5 --> W6[Wave 6: WP-15 app bundle]
```

| Wave | Packages | Base | Gate |
|------|----------|------|------|
| 0 | WP-0 | `poc` commit that contains this file (D-26) | G0 |
| 1 | WP-1, WP-2, WP-3, WP-4, WP-5 | Wave 0 merge | G1 |
| 2 | WP-6, WP-7, WP-8 | Wave 1 merge | G2 |
| 3 | WP-9, WP-10, WP-11 | Wave 2 merge | G3 |
| 4 | WP-12, WP-13 | Wave 3 merge | G4 |
| 5 | WP-14, orchestrator | Wave 4 merge | G5 |
| 6 | WP-15, orchestrator | Wave 5 merge | G6 |

Inside a wave the Owned sets do not overlap, so the packages run at the same time. Your pre-merge `cargo test` uses the stub bodies from the wave base. The wave gate is the first test run that links the packages together.

---

## 6. Work packages

### WP-0 — Compiling shells

**Owned for this wave:** `.gitignore`, `Makefile`, `Cargo.toml`, `Cargo.lock`, `core/Cargo.toml`, `core/src/lib.rs`, and every stub listed in the next paragraph. `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/src/main.rs`, `src-tauri/tauri.conf.json`, `src-tauri/build.rs`, `src-tauri/capabilities/default.json`, `src-tauri/icons/**`. `ui-web/package.json`, `ui-web/package-lock.json`, `ui-web/tsconfig.json`, `ui-web/vite.config.ts`, `ui-web/vitest.config.ts`, `ui-web/index.html`, `ui-web/src/main.ts`, `ui-web/src/types.ts`, `ui-web/src/ipc.ts`.

**Stubs you write now.** After wave 0, only the later package may edit a stub. `core/src/grid.rs`, `puzzle.rs`, `puzzle_file.rs`, `play.rs`, `app.rs`, `thesaurus.rs`, `persist.rs`, `lexicon.rs`. `src-tauri/src/dto.rs`, `session.rs`, `install.rs`, `menu.rs`. `ui-web/src/render/index.ts`, `ui-web/src/a11y.ts`, `ui-web/src/styles.css`, `ui-web/src/thesaurus/index.ts`, `ui-web/src/about.ts`, `ui-web/src/input/keymap.ts`.

**Do:**

- `.gitignore`: `target/`, `ui-web/node_modules/`, `ui-web/dist/`, `src-tauri/gen/`.
- Workspace `members`: `core` and `src-tauri`.
- Keep the existing `pub use` lines in `core/src/lib.rs`. Add `pub mod` for every new core stub. Core dependencies, all building on Rust 1.75: `serde` 1 with `derive`, `serde_json` 1, `sha2` 0.10, `rand` 0.8 with `std_rng`, `flate2` 1 with `default-features = false` and `rust_backend`. No `anyhow`. The lockfile is updated in this package. Later commands use `--locked`.
- Desktop crate layout from §4.2, with a path dependency on `xword-core`. Versions from SPEC.md §7.1: `tauri` 2.12.7, `tauri-build` 2.7.6, `tauri-plugin-dialog` 2.8.4, `rust-version = "1.90"`. Also add `reqwest` 0.12 with `default-features = false` and features `blocking` and `rustls-tls`, so WP-13 can download without editing `Cargo.toml`. `main.rs` runs `ensure_production` and then `startup` inside one `tauri::async_runtime::spawn_blocking` closure. The status callback writes `AppState.status`.
- `tauri.conf.json`: version `0.1.0`, identifier `dev.crossword.desktop`, product name `Crossword`, and the D-19 window. `withGlobalTauri` is false. CSP matches anagram: `default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:`. `build.frontendDist` is `../ui-web/dist`. `build.devUrl` is `http://localhost:1420`. `build.beforeDevCommand` is `npm --prefix ../ui-web run dev`. `build.beforeBuildCommand` is `npm --prefix ../ui-web run build`. `bundle.targets` is `["app"]`. `bundle.icon` is `icons/32x32.png`, `icons/128x128.png`, `icons/128x128@2x.png`, `icons/icon.icns`, `icons/icon.ico`, and `icons/icon.png`. Copy those six files from `/Users/vijay/git/personal/anagram/src-tauri/icons/`. Do not draw new art. No later package edits `tauri.conf.json` or `src-tauri/icons/`. `capabilities/default.json` is `core:default` only. The dialog plugin is for the fatal startup dialog. `menu.rs` stubs `attach` and `item_labels` (D-21). Do not build the menu here.
- `src-tauri/src/lib.rs` is `pub mod dto; pub mod session; pub mod install; pub mod menu;` and `pub use session::reduce_dto;`. The session stub defines `reduce_dto`, `dispatch`, `get_state`, `production`, and `startup` with the §4.2 signatures. `install.rs` stubs `ensure_with`, `ensure_production`, `lexicon_ready`, and `notices`. `ensure_production` returns `Err` with text that has no URL. `main.rs` calls `.plugin(tauri_plugin_dialog::init())`, registers only `get_state` and `dispatch`, then in `setup` manages `session::production(app_data_dir)`, calls `menu::attach(app.handle())`, and inside one `spawn_blocking` runs `ensure_production` then `startup` (D-23). The session stub sets `started_ms` to `None` and `now_ms` to a function that returns 0. `app.rs` stubs `Session::installing`. `dto.rs` stubs `ui_state` and `Notice`. The bin sets `test = false`.
- Stubs define §4 types. Bodies that no test calls may be empty or return a default. No `unimplemented!()` on a path G0 executes. Stub modules contain no tests.
- `main.ts` calls the three mount functions. Their stubs do nothing.
- `types.ts` includes phase `installing` (§4.3). `ipc.ts` exports `subscribe` and `publish` (§4.5). The keymap stub may return `null` for every event. WP-8 replaces it.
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

**Do:** Implement §4.1 `production_pins`, `check_hashes`, and `load` using D-1, D-10, D-17, and D-22. Normalization is uppercase, then delete every character that is not `A`–`Z`. A headword clue is the first `oewn` definition, otherwise the first remaining definition. A plural with no row of its own uses the stem clue prefixed with `Plural. `. Keep Webster rows. Gunzip on load with the `flate2` dependency from WP-0. Keep `Lexicon::empty()`. `load` writes `thesaurus.json` in the §4.1 shape. Tests pass bytes or tiny gzip files in the test module. They do not download and they do not read a machine-wide copy of the real dictionary. They do not call `ThesaurusIndex::from_json_str` (that body is still the WP-3 stub in this wave). Assert the written JSON fields.

**Done when:** A fixture with one `oewn` row and one `webster1913`-only row keeps both. A word with both sources uses the `oewn` clue. A noun plural whose stem has an `oewn` noun tag gets the `Plural. ` prefix. Two `oewn` rows with the same `synset_id` write one sense whose `lemmas` are both words. A `webster1913` row with null `synset_id` is its own sense. `production_pins()` against the wrong bytes fails. The same bytes pass when the test supplies their own digests. `cargo test -p xword-core --locked` passes.

### WP-3 — Thesaurus index

**Owned:** `core/src/thesaurus.rs`, `core/tests/thesaurus.rs`, `scripts/build_thesaurus.py`, `data/fixtures/thesaurus_mini.json`.

**Do:** `from_path`, `from_json_str`, `empty`, pattern, length, exclude, limit 50, and ranking (SPEC.md §6, D-18, D-22). `from_json_str` accepts the §4.1 `senses` array. Index gloss tokens while building the index. A query does not walk every sense. A sense with lemmas `glad` and `happy` returns `glad` for query `happy` and does not return `happy`. A gloss fixture returns its headword when `include_gloss_matches` is true and returns nothing when it is false. Tokens follow D-22. The mini fixture has about 30 headwords, including more than one `happy` sense. The script accepts `--wn-dir` and `--out`, prints usage for `--help`, and does not download (D-9). If a WordNet `index.*` file is already on the machine, check the hex word-count field against a few lines. If it is not, report `BLOCKED` for that check only and do not fetch WordNet. The install path does not run the script.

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

**Do:** Navigation, typing, auto-advance, check, reveal, completion, and thesaurus open/close/query/pick/filter. Thesaurus tests call `ThesaurusIndex::from_json_str` on a `senses` document in the test file, not `from_path` (the mini fixture is WP-3's and is not in this package's tree yet). D-3, D-6, D-7, D-8, D-14, D-15, D-22, D-24. A new panel has `include_gloss` true, and a gloss query returns that headword. `NewPuzzle` with `RejectingSource` returns `Err(NoLexicon)` and leaves the session unchanged. Implement `Session::installing`. Play tests use `Session::from_puzzle` and the puzzle fixtures. `NewPuzzle` sets `elapsed_ms` to 0. Resume copies `elapsedMs` from the file. Do not read a clock (D-20). `NewPuzzle { seed: Some }` goes through `PuzzleSource`. Test `assemble` on `data/fixtures/fill_poc/t5.txt` and `words_small.csv` with a tiny lexicon, and assert a solved puzzle whose clues came from that lexicon. Do not require a generated 10×10 to solve. Do not use the 201,520-word cache. Keep `RejectingSource` and the name `SeedSource`. Resume calls `persist::load` with `canonical_bytes`'s digest and applies the file only on `Ok`. Do not reimplement the temp-file write. Debounce stays in WP-9.

**Done when:** Tests cover every `Action` arm and the navigation edges in SPEC.md §9. `cargo test -p xword-core --locked` passes.

### WP-7 — Wire DTO

**Owned:** `src-tauri/src/dto.rs`.

**Do:** Map §4.3 one-to-one onto `Action`. The phase enum includes `installing`, `playing`, and `solved`. `ui_state` does not return `installing` (D-23). Reject a non-letter and an unknown filter name. Implement `ui_state`. Tests live in `dto.rs` under `#[cfg(test)]`. Do not add a second test file. Do not edit `ui-web/src/types.ts`. If a tag or a `UiState` field differs from that file, stop and report `BLOCKED`.

**Done when:** A serde test round-trips every tag. JSON for a playing state does not contain the hidden solution string.

### WP-8 — Keymap

**Owned:** `ui-web/src/input/keymap.ts`, `ui-web/src/input/keymap.test.ts`.

**Do:** SPEC.md §9.2, D-8, and D-16. `keyToAction` is pure. Cover Esc, Enter in the grid and in the list, Tab wrap, arrows, Space, letters, Backspace, and Delete. Also Meta+L, Meta+Shift+L, Meta+Alt+L, Meta+E, Meta+Shift+E, and Meta+N, using `metaKey`. Do not bind Meta+Q or reveal-puzzle.

**Done when:** `npm --prefix ui-web run test` and `npm --prefix ui-web run typecheck` pass.

### WP-9 — Session

**Owned:** `src-tauri/src/session.rs`, `src-tauri/src/menu.rs`.

**Do:** §4.2, D-14, D-20, D-21, D-23, and D-24. The session mutex is the only game-state mutex. `ready` and `status` are separate, so the installing view does not wait on the solver. `dispatch` and `reduce_dto` call `reduce` and return `dto::ui_state` only when `ready` is true. `production` follows D-24 and does not dispatch. Tests build `AppState` with `ready: true`, `pins: None`, and a `PuzzleSource` that returns a fixture for seed 1. `startup` on `Ok` stores the lexicon and thesaurus, calls `reduce` for `NewPuzzle { seed: Some(saved or 1) }`, then sets `ready`. With `pins: None` that source is the fixture. With `pins: Some` it is `SeedSource`. A test calls `startup` with `Err` and sees phase `installing`, `cells` empty, and the error text. A test calls `startup` with `Ok` and `pins: None` and sees the fixture puzzle and `ready` true. A test whose `NewPuzzle` returns `Err` sees `ready` stay false and status `No puzzle. Relaunch to try again.` `fixture_source` is the test source. Production leaves it `None`. `get_state` while `ready` is false returns `installing` even when the session already has letters. When `ready` is true, `get_state` and `dispatch` assign `install::notices` and the live `elapsedMs`. A test advances `now_ms` without sleeping and sees `elapsedMs` follow while `Playing`, then stop after `Solved`. Flush `store` and `store_current` on a 500 ms debounce and on shutdown. `store` writes the live elapsed value. Tests call the flush directly. No second copy of the puzzle. Replace the menu stub: `item_labels()` is the D-21 list, and `attach` emits the two events and makes Quit exit. Do not boot a webview. Tests live in `session.rs` and `menu.rs`. They do not download and they do not call the real generator. Do not edit `main.rs`.

**Done when:** `cargo test -p xword-desktop --locked` passes. A rejected dispatch leaves state unchanged.

### WP-10 — Render and accessibility

**Owned:** `ui-web/src/render/**`, `ui-web/src/a11y.ts`, `ui-web/src/a11y.test.ts`, `ui-web/src/styles.css`.

**Do:** Replace the render stub. Subscribe from `ipc.ts` (§4.5). Render `UiState` only. For `installing`, the only content is the install notice. No grid, no toolbar, no `#thesaurus-root`. For `playing` and `solved`, build the window in SPEC.md §9.1: toolbar, square grid sized to the puzzle, Across as a vertical list, Down as a full-width wrapping band, and an empty `#thesaurus-root`. Grid `role="grid"`, clue lists as buttons, marks not by color alone, focus trap on dialogs. `a11y.ts` exports `trapFocus`. No answer checking in TypeScript. Do not set the OS window size (D-19). Toolbar Check dispatches `checkLetter`, `checkWord`, and `checkPuzzle`. Toolbar Reveal dispatches `revealLetter` and `revealWord`. The toolbar clock follows D-20. A test formats 724000 as `12:04`. A test renders phase `installing` as the notice and no `role="grid"`. Do not draw the thesaurus body. No in-page title bar. An unfinished puzzle (any `cells[].letter` set) asks before `newPuzzle` is dispatched (D-16). `menu-reveal-puzzle` always asks, then dispatches `revealPuzzle`. Listen only when Tauri internals exist; tests call the handler. Do not edit `menu.rs`. `docs/wireframe.html` is the region picture. Follow §9.1 where the sample differs. Do not edit or stage it.

**Done when:** `npm --prefix ui-web run test` and `npm --prefix ui-web run typecheck` pass.

### WP-11 — Thesaurus panel

**Owned:** `ui-web/src/thesaurus/**`.

**Do:** Replace the thesaurus stub. Subscribe from `ipc.ts`. If `#thesaurus-root` is missing, return. Otherwise fill that element only, per SPEC.md §9.1: active-entry heading, search box, pattern line, and the chips Length, Pattern, and Hide used. Those dispatch `thesaurusSetFilter` for `length`, `pattern`, and `excludeFilled`. Do not show a gloss chip. Gloss matching is already on (D-22). The panel also dispatches `thesaurusQuery` and `thesaurusPick`. It does not build the pattern and it does not write cells. Debounce about 80 ms lives here. Tests sit inside this directory.

**Done when:** The panel tests pass without a Rust process. Typecheck passes.

### WP-12 — IPC leak tests

**Owned:** `src-tauri/tests/ipc_leak.rs`.

**Do:** Build the session with `xword_core::app::Session::from_puzzle` and a fixture puzzle. Seeded random actions through `xword_desktop::reduce_dto` with `Lexicon::empty()`, `ThesaurusIndex::empty()`, and `RejectingSource`. Serialize the returned `UiState`. Assert the JSON has no `solution` or `answer` key. A `word` key is allowed only under `thesaurus.results`. An unrevealed letter the user did not type or pick is absent. Check does not send the expected letter. A clue that contains its answer is a finding, not a failure (V8). Do not send `newPuzzle`. Do not read the lexicon directory and do not open a socket.

**Done when:** `cargo test -p xword-desktop --locked --test ipc_leak` passes.

### WP-13 — Installer and About

**Owned:** `src-tauri/src/install.rs`, `ui-web/src/about.ts`.

**Do:** Replace `ensure_with`, `ensure_production`, `lexicon_ready`, and `notices` without changing the `pins == None` rule in §4.2. `ensure_with` asks `fetch` for `xwordlist.dict`, `dictionary.jsonl.gz`, `LICENSE-DATA.md`, and the Nexus `LICENSE`, writes them, calls `status` with `Downloading word list…` then `Checking files…`, then `lexicon::check_hashes` and `lexicon::load`, then `ThesaurusIndex::from_path` on `thesaurus.json`. It returns `Prepared`. `ensure_production` passes the §8.7 URLs and a blocking reqwest fetcher. Tests call `ensure_with` only. With `Some(production_pins())`, `lexicon_ready` is false until those two digests match. `notices` returns one `dto::Notice` for the Nexus `LICENSE` and one for `LICENSE-DATA.md`. `about.ts` creates `#about-root` on `document.body` when it is missing, renders `UiState.notices`, and calls `trapFocus`. `index.html` stays `#app` only. `menu-about` opens that dialog. Listen only when Tauri internals exist; tests call the open function. The Project Gutenberg credit is a link, and the product name stays `Crossword`. Leave `dictionary.jsonl.gz` as that gzip file on disk. Do not contact Project Gutenberg. Do not fetch WordNet (D-9). Do not run `cargo tauri build` or `cargo tauri dev`. Do not edit `Cargo.toml`, `session.rs`, `menu.rs`, `main.rs`, or `dto.rs`. Do not print a public URL. `InstallError` text does not contain `http`. Tests live in `install.rs` under `#[cfg(test)]`. Do not add a file under `src-tauri/tests/`.

**Done when:** A unit test feeds `ensure_with` a directory, fixture bytes, those bytes' digests, and a fake fetcher. `Prepared`'s thesaurus returns the other lemma of a two-word synset and the fixture headword for its gloss. The Nexus file is stored as `LICENSE`. The status callback received the two D-23 strings and no URL. `production_pins()` rejects the fixture bytes. `check_hashes` with the fixture's own digests accepts that directory. The test log shows no public URL. `cargo test` does not call `ensure_production`.

### WP-14 — Integration gate

**Owner:** orchestrator. No feature edits.

**Do:** Run G5. If `lib.rs` gained a duplicate `pub mod`, keep one of each. Do not commit a lexicon file. Leave `docs/fill-search-speed.md` and `docs/wireframe.html` untracked. Run `make fill-check` only when `LEXICON_DIR` already points at a directory whose two pinned hashes match. `fill_poc` does not prove clues; the lexicon tests do.

### WP-15 — App bundle

**Owner:** orchestrator. No feature edits.

**Do:** Run G6 (D-25). `cd /Users/vijay/git/personal/crossword` and run `cargo tauri build --bundles app`. If the CLI rewrites `src-tauri/Cargo.toml`, revert every change the build does not need. Do not commit `src-tauri/gen/`, `target/`, or the `.app`.

**Done when:** A `Crossword.app` exists under `src-tauri/target/release/bundle/macos/`. A search of that bundle finds none of `xwordlist.dict`, `dictionary.jsonl.gz`, `thesaurus.json`, or `fill-cache.txt`.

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
| G6 | `cargo tauri build --bundles app` | `Crossword.app` exists under `src-tauri/target/release/bundle/macos/`. The bundle contains no §4.4 lexicon filename |

`make fill-check` is not part of G0–G5. An absent `LEXICON_DIR` is a skip, not a failed gate. G6 is the installable package. First launch still needs a network (D-23).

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

- [ ] `docs/RUNBOOK.md` and `docs/SPEC.md` are committed on `poc` before any worktree. That SHA is not `dc7825d`. `git cat-file -e <sha>:docs/RUNBOOK.md` succeeds.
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
- [ ] `tauri.conf.json` window is 1240×720. Native menu labels are Reveal Puzzle, About, Quit.
- [ ] `main.rs` runs `ensure_production` then `startup` inside one `spawn_blocking`. `AppState` has `lexicon`, `thesaurus`, `ready`, `status`, and `fixture_source`. `types.ts` phase includes `installing`. The Nexus file on disk is `LICENSE`.
- [ ] `Crossword.app` contains no lexicon file (G6).
