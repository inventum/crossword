# Crossword Desktop — Product & Technical Spec (Tauri 2)

**Status:** Draft v0.12 (2026-11-29) · **Platform:** macOS first · **Working name:** Crossword Desktop
**Reference repo (read-only):** `/Users/vijay/git/personal/anagram` (branch `main`, clean at research time)

**Legend:** `[verified]` = checked in a file or directory during research. `[INFERENCE]` = not verified; check before relying on it.

---

## 1. Overview

A desktop crossword app on Tauri 2 (Rust core, TypeScript UI). It plays NYT-style puzzles: black squares, numbered grid, Across/Down clues, arrow and Tab navigation, check and reveal, auto-advance, and a completion state. A **thesaurus panel** lets the player select an entry, type a meaning (for example `happy`), and get candidates filtered by the entry's length and filled letters (for example `_A_E`).

## 2. Goals and Non-Goals

| Goals (v1) | Non-goals (v1) |
|------------|----------------|
| Play an on-demand 10×10 whose every entry has a clue (§5.1). No authored grid and no bundled puzzle pack | Multiplayer, accounts, sync, cloud save |
| Check and reveal at letter, word, and puzzle scope | Online puzzle store or runtime network lookups. The lexicon is downloaded at install (§8.7), then used offline |
| Completion detection; save and resume | Cryptic or variety formats; rebus (v2); import of `.puz` or other formats (later, Q2); 21×21 and larger grids (deferred, M7) |
| Thesaurus constrained by the selected entry | In-app puzzle editor |
| Keep anagram's rules: pure Rust core, DTO allow-list, dumb frontend | NYT-quality clues. A generated clue is a dictionary line (§5.1) |

## 3. User Stories

| ID | Story | Acceptance |
|----|-------|------------|
| US-1 | Start or resume | Launch resumes the last unfinished puzzle; otherwise starts a generated puzzle from the stored seed, or seed 1 (§5.1). "New puzzle" scans to the next solved seed. |
| US-2 | Navigate | Click or arrow keys. Active entry and clue are highlighted. |
| US-3 | Type and auto-advance | A letter fills the cursor cell and moves to the next open cell in the entry. When the entry is full, move to the next entry (setting `autoAdvance`, default on). |
| US-4 | Check | Check letter, word, or puzzle. Wrong cells get a glyph and `aria-label`, not color alone. |
| US-5 | Reveal | Reveal letter, word, or puzzle. Revealed cells are marked; the puzzle is flagged as solved with help. |
| US-6 | Completion | All open cells match the solution: "Solved" banner, timer stops. |
| US-7 | Thesaurus | Enter in the grid opens the panel for the active entry. Pick a candidate to fill the entry if it fits (§6.6). |

## 4. Puzzle Model

### 4.1 Grid and cells

Rectangular `rows × cols` grid; square only in v1. Cells are `open` (one answer letter) or `block`. Rebus is v2; the schema reserves a field (§4.4). Coordinates are zero-based `(row, col)`, row-major.

### 4.2 Numbering (NYT rules)

- An **entry** is a maximal run of open cells in one direction, length ≥ 3 (V3).
- A cell **starts Across** if it is open, its left neighbor is a block or edge, and its right neighbor is open. Down is the same with above and below.
- Numbers go in reading order to every cell that starts an Across or Down entry. One number can serve both directions.
- Clue lists are sorted by number. Numbers in a puzzle file must match derived numbers (V7), or loading fails.

### 4.3 Validation

| ID | Rule | Severity |
|----|------|----------|
| V1 | Rectangular; dimensions match; characters are `#` or `A`–`Z` | error |
| V2 | Every open cell is in both an Across and a Down entry (no unchecked letters) | error |
| V3 | Every entry has length ≥ 3 | error |
| V4 | 180° rotational symmetry (block at `(r,c)` ⇔ block at `(R-1-r, C-1-c)`) | error |
| V5 | All open cells form one connected component | error |
| V6 | No duplicate answers (case-insensitive) | error |
| V7 | Every entry has a clue; numbers in a puzzle file match derived numbers | error |
| V8 | Clue text does not contain its own answer as a whole word | warn (WordNet glosses can contain answers; `src-tauri/tests/ipc_leak.rs` reports this as a finding) |

### 4.4 Puzzle file (JSON, `schemaVersion` 1)

`#` is a block; letters are the solution. `rebus` must be empty in v1.

```json
{
  "schemaVersion": 1,
  "id": "fixture-3x3-001",
  "title": "Word square (fixture)",
  "author": "fixture",
  "rows": 3,
  "cols": 3,
  "grid": ["BAD", "ARE", "DEN"],
  "rebus": {},
  "clues": {
    "across": [
      { "number": 1, "text": "Not good" },
      { "number": 4, "text": "Unit of area, in metric" },
      { "number": 5, "text": "Animal's lair" }
    ],
    "down": [
      { "number": 1, "text": "Not nice" },
      { "number": 2, "text": "Measure of land" },
      { "number": 3, "text": "Hollow place" }
    ]
  }
}
```

Derived numbering: `1` starts Across and Down; `2`, `3` start Down; `4`, `5` start Across. Every open cell is checked both ways, so V2 passes.

**Sizes:** v1 play is the on-demand 10×10 (§5.1). There is no authored puzzle and no bundled 15×15. A 15×15 block pattern, when a numbering fixture or the §5.2 probe needs one, comes from `template_gen.rs`. 5×5 and 7×7 are fill and validation fixtures, not playable. 3×3 is a format fixture. 21×21 (NYT Sunday size) is deferred to M7 and is not in v1 (Q1).

## 5. Grid Generation

- **Puzzle source:** the fill solver (§5.1). v1 has no authored grid and no bundled puzzle pack. The JSON file (§4.4) is the fixture format and the saved form of a generated puzzle. Import from `.puz` is later (Q2). The desktop app does not call the solver yet. The fill and template POC on branch `poc` has been run. A 15×15 fill probe is §5.2. It is not the on-demand size.
- **Templates:** block patterns satisfying V1–V5, with 180° symmetry by default (odd sizes may have an open center). Every block pattern is generated (§8.6). There is no hand-drawn set. 5×5 and 7×7 are enumerated or random-searched. `GenParams::for_size` in `core/src/template_gen.rs`: a 10×10 falls through to 8%..=40% of the cells, so 8..=40. The on-demand floor is 20 (§5.1), and that function does not use it yet. A 15×15 default is 36..=40 black squares (16.0%–17.8% of 225) and at most 10 three-letter entries. The §5.2 probe used 45..=90 instead.
- **Fill:** extract slots. The word list is split by length, so a slot of length L starts as that slice only, then indexed by `(length, position, letter)`, candidates sorted by score. `Search::dfs` picks the open slot with the fewest remaining words (MRV) and tries its words in that order. One forward hop drops letters a small crossing domain no longer supports. No duplicate answers. A node is one entry to `dfs`. Equal scores use a seeded tie-break. The node budget is 20,000 per attempt; past that the grid is cleared and the tie-break salt changes. A larger budget does not make a node cheaper. It only delays the restart. The on-demand clock is 5 seconds per seed (§5.1). The §5.2 probe used 60 seconds. The search edits domain bitsets in place and keeps a live candidate count per slot. Full arc consistency was slower per node and is not used. Detail is in `docs/fill-search-speed.md`. An iterative rewrite of the same walk would do the same bitset work. Extra threads run other seeds. They do not split one `dfs`.
- **Failure:** return the best partial fill with a reason (`Timeout`, `Exhausted`, `NoTemplate`).
- **Quality score:** mean word score, penalties for low-score words and excess 3-letter entries, and a hard floor on minimum word score.
- **Output** of the solver is a fill. Each placed word gets its CloudBytes clue (§5.1). A string with no clue under those rules is not placed.
- **Word list:** scores come from Crossword Nexus `xwordlist.dict` (MIT; §8.5). Keep only `A`–`Z` entries of length 3–15; drop entries containing digits or spaces. Use the list's score as a ranking input. Scores (0–100) are the list's own. Definitions come from CloudBytes v2, not from `data/words.json` (§8.1, §8.5). A generated fill keeps a Nexus entry CloudBytes defines, and a plural of a noun CloudBytes defines (§5.1). The thesaurus is a separate export (§8.4).

