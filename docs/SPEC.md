# Crossword Desktop — Product & Technical Spec (Tauri 2)

**Status:** Draft v0.6 (2026-11-26) · **Platform:** macOS first · **Working name:** Crossword Desktop
**Reference repo (read-only):** `/Users/vijay/git/personal/anagram` (branch `main`, clean at research time)

**Legend:** `[verified]` = checked in a file or directory during research. `[INFERENCE]` = not verified; check before relying on it.

---

## 1. Overview

A desktop crossword app on Tauri 2 (Rust core, TypeScript UI). It plays NYT-style puzzles: black squares, numbered grid, Across/Down clues, arrow and Tab navigation, check and reveal, auto-advance, and a completion state. A **thesaurus panel** lets the player select an entry, type a meaning (for example `happy`), and get candidates filtered by the entry's length and filled letters (for example `_A_E`).

## 2. Goals and Non-Goals

| Goals (v1) | Non-goals (v1) |
|------------|----------------|
| Play bundled authored puzzles with NYT-style input | Multiplayer, accounts, sync, cloud save |
| Check and reveal at letter, word, and puzzle scope | Online puzzle store or any runtime network access |
| Completion detection; save and resume | Cryptic or variety formats; rebus (v2); import of `.puz` or other formats (later, Q2); 21×21 and larger grids (deferred, M7) |
| Thesaurus constrained by the selected entry | In-app puzzle editor (authoring is JSON plus a validator) |
| Keep anagram's rules: pure Rust core, DTO allow-list, dumb frontend | Guaranteed generator quality (M5 stretch) |

## 3. User Stories

| ID | Story | Acceptance |
|----|-------|------------|
| US-1 | Start or resume | Launch resumes the last unfinished puzzle; otherwise opens the first bundled one. "New puzzle" lists bundled puzzles. |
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
- Clue lists are sorted by number. Authored clue numbers must match derived numbers (V7), or loading fails.

### 4.3 Validation

| ID | Rule | Severity |
|----|------|----------|
| V1 | Rectangular; dimensions match; characters are `#` or `A`–`Z` | error |
| V2 | Every open cell is in both an Across and a Down entry (no unchecked letters) | error |
| V3 | Every entry has length ≥ 3 | error |
| V4 | 180° rotational symmetry (block at `(r,c)` ⇔ block at `(R-1-r, C-1-c)`) | error if generated; warn if authored |
| V5 | All open cells form one connected component | error |
| V6 | No duplicate answers (case-insensitive) | error |
| V7 | Every entry has a clue; authored numbers match derived numbers | error |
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

**Sizes:** 15×15 is the v1 playable target (NYT weekday standard, 180° symmetry). 5×5 and 7×7 are test fixtures only (fill and validation), not playable in v1. 3×3 is a format fixture. 21×21 (NYT Sunday size) is deferred to M7 and is not in v1 (Q1).

## 5. Grid Generation

- **v1 ships authored JSON puzzles only** (Q2). Import from `.puz` is a later option. The generator is M5, stretch (Q2).
- **Templates:** block patterns satisfying V1–V5, with 180° symmetry by default (odd sizes may have an open center). 15×15 templates are hand-curated: drawn in-house as text, with source and rules in §8.6. 5×5 and 7×7 are enumerated or random-searched.
- **Fill:** extract slots; index the fill word list (§5 Word list) by `(length, position, letter)` with candidates sorted by score; backtrack, choosing the slot with the fewest compatible candidates (MRV); forward-check so every crossing slot keeps ≥1 candidate; no duplicate answers. Seeded tie-breaks, a node budget per attempt with restarts, and an overall time budget (about 10 s for 15×15 as a starting point `[INFERENCE]`).
- **Failure:** return the best partial fill with a reason (`Timeout`, `Exhausted`, `NoTemplate`).
- **Quality score:** mean word score, penalties for low-score words and excess 3-letter entries, and a hard floor on minimum word score.
- **Output** is a fill only. Clues come from authors.
- **Clue suggestions (tooling only):** gloss-derived clue text may be offered to an author as a starting point. It is never final on its own. Any suggestion that contains its answer as a case-insensitive substring is dropped before display. This is stricter than V8, which checks whole words and applies to the final clue. WordNet glosses often contain the answer and read poorly as clues (R11).
- **Word list:** fill uses one list covering lengths 3–15, kept separate from the thesaurus data. Source: Crossword Nexus collaborative word list, file `xwordlist.dict` (MIT; §8.5). Keep only `A`–`Z` entries of length 3–15; drop entries containing digits or spaces. Use the list's score as a ranking input. Scores (0–100) are provided by the list and are not measured by this project. Fill quality is still unmeasured (R2). `data/words.json` is not a fill source (§8.1). WordNet is the thesaurus source only (§8.2, §8.4).

## 6. Thesaurus Interface

### 6.1 Input and context

- Free text, 1–60 characters: letters, spaces, hyphens, apostrophes. Trimmed and lowercased; internal spaces join with `_` for headword lookup. Debounce about 80 ms `[INFERENCE]`.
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
| Include loose gloss matches | off | Matches query tokens in glosses; ranked lowest |

### 6.4 Ranking (deterministic)

1. Synonyms of an exact headword match on the query.
2. WordNet sense rank (sense 1 beats later senses), with the sense label shown.
3. Word-list score, if present (descending).
4. Alphabetical.

### 6.5 Data source

Built offline into `data/thesaurus.json` (§8.4). Loaded once at startup as read-only data with no lock, like anagram's `Engine` (`src-tauri/src/session.rs`). Source choice: Q3.

### 6.6 Pick

`ThesaurusPick(word)` writes letters into the active entry as **user letters**: not checked, not revealed. It is allowed only when `len(word) == entry length` and the word matches the pattern. Otherwise the status is "doesn't fit" and nothing changes. Auto-advance and completion checks run afterward.

### 6.7 Query API (signatures only)

```rust
// core/src/thesaurus.rs
pub struct ThesaurusIndex { /* headword -> Vec<Sense>; Sense { rank: u16, label: String, lemmas: Vec<String>, gloss: String } */ }

impl ThesaurusIndex {
    pub fn from_embedded() -> anyhow::Result<Self>;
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
    src/fill/         M5 only
  src-tauri/          crate xword-desktop; path dependency on ../core
    src/main.rs, dto.rs, session.rs; tests/ipc_leak.rs
    tauri.conf.json, build.rs, capabilities/default.json
  ui-web/             Vite + TS: src/main.ts, ipc.ts, a11y.ts, render/, thesaurus/, input/keymap.ts
  data/               puzzles/ (authored JSON), thesaurus.json (generated), fill word list (Crossword Nexus `xwordlist.dict`, filtered to 3–15 letters, §8.5), fixtures/, ATTRIBUTION.md
  scripts/build_thesaurus.py
  docs/SPEC.md
```

The lexicon and thesaurus are embedded once, in `core/`. Anagram embeds `words.json` twice (`dictionary.rs`, `affix_hints.rs`), which its own docs list as an issue (`docs/architecture.md` §8 item 7).

### 7.3 State model

```
Session { state: PlayState, rng: StdRng, thesaurus: ThesaurusPanel }
PlayState { puzzle_id, letters: Vec<Option<char>>, marks: Vec<Mark>, cursor, direction, phase: Playing | Solved, helped: bool, elapsed_ms }
Mark = None | Wrong | Correct | Revealed
ThesaurusPanel { open: bool, query: String, results: Option<SearchResult>, status: Option<String> }
```

`helped` is set by any reveal and is never cleared for that puzzle.

### 7.4 IPC and visibility

Two commands, as in anagram §5: `get_state() -> UiState` (read-only, once at startup) and `dispatch(action: ActionDto) -> Result<UiState, String>` (sole mutation entry; locks the session, `reduce`, returns `UiState`). Thesaurus query and pick are dispatched actions, so results live in state and the reducer stays the only mutator. Cost: one dispatch per debounced keystroke.

| Field | Sent when | Notes |
|-------|-----------|-------|
| `cells[].letter` | Always | A letter the user typed or picked, or a revealed solution letter. Never an unrevealed solution letter. |
| `cells[].mark` | Always | `none`, `wrong`, `correct`, `revealed` |
| `clues[].text` | Always | Clues are not answers |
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