### 5.1 On-demand generation (2026-11-27)

The generator hands the user a filled grid by scanning seeds. A string CloudBytes defines uses that definition as its clue. A plural of a defined noun, with no row of its own, uses that noun's definition prefixed with "Plural. ". Any other word with no definition is not placed.

| Item | Decision |
|------|----------|
| Grid | 10×10. This is not a word square: across and down are different words, and the grid has black squares. A solid 10×10 word square is a different object and is not a fill target. |
| Black squares | 20 of 100 cells, the floor. The cap stays 40. The search tries a white cell first (`WHITE_FIRST_PERCENT` is 82 in `core/src/template_gen.rs`), so it stops at the floor. A window of 16..=24 therefore averages about 16, not 20. The POC `GenParams::for_size(10, 10)` is still 8..=40; the 20-cell floor is the decision, not yet that function's default. |
| Normalization | Uppercase, then delete every character that is not `A`–`Z`. `Li Po` matches `LIPO`. `Tex.` matches `TEX`. |
| Eligible answer | A Nexus `A`–`Z` entry of length 3–15 whose normalized string is a CloudBytes headword, or a plural of a noun CloudBytes defines. Plural test, first hit wins: length ≥ 5 and suffix `IES` → replace with `Y`; else length ≥ 5 and suffix `ES` → drop `ES`; else length ≥ 4, suffix `S`, not `SS` → drop `S`. That stem must be a headword tagged `noun`, including a stem that is also a verb (`FILMS` from `FILM`, `ANSWERS` from `ANSWER`). 150,310 strings match a headword (102,302 exact `word` values, 48,008 only after normalization). 51,210 noun plurals are added. The fill list is 201,520. |
| Clue text | A headword uses the first `oewn` definition, otherwise the first remaining definition. A plural with no row of its own uses the stem's clue prefixed with `Plural. ` (the space is part of the prefix). The dictionary line is not otherwise rewritten. A cross-reference still counts (`PYE` → "See 2d Pie (b)."). The first sense can be the unfamiliar one: `BACON` is Roger Bacon, `TENOR` is an instrument range, `FOREGO` is "be earlier in time", `APRICOT` is the tree, `LED` is the diode. Headwords that are already plural (`BABIES`, `BOXES`) use their own definition and do not get the prefix. |
| Not eligible | A concatenation CloudBytes does not define (`LARGEPRINTCLUES`, `CRAFTVODKA`). Glosses of the pieces are not joined into a clue. A verb-only or adjective-only inflection (`ABDUCTS`, `AAHS`, `SLYS`, `ABLES`, `LINEARISES`). An inflection whose stem has no part-of-speech tag. Of 57,475 inflections with no row, part of speech was tagged on 57,335: 43,750 noun, 7,470 noun and verb, 5,087 verb only, 915 adjective only, 113 other. `RNAS` is kept because `RNA` is a noun. The two `ery` rows are removed when `dictionary.jsonl.gz` is read. They are Webster's `fry` with the leading F missing ("A dish of anything fried."). The pinned file is not rewritten. `ERY` is not a headword, so it is not a fill answer and not a thesaurus lemma. Words that only begin with those letters (`ERYNGO`, `ERYTHEMA`) stay. |
| Identity | One seed names the puzzle. The same seed, word list, and solver rebuild the same template and the same fill. |
| Cursor | Store the seed of the grid now shown (§10). |
| Next puzzle | From that seed, try the following seeds in order and present the first fill that returns solved. |
| Skip | A seed that reaches the per-seed time budget is skipped. The skip covers a grid the solver did not finish and a grid that may have no fill. The search does not prove the skipped grid is unsolvable. |
| Budget | 5 seconds per seed. Node budget 20,000 per attempt, the `fill_poc` default used for the measurement below. |
| Parallel | Up to 5 solvers may run ahead, one seed each. One fill is one `dfs` and is not split across threads. The grid shown is the lowest seed that solves. A later seed that finishes first waits until every seed before it has failed. |

Black-square check, 2026-11-27, 40 seeds at 10×10: window 8..=40 mean 9.65 (range 8–16); window 16..=24 mean 16.05 (range 16–18); floor 20 with cap 40 mean 20.00, and every seed had 20 black squares.

Measured 2026-11-27 on seeds 1–50, Crossword Nexus `xwordlist.dict` (SHA-256 `a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4`), template defaults from `GenParams::for_size(10, 10)` (black squares 8–40, at most 10 three-letter entries). One solver: 23 of 50 solved. Solve times 0.002–4.86 s (median 0.08 s). Average wait to the next solve about 6.5 s. Longest gap: seeds 1–5, about 25 s, then seed 6. Next longest: seeds 44–47, about 20 s. Every timeout was still in the first half of its grid. Grids with 30 or more entries solved 21 of 22 times. Grids with 26 or fewer solved 0 of 15. Grids with 28 entries solved 2 of 13. Five solvers on an 8-core machine: the same 50 seeds finished in 40.9 s of wall clock, against 169 s one at a time, and 21 of 50 solved. Seeds 22 and 50 solved alone (3.15 s and 4.86 s) and timed out in the pool. The first finished grid was seed 6 at 6.3 s.

Measured 2026-11-27 on the clued subset: 150,310 Nexus entries that CloudBytes defines (inflections with no row removed). 10×10, black squares fixed at 20, 5 seconds, node budget 20,000, seeds 1–8: 5 solved (seeds 2, 3, 4, 6, 7). Seeds 1, 5, and 8 hit the time budget. `AAHS`, `RNAS`, and `SLYS` are absent.

Measured 2026-11-27 after keeping noun plurals: 201,520 entries (150,310 defined strings plus 51,210 plurals). Same 10×10 setup, black squares fixed at 20, seeds 1–8: 7 solved (seeds 2–8). Seed 1 hit the time budget. A plural clue is the stem's definition prefixed with "Plural. ". `FILMS` is kept. `AAHS`, `SLYS`, `ABDUCTS`, and `ABLES` stay out.

### 5.2 15×15 probe (2026-11-29)

Not an on-demand size and not an M5 exit test. There is no `src-tauri/` or `ui-web/` tree, so the desktop app does not call the solver. The run called `generate_template` and `fill` on the 201,520-word clued list (`FILMS` kept; `AAHS`, `SLYS`, `ABDUCTS`, `ABLES` out). The harness is outside this repo. Profiles and the dropped arc-consistency pass are in `docs/fill-search-speed.md`.

The code default `GenParams::for_size(15, 15)` is 36..=40 black squares. This probe overrode that to 45..=90 (20% floor, 40% cap), 3-letter cap 10, node budget 20,000, 60 seconds. White-first search stopped at the floor. Seeds 1–4 had 45 black squares. Seed 5 had 46. Mean 45.2 of 225 (20.1%). Each template finished in under 0.15 s.

Before the in-place search, the same five seeds at 60 s solved 2 of 5: seed 2 in 10.92 s, seed 3 in 1.13 s. Seeds 1, 4, and 5 timed out at 43/60, 57/60, and 28/56.

After that change:

| Seed | Black | Slots | Status | Placed | Time | Attempts |
|------|------:|------:|--------|-------:|-----:|---------:|
| 1 | 45 | 60 | Timeout | 47/60 | 60 s | 46 |
| 2 | 45 | 66 | Solved | 66/66 | 6.20 s | 6 |
| 3 | 45 | 64 | Solved | 64/64 | 0.31 s | 1 |
| 4 | 45 | 60 | Solved | 60/60 | 4.26 s | 4 |
| 5 | 46 | 56 | Timeout | 34/56 | 60 s | 41 |