The notice in `data/ATTRIBUTION.md` (about lines 17–31) is the Princeton WordNet 3.0 license, a BSD-style permissive license. It was verified against the repo copy only; nothing was fetched online for this spec. As quoted: use, copy, modify, and distribute for any purpose without fee, provided the copyright notice and disclaimer appear on all copies. No warranty. Princeton's name may not be used to promote a distribution. The project owner describes the WordNet license as very permissive (stated 2026-11-26, not independently fetched online); the only obligations recorded are to keep the copyright notice and disclaimer on copies and not to use Princeton's name to promote a distribution. Ship the notice in the About panel and the repo. WordNet is the thesaurus source only; it is not the fill list (§8.5).

### 8.3 Alternatives

License table. "Verified?" means checked at the source. The WordNet notice was checked against the repo copy only. The Crossword Nexus MIT license and the rejected-source terms were checked in the research pass of 2026-11-26.

| Source | Content | License | Verified? | Fit |
|--------|---------|---------|-----------|-----|
| Crossword Nexus collaborative word list (`xwordlist.dict`) | Scored fill word list, `WORD;score` | MIT, Copyright (c) 2021 Crossword-Nexus; notice must ship | Yes (research 2026-11-26); entry count and provenance `[UNVERIFIED]` | **Chosen fill list** (§8.5) |
| Chris Jones crossword-wordlist | Crossword word list | No license; sources include NYT and WSJ/WaPo | Yes (research 2026-11-26) | Rejected for bundling |
| Peter Broda word lists | Crossword word lists | No published terms; author asks that lists not be sold | Yes (research 2026-11-26) | Rejected for bundling |
| Matt Abate word lists | Crossword word lists | CC BY-NC-SA 4.0 | Yes (research 2026-11-26) | Rejected for bundling: conflicts with MIT |
| Princeton WordNet 3.x | Synsets, synonyms, glosses | Very permissive (BSD-style); notice required | Repo copy of notice (`data/ATTRIBUTION.md`); owner-stated as very permissive 2026-11-26 | Good; thesaurus only (not fill). Reuses the existing pipeline. Synonyms need a fresh download (§8.4) |
| Open English WordNet | WordNet successor; synonyms, glosses | CC BY 4.0; attribution required `[INFERENCE]` | No | Good; new parser (`[INFERENCE]` LMF XML) |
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

### 8.4 Thesaurus build (proposed)

`scripts/build_thesaurus.py` parses synsets for all four POS. It exports `headword → [{rank, label, lemmas, gloss}]`, using single-token lowercase `a`–`z` lemmas, with sense rank from WordNet's `index.*` order. Output goes to `data/thesaurus.json` with a manifest (counts, sha256, source name, WordNet version), following `words.manifest.json`. Verify the hex word-count parsing on real files first. Size is unknown `[INFERENCE]`.

The repo cannot regenerate the thesaurus. It holds WordNet glosses (first clause only) but no synonym relations, and the WordNet dict files are absent (`WN_DIR`). The build must download WordNet again, and the synset export is the only source of synonyms.

### 8.5 Fill word list (Crossword Nexus)

Chosen by the user as the fill list for §5. Facts from the research pass of 2026-11-26:

| Fact | Detail | Status |
|------|--------|--------|
| Source | `github.com/Crossword-Nexus/collaborative-word-list`, file `xwordlist.dict` | Verified (research) |
| License | MIT, Copyright (c) 2021 Crossword-Nexus. The MIT notice ships with the bundled list in `data/ATTRIBUTION.md` and the About panel (M6) | Verified (research) |
| Format | `WORD;score` per line; no header; uppercase; digits allowed (for example `0AD;25`, `100;5`). Every visible line is scored; scores are visible 0–100 | Verified (research) |
| Size | 8,301,868 bytes | Verified (research) |
| Entry count | README CI says more than 425,000; a secondary source says about 568k | `[UNVERIFIED]` |
| Provenance | Not stated upstream; entries are crowdsourced by pull request | `[UNVERIFIED]` |
| Fill filter | Keep only `A`–`Z`, length 3–15. Drop entries with digits or spaces. Use the score as a ranking input | Spec decision |

Scores are the list's own values. They are not measured by this project. Fill quality is unmeasured (R2).

### 8.6 Grid templates (15×15)

Accepted source, decided 2026-11-26. License terms below are as recorded in that decision. They were not re-checked at source for this section.

| Item | Decision |
|------|----------|
| Source | In-house. Drawn by hand, not taken from a third party |
| Format | Plain text file, one grid per block. `#` = black square, `.` = white square |
| Target | 10 to 20 grids at 15×15, 180° rotational symmetry |
| Validator | Small project script with no third-party dependency. Checks each grid for 180° symmetry, every across and down entry of length ≥ 3, and connectivity (all white cells reachable). Separate from the puzzle validator (§4.3) |
| Generated grids | `texjer/xword` (MIT) may be a candidate generator for M5 (§12). Its output is generated, not hand-curated, so it never replaces the hand-drawn set |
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

- **Idea:** a Haiku-class LLM proposes 15×15 grids in the text format above. The §8.6 validator checks each one, and its coordinate-level errors go back to the model in a loop. The output is a top-half text grid.
- **Current plan (unchanged):** in-house hand-drawn grids, with `texjer/xword` (MIT) as the M5 candidate generator.
- **Reason deferred:** validity rate and grid quality are unmeasured. [UNVERIFIED] 1,000,000 random symmetric grids checked by the validator gave zero valid results, so an LLM loop would need measurement first.
- **Cost:** [INFERENCE] under $7 for 20 grids even at 0.5% validity. Based on pricing read from Anthropic's pricing page on 2026-11-26 [UNVERIFIED]; not confirmed in this repo.
- **Trigger to revisit:** `texjer/xword` plus the hand-drawn set cannot supply enough valid grids, or fill quality needs more variety.
- **Spike, if revisited:** 20 target grids, up to 200 attempts each, $10 cap, 2-hour cap. Pass: 20 valid grids within 400 attempts. Fail: otherwise, stopping at either cap [INFERENCE].
- **Output rule:** any generated grid must pass the §8.6 template validator and be committed as text. The app never calls an LLM at runtime.

## 9. Keyboard and Accessibility

### 9.1 Key bindings

| Key | Action | Notes |
|-----|--------|-------|
| Arrow keys | Move one open cell; Left/Right set Across, Up/Down set Down | Blocked or edge: no move, direction still switches |
| Tab / Shift+Tab | Next / previous entry in clue order; cursor to its first empty cell | Wraps |
| Space | Toggle direction | Only if the cell belongs to both entries |
| A–Z | Type; advance within entry | Auto-advance per US-3 |
| Backspace | Clear cell if filled; else step back and clear | |
| Delete | Clear current cell, no move | |
| Enter (grid) | Open thesaurus; focus search | |
| Enter, ↑, ↓ (thesaurus list) | Pick highlighted candidate; move highlight | |
| Esc | Close thesaurus or cancel a pending confirm. Never quits. | Same rule as `ui-web/src/input/keymap.ts` `escapeAction` |
| ⌘L / ⌘⇧L / ⌘⌥L | Check letter / word / puzzle | Proposed (Q12) |
| ⌘E / ⌘⇧E | Reveal letter / word | Proposed; reveal puzzle is menu-only with confirm |
| ⌘N / ⌘Q | New puzzle (confirm if unfinished) / quit | Native menu |

Grid keys are disabled while the search field has focus. `keyToAction` is pure and tested (§11).

### 9.2 ARIA and focus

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
| Config (optional) | `~/.config/crossword/config.toml`, read in Rust, same style as anagram `config.rs`. Keys: `autoAdvance`, `defaultPuzzle` |
| Network | None |

## 11. Testing Strategy