3 of 5 solved. Nodes per second were about 14k–18k, and about 40k on seed 3, which finished in one attempt of 12,374 nodes. Seeds 1 and 5 returned `Timeout`: no fill found, and no proof there is none. Only `Exhausted` would mean the tree was finished. None of these runs returned `Exhausted`.

36..=40 is more open than this 45-square floor, and that default window was not the one timed here. Fewer black squares leave longer entries and more crossings, so a fill is harder. On the unfiltered 10×10 run, grids with 26 or fewer entries solved 0 of 15 and grids with 30 or more solved 21 of 22. Those grids sat near the 8-black floor, so that split is entry shape, not a sweep of the black-square fraction.

Published density, read 2026-11-29, not re-measured on our grids. A weekday New York Times 15×15 sits in the more open band: Margaret Farrar's ceiling was one sixth of the grid, and the Wolfram grid-maker note states that as fewer than 38 black squares. Will Shortz's construction sheet says that old 16% cap is no longer strict. A Times cryptic 15×15 is on the order of 30% black, with answers of at least 4 letters and about half the letters checked. That pattern fails V2 and is a non-goal (§2). Sources: Raymond Simon, ACES, 2021-05-06; Wolfram Demonstrations, Crossword Grid Maker; Shortz's rules as posted at barelybad.com; cruci2.com, "de l'ordre de 30%"; Wikipedia, "Cryptic crossword".

## 6. Thesaurus Interface

### 6.1 Input and context

- Free text, up to 400 characters: letters, spaces, hyphens, apostrophes. Trimmed and lowercased; internal spaces join with `_` for headword lookup. Debounce about 80 ms `[INFERENCE]`. A clue copied from the list uses the same limit.
- A query opens the panel. Focusing the search box does too. Results stay off the wire until the panel is open.
- Context is the active entry. The **pattern** is built in the core from `PlayState.letters`: one character per cell, a letter if filled, `_` if blank. The frontend never builds it.

### 6.2 Output

At most 50 candidates (`limit`), each with `word`, optional `senseLabel`, and `source` (`synonym` or `gloss`), plus `truncated` and `totalBeforeLimit`.

### 6.3 Filters

| Filter | Default | Notes |
|--------|---------|-------|
| Length equals entry length | on | Toggle to see all lengths |
| Pattern matches entry letters | on | Blank cells are wildcards |
| Exclude words already in other filled entries | on | Avoids duplicate answers (V6); the active entry is not excluded |
| Alphabetic `a`–`z` only | always | Multi-word and hyphenated headwords dropped |
| Include loose gloss matches | on | v1 has no synonym file. Matches query tokens in glosses; ranked lowest. The chip stays hidden (runbook D-22) |

### 6.4 Ranking (deterministic)

1. Synonyms of an exact headword match on the query.
2. Sense rank in file order (the first synset for that headword is rank 1), with the part-of-speech label shown. WordNet `index.*` order is not available in v1.
3. Word-list score, if present (descending).
4. Alphabetical.

### 6.5 Data source

`lexicon::load` writes `<app_data_dir>/lexicon/thesaurus.json` from `dictionary.jsonl.gz` (runbook D-22). Open English WordNet rows that share `synset_id` are one sense, and the lemmas are the synonyms. A noun plural with no dictionary row is added as a lemma on the sense whose gloss is the stem clue. If no sense has that gloss, `load` appends one, containing the stem and the plural. A query that begins with `Plural.` ignores that prefix when matching gloss tokens, so a copied plural clue still hits the stem gloss. Loaded once at startup from that file, read-only. `scripts/build_thesaurus.py` is not on this path (§8.4). Tests use `data/fixtures/thesaurus_mini.json` (§11). `thesaurus.json` is not committed.

### 6.6 Pick

`ThesaurusPick(word)` writes letters into the active entry as **user letters**: not checked, not revealed. It is allowed only when `len(word) == entry length` and the word matches the pattern. Otherwise the status is "doesn't fit" and nothing changes. Auto-advance and completion checks run afterward.

### 6.7 Query API (signatures only)

```rust
// core/src/thesaurus.rs
pub struct ThesaurusIndex { /* headword -> Vec<Sense>; Sense { rank: u16, label: String, lemmas: Vec<String>, gloss: String } */ }

impl ThesaurusIndex {
    pub fn from_path(path: &Path) -> anyhow::Result<Self>;
    pub fn from_json_str(json: &str) -> anyhow::Result<Self>;
    pub fn search(&self, query: &str, filter: &CandidateFilter, limit: usize) -> SearchResult;
}

pub struct Pattern { /* one Option<char> per cell */ }
impl Pattern {
    pub fn parse(s: &str) -> Result<Pattern, PatternError>;   // "_A_E"; '_' or '.' is blank
    pub fn from_cells(cells: &[Option<char>]) -> Pattern;     // from PlayState letters
    pub fn matches(&self, word: &str) -> bool;
}

pub struct CandidateFilter {
    pub length: Option<u8>,
    pub pattern: Option<Pattern>,
    pub exclude: std::collections::HashSet<String>,
    pub include_gloss_matches: bool,
}
pub struct Candidate { pub word: String, pub sense_label: Option<String>, pub source: CandidateSource }
pub enum CandidateSource { Synonym, GlossMatch }
pub struct SearchResult { pub candidates: Vec<Candidate>, pub total_before_limit: usize, pub query_normalized: String }
```

## 7. Architecture

### 7.1 Stack and conventions