| Layer | What | Command (planned) |
|-------|------|-------------------|
| Numbering | Golden grids (3×3, 5×5, 7×7, one 15×15 v1-size grid): numbers, starts, entry lists | `cargo test -p xword-core --locked` |
| Validation | One invalid fixture per rule V1–V8 | same |
| Templates | Template validator checks (§8.6) on the in-house set; one failing grid per check | TBD (command not set) |
| Pattern and thesaurus | `parse`, `matches`; length, pattern, exclude, limit, and ranking on `data/fixtures/thesaurus_mini.json` (about 30 headwords) | same |
| Reducer | Every §7.5 action by phase; navigation edges; auto-advance; check and reveal marks; completion | same |
| Fill (M5) | Seeded 5×5 and 7×7 solve; timeouts return partial fills | same |
| Persistence | Round trip; hash mismatch discards; no temp file left after error | same |
| IPC leak | Seeded random actions; no `solution`/`answer` key; no unrevealed letter the user did not type or pick; check never sends an expected letter | `cargo test -p xword-desktop --locked` |
| Keymap and a11y | Pure `keyToAction` table (Esc, Enter in grid vs list, Tab wrap); `applyA11y` roles and labels | `npm --prefix ui-web run test` |
| Typecheck, build | | `npm --prefix ui-web run typecheck` and `run build` |
| GUI | Launch, type, check, reveal, resume, thesaurus pick | **TODO**: manual, not run here |

Fixtures: `data/fixtures/puzzles/` (3×3 format fixture; 5×5 and 7×7 test-only fixtures with blocks; one 15×15 v1-size fixture, source per §8.6), `data/fixtures/invalid/` (one per rule), `data/fixtures/thesaurus_mini.json`. The playable 15×15 puzzles live in `data/puzzles/` (§7.2).

## 12. Milestones

| ID | Scope | Exit criteria |
|----|-------|---------------|
| M0 | Scaffold workspace, `core/`, `src-tauri/`, `ui-web/`; `.gitignore` for `target/`, `ui-web/node_modules/`, `ui-web/dist/`, `src-tauri/gen/` | `cargo test --workspace --locked` and `npm --prefix ui-web run test` pass with placeholder tests; `get_state` returns a fixture |
| M1 | Load and render | Fixtures load, including the 15×15 v1-size fixture; numbering golden tests pass; V1–V8 fixtures fail or warn as expected; grid and clues render from `UiState` |
| M2 | Navigation and input | §9 keys covered by reducer and keymap tests; IPC leak sweep passes |
| M3 | Check, reveal, completion, persistence | Marks tested per scope; completion per fixture; save and resume round trip; `helped` set on reveal |
| M4 | Thesaurus | `build_thesaurus.py` output plus manifest; filter and ranking tests on mini index; pick fits or rejects; index size recorded |
| M5 | Generator (optional); may use `texjer/xword` for candidate 15×15 grids (§8.6). LLM template generator is deferred, not in M5 (§8.6 future enhancement) | Seeded 5×5 and 7×7 fills within budget; 15×15 timing recorded; generated grids pass the template validator (§8.6) |
| M6 | Packaging | `cargo tauri build --bundles app` produces `.app` (GUI check TODO); About shows WordNet and Crossword Nexus MIT notices |
| M7 | Deferred, post-v1: 21×21 grids (NYT Sunday size) | Not in v1. 21×21 template, validation, fixture, and playable support; scheduled after M6 |

## 13. Risks

| ID | Risk | Mitigation |
|----|------|------------|
| R1 | Generation quality and time | Authored puzzles for v1; generator is stretch with measured budgets |
| R2 | Fill word list (Crossword Nexus, §8.5): entries are crowdsourced by pull request, provenance is not stated, entry count is unverified, and scores are the list's own and not measured here | Filter to `A`–`Z`, length 3–15, no digits or spaces (§5). Measure word quality and fill success on 5×5, 7×7, and 15×15 before M5 is accepted. Ship the MIT notice. No unlicensed lists bundled |
| R3 | Thesaurus licensing: WordNet very permissive, notice only; OEWN CC BY 4.0 attribution; Wiktionary CC BY-SA share-alike may affect the app license; Moby unverified | WordNet 3.x with notice for v1; verify OEWN and Moby first; avoid Wiktionary unless share-alike is accepted; Datamuse excluded (§8.3) |
| R4 | Puzzle validity (numbering, symmetry, unchecked letters) | Validator V1–V8 at load; `make validate-puzzles` |
| R5 | WordNet sense noise (`happy` has several senses) | Sense ranking and labels; gloss matches off by default |
| R6 | WordNet pipeline: possible hex word-count bug, `WN_DIR` absent here, version drift 3.0 vs 3.1 | Verify on real files; pin one version in the manifest |
| R7 | Tauri version and CLI edits. `cargo tauri` can rewrite `src-tauri/Cargo.toml` (anagram AGENTS §6); desktop MSRV 1.90 | Pin `Cargo.lock`; `--locked`; review diffs after any `cargo tauri` run |
| R8 | Scope creep (editor, rebus, daily, generator) | Non-goals (§2); open questions (§14) |
| R9 | Repo nesting. `/Users/vijay/git/personal` is a git repo with 184 status entries, 153 of them tracked files deleted in the working tree `[verified]`. Parent-level commands could sweep in `crossword/` | `git init` inside `crossword/` (Q7) before any commit; never commit or stage through the parent repo; stage paths explicitly |
| R10 | Binary size: anagram embeds about 15 MB twice | Embed once in `core/`; measure; move the thesaurus to a resource if needed |
| R11 | Clue quality and answer leaks. WordNet glosses often contain the answer and read poorly as clues (§4.3 V8; `ipc_leak.rs`) | Authors write clues (Q13). Gloss suggestions are tooling only, with answer-substring filtering (§5); V8 checks final clues |
| R12 | Template provenance: a grid set used without clear rights (for example Gecode grid data, or a rejected source in §8.6) | In-house templates only (§8.6). Gecode grid data stays test-only and unshipped until Q16 is answered |