| Item | Decision | Source |
|------|----------|--------|
| Shell | Tauri 2, same pinned line as anagram: `tauri 2.12.7`, `tauri-build 2.7.6`, `tauri-plugin-dialog 2.8.4` | `anagram/Cargo.lock` [verified] |
| MSRV | Desktop crate `1.90`; core crate `1.75` (anagram's root value) | `anagram/src-tauri/Cargo.toml`, `anagram/Cargo.toml` [verified] |
| Frontend | Vite + vanilla TypeScript: `typescript ^7.0.2`, `vite ^8.3.8`, `@tauri-apps/api ^2.12.5` | `anagram/ui-web/package.json` [verified] |
| Core types | No `Serialize` or `Deserialize` derives. Puzzle-file and progress parsing use separate DTO structs. | Mirrors anagram AGENTS §4 #2 [verified] |
| Answer hiding | DTO allow-list; solution letters appear only in revealed cells (§7.4) | Mirrors anagram AGENTS §4 #3–#4 [verified] |
| Mutation | Single reducer: `Session::dispatch` → `reduce` | Mirrors anagram AGENTS §4 #7 [verified] |
| Game logic in TS | None | Mirrors anagram AGENTS §4 #6 [verified] |

### 7.2 Layers and module layout

```
ui-web/ (TS) ── invoke("get_state" | "dispatch") ──► src-tauri (commands, dto.rs, Session behind Mutex)
                                                         │
                                                         ▼
                              core/ (xword-core): reduce(), Puzzle, PlayState, ThesaurusIndex
```

```
crossword/
  Cargo.toml          [workspace] members = ["core", "src-tauri"]; Cargo.lock at root
  Makefile            test, data-thesaurus, validate-puzzles
  core/               crate xword-core: no Tauri, no serde on core types
    src/grid.rs       Grid, numbering, slots (§4.2)
    src/puzzle.rs     Puzzle, validation V1–V8; puzzle_file.rs serde *File structs
    src/play.rs       PlayState, navigation, typing, check/reveal, completion
    src/app.rs        Action, reduce(state, action, &Ctx)
    src/thesaurus.rs  ThesaurusIndex, Pattern, CandidateFilter, search
    src/persist.rs    progress DTO; save/load
    src/fill/         on-demand fill (§5.1). POC today: `core/src/fill.rs`, `core/src/template_gen.rs`, `core/src/bin/fill_poc.rs` on branch `poc`
  src-tauri/          crate xword-desktop; path dependency on ../core
    src/main.rs, dto.rs, session.rs; tests/ipc_leak.rs
    tauri.conf.json, build.rs, capabilities/default.json
  ui-web/             Vite + TS: src/main.ts, ipc.ts, a11y.ts, render/, thesaurus/, input/keymap.ts
  data/fixtures/      test fixtures only. No lexicon (§8.7)
  scripts/build_thesaurus.py
  docs/SPEC.md, docs/wireframe.html, docs/fill-search-speed.md
```

The lexicon is not in the binary and not in git. Install downloads it (§8.7). Anagram embeds `words.json` twice (`dictionary.rs`, `affix_hints.rs`), which its own docs list as an issue (`docs/architecture.md` §8 item 7). Do not copy that.

### 7.3 State model

```
Session { state: PlayState, rng: StdRng, thesaurus: ThesaurusPanel }
PlayState { puzzle_id, letters: Vec<Option<char>>, marks: Vec<Mark>, cursor, direction, phase: Playing | Solved, helped: bool, elapsed_ms }
Mark = None | Wrong | Correct | Revealed
ThesaurusPanel { open: bool, query: String, results: Option<SearchResult>, status: Option<String> }
```

`helped` is set by any reveal and is never cleared for that puzzle.

### 7.4 IPC and visibility

Two commands, as in anagram §5: `get_state() -> UiState` (read-only) and `dispatch(action: ActionDto) -> Result<UiState, String>` (sole mutation entry; locks the session, `reduce`, returns `UiState`). While the phase is `installing`, the page calls `get_state` every 500 ms (runbook D-23). That poll does not run during play. Thesaurus query and pick are dispatched actions, so results live in state and the reducer stays the only mutator. Cost: one dispatch per debounced keystroke.

| Field | Sent when | Notes |
|-------|-----------|-------|
| `cells[].letter` | `playing` or `solved` | A letter the user typed or picked, or a revealed solution letter. Never an unrevealed solution letter. Phase `installing` sends `cells` and `clues` empty |
| `cells[].mark` | Always | `none`, `wrong`, `correct`, `revealed` |
| `clues[].text` | `playing` or `solved` | Clues are not answers. Empty during `installing` |
| `seed`, `rows`, `cols`, `elapsedMs` | Always | Toolbar (§9.1). `elapsedMs` is the play clock |
| `thesaurus.entryLabel`, `thesaurus.length`, `thesaurus.pattern` | Always | Active entry, its length, and the pattern from filled letters. The core builds the pattern (§6.1) |
| Any answer string | Never | No `solution`, `answer`, or `word` key in any DTO |
| `thesaurus.results` | Panel open | May include a puzzle answer (Q8) |

Check sends only `mark`, never the expected letter. Reveal sets `Revealed` and writes the solution letter into `letters`, so the DTO needs no extra field.

### 7.5 Actions

| Action | Phases | Effect |
|--------|--------|--------|
| `NewPuzzle(id)` | any | Loads puzzle; resumes saved progress if the hash matches (§10) |
| `Navigate(Left\|Right\|Up\|Down)`, `NextEntry`, `PrevEntry`, `ToggleDirection`, `SetCursor(row, col)` | Playing | §9 keys; click |
| `TypeLetter(ch)`, `Backspace`, `Delete` | Playing | Editing |
| `CheckLetter`, `CheckWord`, `CheckPuzzle` | Playing | Set marks to `wrong` or `correct` |
| `RevealLetter`, `RevealWord`, `RevealPuzzle` | Playing | Set marks to `revealed`; set `helped` |
| `ThesaurusOpen`, `ThesaurusClose`, `ThesaurusQuery(text)`, `ThesaurusPick(word)`, `ThesaurusSetFilter(name, bool)` | Playing | §6 |

Completion is checked after each letter write and each reveal. `ActionDto` uses `#[serde(tag = "type", rename_all = "camelCase")]`, as in anagram's `dto.rs`. Letter variants are validated; non-letters are rejected.

### 7.6 Reuse from anagram

| Anagram path | Reuse | Plan |
|--------------|-------|------|
| `src-tauri/src/dto.rs` | DTO allow-list, tagged `ActionDto`, `into_actions`, letter validation | Copy pattern |
| `src-tauri/src/session.rs` (`Engine` L22, `Session` L39, `AppState` L177, `lock_session` L184–189) | Read-only engine; mutex session; poisoned lock → `"internal error"` | Copy |
| `src-tauri/src/main.rs` (`fatal` L12–19; commands L40–48) | Builder, startup error dialog, two commands | Copy |
| `src-tauri/tests/ipc_leak.rs` (`leak_check` ~L70) | Seeded action sweep; key and string checks | Copy structure |
| `src-tauri/capabilities/default.json`, `tauri.conf.json` | `core:default` only; CSP `default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:` | Copy |
| `ui-web/src/input/keymap.ts` (`keyToAction` L58), `a11y.ts` (`trapTab` L70, `applyA11y` L184), `ipc.ts` | Pure key map; focus trap and ARIA; `invoke` wrapper with FIFO queue | Copy pattern |
| `ui-web/vite.config.ts`, `tsconfig.json` | Port 1420 `strictPort`; strict TS | Copy |
| `src/app.rs` `reduce` (L151) | Pure reducer as only mutator | Pattern only |
| `data/words.json`, `data/words.manifest.json` | Definitions (first gloss clause) for 4–10 letter words | Pipeline pattern only. Not a fill source (no 3-letter entries) and not a thesaurus source (no synonym or hypernym relations) (§8.1) |
| `scripts/enrich_wordnet.py` (`parse_glosses`, `parse_lemma_index`, `parse_exceptions`, `parse_noun_synset_meta` ≈L76–106) | WordNet parsing | Copy and extend to all POS (§8.4) |
| `data/ATTRIBUTION.md`, `Makefile` (`WN_DIR ?= /tmp/wn/dict`) | Notice text; data target pattern | Copy and extend |

Not reusable: `signature_index.rs`, `affix_hints.rs`, `workbench.rs`, `game.rs`, and TUI files. **Copy in v1; no shared crate** (Q11). Do not carry over the double-embedded data, the TUI `min_size > max_size` panic, or Esc-quits divergence (`docs/architecture.md` §8). Add `src-tauri/gen/` to `.gitignore` on day one (AGENTS §6).

## 8. Data and Licensing

### 8.1 What anagram's data contains

| Fact | Evidence |
|------|----------|
| `data/words.json`: 86,587 entries with `word`, `definition`, optional `noun_senses` (70,761 have it) | Parsed file [verified] |
| Length 4–10 | `data/words.manifest.json` [verified] |
| Definition = first gloss clause (before `;`), capped at 280 chars | `scripts/enrich_wordnet.py` L69, `[:280]` [verified] |
| Proper nouns included (`aachen`, `aalborg`, `aalto` are the first entries); `build_wordnet_full` ≈L465 has no proper-noun filter | `words.json`, script [verified] |
| **No synonyms.** Synset members are parsed for proper-name detection only (nouns only) and never exported. The repo holds WordNet glosses (first clause only, in `definition`) but no synonym relations | `parse_noun_synset_meta` ≈L76–106 [verified]; research pass 2026-11-25 [verified] |
| **No 3-letter entries and no synonym or hypernym relations.** Entry fields are `word`, `definition`, `noun_senses` only. Core `Dictionary` min_size is 4 | `words.json` fields, `Dictionary` [verified] |
| **WordNet dict files are absent here.** `/tmp/wn/dict` contains only an empty `dbfiles/`; `data.noun`, `index.noun`, `data.verb` are missing | `ls`, `test -f` [verified] |
| `make data` needs `WN_DIR` and gates on `MIN_ENTRIES` 35000 | `Makefile` [verified] |
| Version drift: `ATTRIBUTION.md` says WordNet 3.0; the script docstring downloads `wn3.1.dict.tar.gz` | `data/ATTRIBUTION.md` L13 [verified] |
| Possible bug: WordNet `data.*` files store the word count in two-digit **hex**; the script uses `int(fields[3])` (decimal) | WordNet format, wninput(5WN) [INFERENCE]. Verify on real dict files. |

A thesaurus cannot be derived from `words.json`. Its 4–10 length range is also too narrow for a 15×15 grid (3–15), and it has no 3-letter words for fill (§5).

### 8.2 WordNet license

The notice in `data/ATTRIBUTION.md` (about lines 17–31) is the Princeton WordNet 3.0 license, a BSD-style permissive license. It was verified against the repo copy only; nothing was fetched online for this spec. As quoted: use, copy, modify, and distribute for any purpose without fee, provided the copyright notice and disclaimer appear on all copies. No warranty. Princeton's name may not be used to promote a distribution. The project owner describes the WordNet license as very permissive (stated 2026-11-26, not independently fetched online); the only obligations recorded are to keep the copyright notice and disclaimer on copies and not to use Princeton's name to promote a distribution. Show the notice in the About panel. The downloaded lexicon stores the notice beside the files (§8.7). WordNet is the thesaurus source only; it is not the fill-score list (§8.5). Generated clues use the Open English WordNet and Webster's 1913 rows inside CloudBytes v2, which carry the notices in §8.5. Keep both row sources. This product is not commercial, so OPTED's request to contact Project Gutenberg does not apply (§8.3).

### 8.3 Alternatives

License table. "Verified?" means checked at the source. The WordNet notice was checked against the repo copy only. The Crossword Nexus MIT license and the rejected-source terms were checked in the research pass of 2026-11-26.

| Source | Content | License | Verified? | Fit |
|--------|---------|---------|-----------|-----|
| Crossword Nexus collaborative word list (`xwordlist.dict`) | Scored fill word list, `WORD;score` | MIT, Copyright (c) 2021 Crossword-Nexus; notice must ship | Yes. SHA-256 `a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4`. 509,173 `A`–`Z` entries of length 3–15, counted 2026-11-27. Provenance is still crowdsourced by pull request | **Chosen score list** (§8.5) |
| Chris Jones crossword-wordlist | Crossword word list | No license; sources include NYT and WSJ/WaPo | Yes (research 2026-11-26) | Rejected for bundling |
| Peter Broda word lists | Crossword word lists | No published terms; author asks that lists not be sold | Yes (research 2026-11-26) | Rejected for bundling |
| Matt Abate word lists | Crossword word lists | CC BY-NC-SA 4.0 | Yes (research 2026-11-26) | Rejected for bundling: conflicts with MIT |
| Princeton WordNet 3.x | Synsets, synonyms, glosses | Very permissive (BSD-style); notice required | Repo copy of notice (`data/ATTRIBUTION.md`); owner-stated as very permissive 2026-11-26 | Good; thesaurus only (not fill). Reuses the existing pipeline. Synonyms need a fresh download (§8.4) |
| CloudBytes English Dictionary v2 (`dictionary.jsonl.gz`) | Definitions used as generated clues. 388,587 rows: 212,659 `oewn`, 175,928 `webster1913`. 224,946 distinct `word` strings. SHA-256 `688939ede847d453bdfa3579f77f359923723b6b76f18af4bb6ddafbe7759554` | Code MIT. `webster1913` rows are Webster's 1913 via Project Gutenberg and OPTED: public domain in the US, with OPTED's conditions (below). `oewn` rows are Open English WordNet 2025+, CC BY 4.0, plus the WordNet notice in `v2/LICENSE-DATA.md` | Yes, `v2/LICENSE-DATA.md` fetched 2026-11-27 | **Chosen definition source** for generated clues (§5.1, §8.5). `synset_id` is the v1 synonym link (runbook D-22) |
| Open English WordNet | Synonyms and glosses. The clue file above already contains its definitions | CC BY 4.0; the notice in `v2/LICENSE-DATA.md` must ship on copies | Yes, via that file (2026-11-27) | Definitions: used. Synonyms: rows that share `synset_id` (runbook D-22). §8.4 is not the v1 install path |
| Moby Thesaurus II | Large synonym lists; broad crossword-style coverage | Public domain `[INFERENCE]` | No | Strong breadth; `[INFERENCE]` plain text |
| SCOWL | Spelling lists by size | Permissive `[INFERENCE]`; cited in `docs/SPEC_SIGNATURE_INDEX.md` §10.4 | No | Spell-only tier; candidate for 3-letter fill `[INFERENCE]` |
| dwyl/english-words | Spelling list | MIT per `docs/SPEC_SIGNATURE_INDEX.md` §10.4 | No (not re-verified) | Spell-only tier |
| ENABLE | Fill word list; no definitions | Public domain-ish `[INFERENCE]`; `docs/SPEC_SIGNATURE_INDEX.md` §10.4 advises against it | No | Possible fill tier only after verification. Not bundled until then |
| Collins/SOWPODS-derived, crossword-scored lists | Fill-oriented, scored | Unclear or restrictive `[INFERENCE]`; §10.4 advises against YAWL/Scrabble lists | No | Do not bundle without written permission |
| Spread the Word | Crossword word list | CC BY-NC-SA 4.0 (secondary sources only) | No | Rejected for bundling |
| XWord Info lists | Crossword word lists | Terms prohibit distribution | Yes (research 2026-11-26) | Rejected for bundling |
| Wiktionary / Kaikki | Rich glosses, synonyms | CC BY-SA 4.0 (share-alike; per §10.4) | No | Share-alike may affect the app license. Avoid unless accepted |
| Datamuse API | Synonyms and word patterns; network only | Terms of service and rate limits not checked | No | Excluded from v1 (offline design, §2). Revisit only with Q14 |

Nothing has been bundled yet. Every `[INFERENCE]` license claim and every "No" in the table must be checked at its source before bundling. Grid template sources are not in this table; see §8.6.

OPTED's conditions on the Webster's 1913 rows, as quoted in CloudBytes `v2/LICENSE-DATA.md`: if the material is redistributed, the content stays in the public domain and is easily accessible as non-encoded plain text at no cost; acknowledge OPTED, Project Gutenberg, and the 1913 Webster's Unabridged Dictionary; contact Project Gutenberg before putting the material in a commercial product. Personal and research use has no further restriction stated there. The Open English WordNet rows require the CC BY 4.0 notice and the Princeton WordNet 3.1 notice in that same file to appear on all copies. The installer stores `LICENSE-DATA.md` next to `dictionary.jsonl.gz` (§8.7). The About panel (M6) carries both notices plus the Crossword Nexus MIT notice. "Project Gutenberg" stays out of the app name and out of promotion. An acknowledgement with a link is not use of that trademark.

### 8.4 Thesaurus build (proposed)

`scripts/build_thesaurus.py` parses synsets for all four POS. It exports `headword → [{rank, label, lemmas, gloss}]`, using single-token lowercase `a`–`z` lemmas, with sense rank from WordNet's `index.*` order. Output goes to `<app_data_dir>/lexicon/thesaurus.json` with a manifest (counts, sha256, source name, WordNet version), following `words.manifest.json`. The script is not the v1 install path (runbook D-22). Its output is not committed. Verify the hex word-count parsing on real files first. Size is unknown `[INFERENCE]`.

The repo cannot regenerate the thesaurus. It holds WordNet glosses (first clause only) but no synonym relations, and the WordNet dict files are absent (`WN_DIR`). The build must download WordNet again, and the synset export is the only source of synonyms.

### 8.5 Fill word list (Crossword Nexus)

Chosen by the user as the fill list for §5. Facts from the research pass of 2026-11-26:

| Fact | Detail | Status |
|------|--------|--------|
| Source | `github.com/Crossword-Nexus/collaborative-word-list`, file `xwordlist.dict` | Verified (research) |
| License | MIT, Copyright (c) 2021 Crossword-Nexus. The installer stores the MIT notice next to the downloaded list. The About panel (M6) shows it | Verified (research) |
| Format | `WORD;score` per line; no header; uppercase; digits allowed (for example `0AD;25`, `100;5`). Every visible line is scored; scores are visible 0–100 | Verified (research) |
| Size | 8,301,868 bytes | Verified (research) |
| Entry count | 509,173 lines that are `A`–`Z` and length 3–15. SHA-256 `a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4` | Counted 2026-11-27 |
| Provenance | Not stated upstream; entries are crowdsourced by pull request | `[UNVERIFIED]` |
| Definitions | CloudBytes v2 `dictionary.jsonl.gz`, SHA-256 `688939ede847d453bdfa3579f77f359923723b6b76f18af4bb6ddafbe7759554`. 388,587 rows (212,659 `oewn`, 175,928 `webster1913`), 224,946 distinct `word` strings | Counted 2026-11-27. License in §8.3 |
| Fill filter | Keep an `A`–`Z` entry of length 3–15 when the normalized string is a CloudBytes headword, or when it is a noun plural under §5.1. Score stays the Nexus score. 150,310 headword matches plus 51,210 plurals = 201,520, counted 2026-11-27, before the `ery` rows were removed on read (§5.1). | Counted 2026-11-27 |

Scores are the list's own values. They are not remeasured here. Fill success for the 201,520-word list is the 10×10 measurement in §5.1 and the 15×15 probe in §5.2. A concatenation with no row of its own is not given a clue by defining its pieces. `CRAFTVODKA` is not "craft" plus "vodka".

### 8.6 Grid templates

v1 does not ship a hand-drawn grid, an authored 15×15, or a third-party pattern library. Block patterns come from `core/src/template_gen.rs`.

Decided 2026-11-29, replacing the hand-drawn set recorded on 2026-11-26. Rejected-source terms below are as recorded then. They were not re-checked for this edit.

| Item | Decision |
|------|----------|
| Source | In-house generator only. Not drawn by hand |
| 10×10 | On-demand play patterns. 20 black squares (§5.1) |
| 15×15 | `GenParams::for_size(15, 15)` is 36..=40 black squares and at most 10 three-letter entries. A numbering fixture or the §5.2 probe may use one. It is not a bundled puzzle and not the on-demand size. The probe overrode the window to 45..=90 |
| Checks | 180° symmetry, every entry length ≥ 3, one connected component of open cells (V1–V5). The generator applies these. There is no separate hand-set validator |
| `texjer/xword` | Not a template source |
| Gecode grids | Gecode `examples/crossword.cpp` (Van Beek grids) may be used as test fixtures only. Its MIT license covers the code, not the grid data. Do not ship its grid data until its provenance is confirmed (§14, Q16) |

Rejected options:

| Source | Reason |
|--------|--------|
| `rrgeorge-pdcontributions/Crosswords-Patterns` | GPL-3.0. Not used unless the app is made GPL-3.0-compatible |
| Crossword Compiler built-in grids | Proprietary; no redistribution |
| NYT grids | Copyrighted |
| `dado3212/crossword-grid-builder` | No license; contains NYT data |
| ClueGrid | Rejected; reason not recorded |
| CrosswordGrids.com | Rejected; reason not recorded |
| Puzzle Digest | No redistribution grant |
| Words Up grid library | Terms unclear; ask before shipping |
| Wikimedia `British crossword.svg` | British style, not 15×15 American |

Copyright note `[INFERENCE]`, not legal advice: a bare black-square pattern is probably not copyrightable. The full puzzle (clues, fill, arrangement) can be.

#### Future enhancement: LLM template generator

Status: **deferred**. Not part of v1 or M5. Revisit only if the trigger below is met.

- **Idea:** a Haiku-class LLM proposes 15×15 grids as text. The template checks above accept or reject each one.
- **Current plan:** `template_gen.rs` builds every pattern (§5.1, §5.2). There is no hand-drawn set.
- **Reason deferred:** validity rate and grid quality are unmeasured. [UNVERIFIED] 1,000,000 random symmetric grids checked by the validator gave zero valid results, so an LLM loop would need measurement first.
- **Cost:** [INFERENCE] under $7 for 20 grids even at 0.5% validity. Based on pricing read from Anthropic's pricing page on 2026-11-26 [UNVERIFIED]; not confirmed in this repo.
- **Trigger to revisit:** the backtracker cannot supply enough valid patterns for a size it is asked to build.
- **Spike, if revisited:** 20 target grids, up to 200 attempts each, $10 cap, 2-hour cap. Pass: 20 valid grids within 400 attempts. Fail: otherwise, stopping at either cap [INFERENCE].
- **Output rule:** the app generates patterns with the backtracker. It never calls an LLM at runtime. A spike writes candidates only as a measurement artifact.

### 8.7 Lexicon install

Decided 2026-11-29. The git repo and the app binary do not contain a dictionary or a word list. `data/fixtures/` stays in the repo for tests. Installation downloads the lexicon into `<app_data_dir>/lexicon/` (macOS: `~/Library/Application Support/dev.crossword.desktop/lexicon/`). Play, including a new puzzle and the thesaurus, waits until every file below is present and its hash matches. A mismatch is deleted and downloaded again. The download is the only network use. After that the app is offline (§2, Q14).

| File | URL | Check |
|------|-----|-------|
| `xwordlist.dict` | `https://raw.githubusercontent.com/Crossword-Nexus/collaborative-word-list/main/xwordlist.dict` | SHA-256 `a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4` |
| `dictionary.jsonl.gz` | `https://raw.githubusercontent.com/CloudBytes-Academy/English-Dictionary-Open-Source/main/v2/dictionary.jsonl.gz` | SHA-256 `688939ede847d453bdfa3579f77f359923723b6b76f18af4bb6ddafbe7759554` |
| `LICENSE-DATA.md` | `https://raw.githubusercontent.com/CloudBytes-Academy/English-Dictionary-Open-Source/main/v2/LICENSE-DATA.md` | Stored beside the JSON Lines file. No hash pinned yet |
| Crossword Nexus MIT notice | `https://raw.githubusercontent.com/Crossword-Nexus/collaborative-word-list/main/LICENSE` | Stored beside `xwordlist.dict`. HTTP 200 on 2026-11-29. No hash pinned yet |
| WordNet dict files | Not downloaded. No URL is pinned (runbook D-9) | `lexicon::load` writes `thesaurus.json` from `dictionary.jsonl.gz` (runbook D-22). `build_thesaurus.py` is not run at install |

The fill list of 201,520 entries is derived on disk from those downloads (§5.1). It is a cache, not a second upstream file. Webster rows stay in `dictionary.jsonl.gz`.

## 9. Keyboard and Accessibility

### 9.1 Window

Decided 2026-11-29. The play window uses the regions in `docs/wireframe.html`. This section wins where that sample differs. The sample draws a 15×15 with 36 black squares, a weekday name, and placeholder clues and thesaurus rows. v1 play is the on-demand 10×10 (§5.1). Nothing in the repo renders this window yet.

The window is 1240×720, which fits a 13-inch laptop at 1440×900 with the menu bar and the Dock visible. The OS window title is `Crossword`. The page does not draw a title bar or traffic lights.

Toolbar, full width:

- The seed (`seed-1`), the grid size (`10×10` for the on-demand puzzle), and the elapsed time. These come from `UiState` (§7.4).
- Check, Reveal, and New puzzle. Check offers letter, word, and puzzle. Reveal offers letter and word. Reveal puzzle stays the confirmed menu action (§9.2). New puzzle confirms when any cell has a letter.

Main row, under the toolbar:

- Left: the grid, kept square and sized to the puzzle on screen.
- Right: the thesaurus, then the Across clues as a vertical scrolling list.

Thesaurus, top of the right column. The heading names the active entry (`18 Across` in the sample). Under it: the search box, a pattern line (length and the pattern from §7.4), and the chips Length, Pattern, and Hide used. Those are the three filters that default on (§6.3). Gloss matching is on and has no chip (runbook D-22). Only the result list scrolls. The sample query is `happy`.

Across fills the rest of the right column as a vertical list. Its heading stays put while that list scrolls. Down is a full-width band under both columns. Each Down clue is one row, and its text runs left to right across the band instead of down a narrow column. Odd rows carry a light stripe across the full width of the band, including the Copy button. The current clue replaces that stripe with the entry highlight, still across the full width. The band scrolls vertically through those rows. Choosing a clue moves the grid cursor and keeps the list's scroll position. Each clue has a Copy button that selects that entry, puts its text in the thesaurus search, and opens the panel.

The sample's pane sizes stay in the picture only: a 516px grid pane, 32px cells, a 258px thesaurus block, and a 156px Down band. The play window does not lock those numbers.

### 9.2 Key bindings

| Key | Action | Notes |
|-----|--------|-------|
| Arrow keys | Move one open cell; Left/Right set Across, Up/Down set Down | Blocked or edge: no move, direction still switches |
| Tab / Shift+Tab | Next / previous entry in clue order; cursor to its first empty cell | Wraps |
| Space | Toggle direction | Only if the cell belongs to both entries |
| A–Z | Type; advance within entry | Auto-advance per US-3 |
| Backspace | Clear cell if filled; else step back and clear | |
| Delete | Clear current cell, no move | |
| Enter (grid) | Open thesaurus; focus search | A query or focusing the search box also opens it |
| Enter, ↑, ↓ (thesaurus list) | Pick highlighted candidate; move highlight | |
| Esc | Close thesaurus or cancel a pending confirm. Never quits. | Same rule as `ui-web/src/input/keymap.ts` `escapeAction` |
| ⌘L / ⌘⇧L / ⌘⌥L | Check letter / word / puzzle | Proposed (Q12) |
| ⌘E / ⌘⇧E | Reveal letter / word | Proposed; reveal puzzle is menu-only with confirm |
| ⌘N / ⌘Q | New puzzle (confirm if unfinished) / quit | Native menu |

Grid keys are disabled while the search field has focus. `keyToAction` is pure and tested (§11).

### 9.3 ARIA and focus

- Grid `role="grid"`; cells `role="gridcell"` labelled like "Row 1, column 2, 1 down, letter B, unchecked". Blocks are labelled "Black square".
- One tab stop for the grid (roving `tabindex`); arrows handled by the app.
- Clues: two labelled `<section>`s, each with an `<ol>` of `<button>`s. The active clue has `aria-current="true"`.
- `role="status"` with `aria-live="polite"` for check, reveal, and solved messages.
- Marks are never color-only: wrong cells show a glyph and an "incorrect" label.
- Dialogs trap focus as in `ui-web/src/a11y.ts`. WCAG 2.1 AA contrast is the target `[INFERENCE: untested]`. Honor `prefers-reduced-motion`.

## 10. Persistence

| Item | Decision |
|------|----------|
| Progress | `<app_data_dir>/progress/<puzzle-id>.json` (macOS: `~/Library/Application Support/dev.crossword.desktop/`) `[INFERENCE: confirm Tauri 2 path API]` |
| Format | JSON, `schemaVersion` 1: `puzzleId`, `puzzleSha256`, `letters[]` and `marks[]` (row-major), `cursor`, `direction`, `helped`, `elapsedMs`, `completedAt` |
| Secrets | `letters` holds user and revealed letters only, never the unrevealed solution |
| Writes | Temp file in the same directory, then rename. Debounced 500 ms and on window close |
| Identity | Puzzle `id` plus sha256 of the puzzle file. Mismatch discards progress with a notice |
| Generator cursor | One integer: the seed of the grid now shown. "New puzzle" scans upward from it (§5.1) |
| Config (optional) | `~/.config/crossword/config.toml`, read in Rust, same style as anagram `config.rs`. Keys: `autoAdvance`, `defaultPuzzle` |
| Network | None |

## 11. Testing Strategy

| Layer | What | Command (planned) |
|-------|------|-------------------|
| Numbering | Golden grids (3×3, 5×5, 7×7, one generated 15×15 pattern): numbers, starts, entry lists | `cargo test -p xword-core --locked` |
| Validation | One invalid fixture per rule V1–V8 | same |
| Templates | Generator output passes 180° symmetry, minimum entry length 3, and connectivity (§8.6); one failing grid per check | TBD (command not set) |
| Pattern and thesaurus | `parse`, `matches`; length, pattern, exclude, limit, and ranking on `data/fixtures/thesaurus_mini.json` (about 30 headwords) | same |
| Reducer | Every §7.5 action by phase; navigation edges; auto-advance; check and reveal marks; completion | same |
| Fill (§5.1) | 10×10 with 20 black squares on the 201,520-word list; every entry has a clue; a timeout returns a partial fill; seeded 5×5 and 7×7 | same |
| Persistence | Round trip; hash mismatch discards; no temp file left after error | same |
| IPC leak | Seeded random actions; no `solution`/`answer` key; no unrevealed letter the user did not type or pick; check never sends an expected letter | `cargo test -p xword-desktop --locked` |
| Keymap and a11y | Pure `keyToAction` table (Esc, Enter in grid vs list, Tab wrap); `applyA11y` roles and labels | `npm --prefix ui-web run test` |
| Typecheck, build | | `npm --prefix ui-web run typecheck` and `run build` |
| GUI | Launch, type, check, reveal, resume, thesaurus pick | **TODO**: manual, not run here |

Fixtures: `data/fixtures/puzzles/` (3×3 format fixture; 5×5 and 7×7 test-only fixtures with blocks; one generated 15×15 pattern for numbering), `data/fixtures/invalid/` (one per rule), `data/fixtures/thesaurus_mini.json`. Playable puzzles are generated at runtime (§5.1). There is no `data/puzzles/` pack.

## 12. Milestones

| ID | Scope | Exit criteria |
|----|-------|---------------|
| M0 | Scaffold workspace, `core/`, `src-tauri/`, `ui-web/`; `.gitignore` for `target/`, `ui-web/node_modules/`, `ui-web/dist/`, `src-tauri/gen/` | `cargo test --workspace --locked` and `npm --prefix ui-web run test` pass with placeholder tests; `get_state` returns a fixture |
| M1 | Load and render | Fixtures load, including one generated 15×15 pattern; numbering golden tests pass; V1–V8 fixtures fail or warn as expected; grid and clues render from `UiState` |
| M2 | Navigation and input | §9 keys covered by reducer and keymap tests; IPC leak sweep passes |
| M3 | Check, reveal, completion, persistence | Marks tested per scope; completion per fixture; save and resume round trip; `helped` set on reveal |
| M4 | Thesaurus | Gloss index written by `lexicon::load` (runbook D-22); filter and ranking tests on the mini index; pick fits or rejects. `build_thesaurus.py --help` exits 0 and the script is not run at install |
| M5 | On-demand 10×10 generator (§5.1). No hand-drawn 15×15 set (§8.6). The §5.2 probe is not part of this milestone. The LLM template generator is deferred (§8.6) | 10×10, 20 black squares, the 201,520-word list, every entry has a clue under §5.1; seeded 5×5 and 7×7 fills; generated grids pass V1–V8 |
| M6 | Packaging | Runbook WP-15: `cargo tauri build --bundles app` produces `Crossword.app` (GUI check TODO). The `.app` contains no lexicon. First launch shows an install notice, downloads and hash-checks §8.7, then opens a generated puzzle. About shows the Crossword Nexus MIT notice and the CloudBytes `LICENSE-DATA.md` notices (OEWN / WordNet and Webster's 1913 / OPTED / Project Gutenberg) |
| M7 | Deferred, post-v1: 21×21 grids (NYT Sunday size) | Not in v1. 21×21 template, validation, fixture, and playable support; scheduled after M6 |

## 13. Risks

| ID | Risk | Mitigation |
|----|------|------------|
| R1 | Generation quality and time. A skip on the clock is not a proof that the grid has no fill. On demand that clock is 5 seconds (§5.1). The §5.2 probe solved 3 of 5 seeds in 60 seconds; seeds 1 and 5 returned `Timeout` | 10×10, 20 black squares, 5 seconds per seed. v1 has no authored 15×15 to fall back on. The 15×15 probe is not the v1 on-demand size, and its 45-square floor is denser than `GenParams::for_size(15, 15)` |
| R2 | Fill word list (Crossword Nexus, §8.5): entries are crowdsourced by pull request, provenance is not stated, and scores are the list's own. The `A`–`Z` length 3–15 count is 509,173 | Download the pinned file (§8.7). Derive the 201,520-entry cache locally. Store the MIT notice beside it. No unlicensed list is downloaded |
| R3 | Clue and thesaurus licensing. WordNet notice required. CloudBytes `oewn` rows are CC BY 4.0 and need the WordNet notice. Webster's 1913 rows stay in the download as plain JSONL. OPTED asks for a credit to OPTED, Project Gutenberg, and the 1913 Webster, and asks a commercial product to contact Project Gutenberg first (§8.3). Wiktionary is CC BY-SA. Moby is unverified | This product is not commercial, so no contact. Download `LICENSE-DATA.md` and the Nexus MIT notice (§8.7). About panel shows them. Avoid Wiktionary unless share-alike is accepted. Datamuse excluded (§8.3) |
| R4 | Puzzle validity (numbering, symmetry, unchecked letters) | Validator V1–V8 at load; `make validate-puzzles` |
| R5 | One headword has several `synset_id` groups (`happy`) | File order is the sense rank. The label is the part of speech. Gloss matches stay on (runbook D-22) |
| R6 | WordNet pipeline: possible hex word-count bug, `WN_DIR` absent here, version drift 3.0 vs 3.1 | Verify on real files; pin one version in the manifest |
| R7 | Tauri version and CLI edits. `cargo tauri` can rewrite `src-tauri/Cargo.toml` (anagram AGENTS §6); desktop MSRV 1.90 | Pin `Cargo.lock`; `--locked`; review diffs after any `cargo tauri` run |
| R8 | Scope creep (editor, rebus, daily, 21×21) | Non-goals (§2); open questions (§14). The 10×10 generator is in scope (§5.1) |
| R9 | Repo nesting. `/Users/vijay/git/personal` is a git repo with 184 status entries, 153 of them tracked files deleted in the working tree `[verified]`. Parent-level commands could sweep in `crossword/` | `git init` inside `crossword/` (Q7) before any commit; never commit or stage through the parent repo; stage paths explicitly |
| R10 | Binary size: anagram embeds about 15 MB twice | The lexicon is not in the binary (§8.7). Measure the install download instead |
| R11 | Clue quality. The generated clue is the first Open English WordNet sense, otherwise the first Webster line (§5.1). That sense can be the wrong familiar meaning (`BACON`, `TENOR`, `FOREGO`, `LED`), or a cross-reference (`PYE`, `OSAR`). A gloss can contain its answer (V8) | Do not place a string that has no clue. Mark noun plurals with the prefix `Plural. `. V8 warns on a clue that contains its answer. Do not delete the answer out of a gloss; that leaves an ungrammatical sentence |
| R12 | Template provenance: a grid set used without clear rights (for example Gecode grid data, or a rejected source in §8.6) | In-house templates only (§8.6). Gecode grid data stays test-only and unshipped until Q16 is answered |

## 14. Open Questions

1. **Grid sizes in v1?** **Resolved (2026-11-26):** the user chose the NYT grid sizes. 21×21 (NYT Sunday size) is deferred to M7 and is not in v1. 5×5 and 7×7 are test fixtures only. **Update (2026-11-27):** the on-demand generator uses 10×10 with 20 black squares (§5.1). **Update (2026-11-29):** `GenParams::for_size(15, 15)` is 36..=40 black squares. A fill probe at a 45-square floor is §5.2. That probe does not change the on-demand size. The play window is §9.1 (2026-11-29): the wireframe's regions, a toolbar, a wrapping Down band, and a grid sized to the 10×10. The authored 15×15 requirement is removed. v1 play is the on-demand 10×10. A 15×15 pattern is generated only for a numbering fixture or the §5.2 probe.
2. **Puzzle source for v1?** "Puzzle source" means where a puzzle's grid (block pattern and solution letters), answers, and clues come from. Options: (a) authored by hand as JSON files (§4.4); (b) imported from an existing format such as Across Lite `.puz`; (c) generated by the core fill solver (§5). **Update (2026-11-29):** (a) is not a v1 path. There is no bundled authored puzzle. (b) is still later. (c) is the only v1 source: on-demand 10×10 (§5.1), 20 black squares, the 201,520-word clued list, dictionary clues, seed scan. The desktop app does not call the solver yet.
3. **Thesaurus source?** **Resolved for v1 (2026-11-30):** the CloudBytes download in §8.7. `oewn` rows that share `synset_id` are synonyms. Glosses from the same rows match a typed meaning. `lexicon::load` writes `thesaurus.json`. WordNet 3.x remains the optional later export (`scripts/build_thesaurus.py`) and is not downloaded, because no URL or hash is pinned. Moby stays unverified.
4. **Rebus in v1?** Default: no. Schema reserves `rebus`; v2.
5. **Daily puzzle mode?** Default: no in v1. Later would be an offline date-indexed seed, not a bundled authored pack.
6. **Reuse anagram's data pipeline directly or copy?** Default: copy and extend the parsers; no cross-repo dependency.
7. **Git repo in `crossword/`?** **Resolved.** `https://github.com/inventum/crossword.git`. Spec commits are on `main`. The fill POC and the later spec edits are on branch `poc`. Never stage or commit through the parent repo (R9).
8. **Thesaurus candidates may include the puzzle's answer?** Default: yes; the thesaurus is a dictionary tool and the reducer does not special-case answers. Alternative: hide answers until the entry is checked.
9. **Auto-advance on by default?** Default: yes, configurable.
10. **Progress storage?** Default: JSON per puzzle in the Tauri app-data directory (§10).
11. **Share a core crate with anagram?** Default: no in v1; copy the patterns (§7.6).
12. **Check and reveal shortcuts?** Default: ⌘L / ⌘⇧L / ⌘⌥L check; ⌘E / ⌘⇧E reveal letter or word; reveal puzzle via menu with confirm.
13. **Clue source?** **Resolved (2026-11-27, narrowed 2026-11-29):** the CloudBytes definition (§5.1). There is no author-written clue. A noun plural with no row of its own uses the stem's definition prefixed with `Plural. `. A string with no clue is not placed. V8 warns on a clue that contains its answer.
14. **Network lookups allowed?** **Resolved (2026-11-29):** offline during play. Datamuse and similar APIs stay excluded (§8.3). The one download is the lexicon at install (§8.7). No puzzle store and no runtime lookup.
15. **Puzzle generation per session or pre-generated bundle?** **Resolved (2026-11-27, narrowed 2026-11-29):** on demand. Store the current seed and scan forward to the next solved fill (§5.1). A pre-generated bundle is not a path. An authored bundle is not a path either (Q2).
16. **Gecode grid provenance?** Open. Gecode `examples/crossword.cpp` grid data may be used as test fixtures only (§8.6). Default: not shipped until its provenance is confirmed.

---

*Unverified items are marked `[INFERENCE]`. The fill and template-generator POC on branch `poc` has been run (§5.1, §5.2). `GenParams::for_size(10, 10)` still uses 8..=40 black squares; the decided floor is 20. `GenParams::for_size(15, 15)` is 36..=40. v1 does not require an authored grid (§8.6). The lexicon is downloaded at install and is not in the binary (§8.7). The desktop app has not been built. The play window is §9.1. `docs/wireframe.html` is the region picture.*