## 14. Open Questions

1. **Grid sizes in v1?** **Resolved (2026-11-26):** the user chose the NYT grid sizes. v1 playable target is 15×15 (NYT weekday standard, 180° rotational symmetry). 5×5 and 7×7 are test fixtures only. 21×21 (NYT Sunday size) is deferred to M7 and is not in v1.
2. **Puzzle source for v1?** **Resolved (2026-11-26) by the user's acceptance of defaults.** "Puzzle source" means where a puzzle's grid (block pattern and solution letters), answers, and clues come from. Options: (a) authored by hand as JSON files (§4.4); (b) imported from an existing format such as Across Lite `.puz`; (c) generated by the core fill solver (§5). **Decision: v1 = (a) only.** (b) is a later option. (c) is the optional M5 stretch goal.
3. **Thesaurus source?** Default: WordNet 3.x synsets via a new export (§8.4). Open English WordNet is the license-clarity alternative. Moby only after license verification. WordNet license is very permissive per owner, so OEWN is no longer needed for licensing reasons; it remains an optional synonym-quality alternative.
4. **Rebus in v1?** Default: no. Schema reserves `rebus`; v2.
5. **Daily puzzle mode?** Default: no in v1. Later: offline, date-indexed pick from the bundled pack.
6. **Reuse anagram's data pipeline directly or copy?** Default: copy and extend the parsers; no cross-repo dependency.
7. **Git repo in `crossword/`?** Default: `git init` inside `crossword/` on branch `main`, no remote until you create one. Run it before any commit. Never stage or commit through the parent repo (R9).
8. **Thesaurus candidates may include the puzzle's answer?** Default: yes; the thesaurus is a dictionary tool and the reducer does not special-case answers. Alternative: hide answers until the entry is checked.
9. **Auto-advance on by default?** Default: yes, configurable.
10. **Progress storage?** Default: JSON per puzzle in the Tauri app-data directory (§10).
11. **Share a core crate with anagram?** Default: no in v1; copy the patterns (§7.6).
12. **Check and reveal shortcuts?** Default: ⌘L / ⌘⇧L / ⌘⌥L check; ⌘E / ⌘⇧E reveal letter or word; reveal puzzle via menu with confirm.
13. **Clue source for authored puzzles?** Default: author-written. Gloss suggestions are tooling only, with answer-substring filtering (§5) and the V8 check on the final clue.
14. **Network lookups allowed?** Default: offline only. Datamuse and similar APIs are excluded from v1 (§8.3). This matches the non-goal in §2.
15. **Puzzle generation per session or pre-generated bundle?** Default: pre-generated and bundled with the app (§5). Per-session generation depends on M5 and measured fill quality of the Crossword Nexus list (§8.5, R2).
16. **Gecode grid provenance?** Open. Gecode `examples/crossword.cpp` grid data may be used as test fixtures only (§8.6). Default: not shipped until its provenance is confirmed.

---

*Unverified items are marked `[INFERENCE]`. Nothing in this spec has been built or run.*
