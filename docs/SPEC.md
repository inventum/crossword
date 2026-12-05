# Crossword

A Mac app for American-style crosswords. macOS first. The puzzles are generated, not written by hand.

Items marked `[INFERENCE]` were not checked against a file. Check them before relying on them.

## 1. Overview

You get a 10×10 grid with black squares, numbers, and Across and Down clues. Arrow keys and Tab move through the grid. You can check or reveal a letter, a word, or the whole puzzle, and the app notices when the grid is done. A thesaurus offers words that fit the entry you are on: the right length, and the letters you have already filled, as in `_A_E`.

## 2. Goals and non-goals

| In v1 | Not in v1 |
|---|---|
| Play a generated 10×10 in which every entry has a clue (§5.1). No hand-written grid and no puzzle pack | Multiplayer, accounts, sync, or cloud save |
| Check and reveal a letter, a word, or the puzzle | A puzzle store, or any network use after the first launch. The word list is downloaded once (§8.7), then the app stays offline |
| Notice when the puzzle is solved, and save so you can resume | Cryptics, variety puzzles, rebus (v2), `.puz` import (later, Q2), and 21×21 grids (later, M7) |
| A thesaurus limited to the selected entry | A puzzle editor |
| The rules live in Rust. The screen only shows what the core sends | Clues written to New York Times standard. A generated clue is a dictionary line (§5.1) |

## 3. What you can do

| | What happens | How you can tell it worked |
|---|---|---|
| US-1 | Start or resume | Launch opens the unfinished puzzle. If there isn't one, it builds a puzzle from the saved seed, or from seed 1 (§5.1). New puzzle moves on to the next seed that solves. |
| US-2 | Move around | Click a square or use the arrow keys. The active entry and its clue are highlighted. |
| US-3 | Type | A letter fills the square and the cursor moves to the next empty square in the entry. When the entry is full, the cursor moves to the next entry. That auto-advance is on unless you turn it off. |
| US-4 | Check | Check a letter, a word, or the puzzle. A wrong square gets a mark and a label, not a color by itself. |
| US-5 | Reveal | Reveal a letter, a word, or the puzzle. Revealed squares are marked, and the puzzle is recorded as solved with help. |
| US-6 | Finish | When every open square matches the solution, the status says Solved and the timer stops. |
| US-7 | Thesaurus | Enter in the grid opens the panel for the active entry. Picking a word fills the entry when the word fits (§6.6). |

## 4. Puzzle model

### 4.1 Grid and cells

The grid is a rectangle, `rows` by `cols`. v1 play is square. A cell is either open, holding one answer letter, or a black square. Rebus entries are a v2 idea; the file format reserves a field for them (§4.4). Positions are zero-based `(row, col)`, counted across each row first.

### 4.2 Numbering

The numbering follows the usual American rules.

- An entry is a straight run of open squares, at least 3 long (V3).
- A square starts an Across entry when it is open, the square to its left is black or off the grid, and the square to its right is open. Down is the same, using the squares above and below.
- Numbers are assigned in reading order to every square that starts an Across or a Down entry. One number can start both.
- Clue lists are sorted by number. If a puzzle file's numbers don't match the numbers derived from the grid, the file does not load (V7).

### 4.3 Validation

| ID | Rule | If it fails |
|---|---|---|
| V1 | The grid is rectangular, the size matches, and every character is `#` or `A`–`Z` | Error |
| V2 | Every open square is in both an Across entry and a Down entry. No unchecked letters | Error |
| V3 | Every entry is at least 3 letters | Error |
| V4 | The black squares have 180° symmetry: a block at `(r, c)` means a block at `(R-1-r, C-1-c)` | Error |
| V5 | The open squares are all connected | Error |
| V6 | No answer is repeated, ignoring case | Error |
| V7 | Every entry has a clue, and file numbers match the derived numbers | Error |
| V8 | A clue does not contain its own answer as a whole word | Warning. Dictionary glosses sometimes do. `src-tauri/tests/ipc_leak.rs` reports that as a finding |

### 4.4 Puzzle file

JSON, `schemaVersion` 1. `#` would be a black square in other grids; in this example every square is a letter. `rebus` is empty in v1.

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

In that grid, 1 starts both Across and Down, 2 and 3 start Down, and 4 and 5 start Across. Every open square is checked both ways, so V2 passes.

v1 play is the generated 10×10 (§5.1). There is no hand-written puzzle and no bundled 15×15. A 15×15 block pattern is generated only when a numbering test or the §5.2 probe needs one. The 5×5 and 7×7 grids are fill and validation fixtures, not puzzles you play. The 3×3 is a format fixture. A 21×21 Sunday-size grid waits for M7 (Q1).

## 5. Grid generation

v1 has one puzzle source: the fill solver (§5.1). The JSON file in §4.4 is how fixtures and saved puzzles are stored. Importing `.puz` is later (Q2).

Block patterns satisfy V1–V5, including 180° symmetry. An odd-sized grid may have an open center square. Every pattern is generated (§8.6). Nothing is drawn by hand. `GenParams::for_size` in `core/src/template_gen.rs` uses 20 to 40 black squares for a 10×10, with at most 10 three-letter entries. The search prefers a white cell (`WHITE_FIRST_PERCENT` is 82), so a 10×10 stops at 20 black squares. A 15×15 default is 36 to 40 black squares, 16.0% to 17.8% of 225, and the same three-letter cap. The §5.2 probe used 45 to 90 instead.

Fill works like this. Slots are grouped by length, then by the letters already placed, and candidates are tried in score order. The search fills the slot with the fewest remaining words first. One look-ahead drops a letter when a short crossing can no longer use it. Answers are not repeated. Each step into the search counts as one node. Tied scores break by a seed. After 20,000 nodes the grid is cleared and the tie-break changes. A larger budget does not make a step cheaper. It only postpones that restart. On-demand play allows 5 seconds per seed (§5.1). The §5.2 probe allowed 60. The search edits its candidate sets in place. A full consistency pass was slower per node and is not used. The notes are in `docs/fill-search-speed.md`. Extra threads try other seeds. They do not split one search.

If a seed fails, the solver returns the best partial fill and a reason: `Timeout`, `Exhausted`, or `NoTemplate`. `Timeout` means time ran out, not that the grid is impossible. Only `Exhausted` means the search finished the tree.

The quality score is the average word score, with penalties for low-score words and for too many 3-letter entries, plus a hard floor on the lowest word score.

Each placed word gets its dictionary clue (§5.1). A string with no clue under those rules is not placed.

Scores come from the Crossword Nexus list `xwordlist.dict` (MIT, §8.5). The app keeps `A`–`Z` entries of length 3–15 and drops digits and spaces. Scores are the list's own, from 0 to 100. Definitions come from CloudBytes v2, not from `data/words.json` (§8.1, §8.5). A fill may use a Nexus entry that CloudBytes defines, or a plural of a noun CloudBytes defines (§5.1). The thesaurus is built separately (§8.4).

### 5.1 On-demand generation

The generator walks seeds until it has a filled grid. A word CloudBytes defines uses that definition as its clue. A plural of a defined noun, when the plural has no row of its own, uses the noun's definition with `Plural. ` in front. Anything else with no definition is not placed.

| | Rule |
|---|---|
| Grid | 10×10, with black squares. Across and Down are different words. A solid word square is a different puzzle and is not a target. |
| Black squares | 20 of 100, the floor. The cap is 40. Because the search tries white first, it stops at 20. A window of 16 to 24 averages about 16, not 20. |
| Spelling | Uppercase, then drop anything that is not `A`–`Z`. `Li Po` matches `LIPO`. `Tex.` matches `TEX`. |
| What may be placed | A Nexus `A`–`Z` entry of length 3–15 whose normalized form is a CloudBytes headword, or a plural of a noun CloudBytes defines. The plural test stops at the first hit: length at least 5 and ending `IES` becomes `Y`; else length at least 5 and ending `ES` drops `ES`; else length at least 4, ending `S` but not `SS`, drops `S`. The stem must be tagged `noun`. A stem that is also a verb still counts, so `FILMS` comes from `FILM` and `ANSWERS` from `ANSWER`. 150,310 strings match a headword (102,302 exact, 48,008 only after normalization). 51,210 noun plurals are added. The fill list is 201,520 words. |
| Clue text | A headword uses the first Open English WordNet definition, otherwise the first definition that remains. A plural with no row of its own uses the stem's clue prefixed with `Plural. `, space included. The line is not rewritten beyond that. A cross-reference still counts, as in `PYE` to "See 2d Pie (b)." The first sense can be the unfamiliar one: `BACON` is Roger Bacon, `TENOR` is an instrument range, `FOREGO` is "be earlier in time", `APRICOT` is the tree, and `LED` is the diode. Headwords that are already plural, such as `BABIES` and `BOXES`, keep their own definition and do not get the prefix. |
| Left out | A compound CloudBytes does not define, such as `LARGEPRINTCLUES` or `CRAFTVODKA`. The glosses of the pieces are not stitched into a clue. A verb-only or adjective-only inflection, such as `ABDUCTS`, `AAHS`, `SLYS`, `ABLES`, or `LINEARISES`. An inflection whose stem has no part of speech. Of 57,475 inflections with no row, 57,335 were tagged: 43,750 noun, 7,470 noun and verb, 5,087 verb only, 915 adjective only, and 113 other. `RNAS` stays because `RNA` is a noun. Two `ery` rows are dropped when `dictionary.jsonl.gz` is read. They are Webster's `fry` with the leading F missing ("A dish of anything fried."). The downloaded file is not rewritten. `ERY` is not a headword, so it is neither a fill answer nor a thesaurus lemma. Words that only begin with those letters, such as `ERYNGO` and `ERYTHEMA`, stay. |
| Same puzzle twice | One seed names the puzzle. The same seed, word list, and solver rebuild the same pattern and the same fill. |
| Where you are | The app stores the seed of the grid on screen (§10). |
| Next puzzle | From that seed, try the following seeds in order and show the first one that solves. |
| Skip | A seed that hits the time limit is skipped. That covers an unfinished search, not a proof that no fill exists. |
| Budget | 5 seconds per seed, and 20,000 nodes per attempt. |
| Several seeds at once | Up to 5 solvers may run, one seed each. One fill is one search and is not split across threads. The grid shown is the lowest seed that solves. A later seed that finishes first waits until every earlier seed has failed. |

Checked 2026-11-27 on 40 seeds at 10×10: a window of 8 to 40 averaged 9.65 black squares (range 8–16); a window of 16 to 24 averaged 16.05 (range 16–18); a floor of 20 with a cap of 40 averaged 20.00, and every seed had 20.

The same day, seeds 1–50 were timed on the full Nexus list (SHA-256 `a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4`) with the old 8-to-40 black-square window and at most 10 three-letter entries. One solver finished 23 of 50. Times ran from 0.002 to 4.86 seconds, median 0.08. The average wait for the next solution was about 6.5 seconds. The longest gap was seeds 1–5, about 25 seconds, then seed 6. Next was seeds 44–47, about 20 seconds. Every timeout was still in the first half of its grid. Grids with 30 or more entries solved 21 of 22 times. Grids with 26 or fewer solved 0 of 15. Grids with 28 entries solved 2 of 13. Five solvers on an 8-core machine finished the same 50 seeds in 40.9 seconds of wall clock, against 169 seconds one at a time, and 21 of 50 solved. Seeds 22 and 50 solved alone (3.15 and 4.86 seconds) and timed out in the pool. The first finished grid was seed 6, at 6.3 seconds.

On the clued subset that day, 150,310 Nexus entries that CloudBytes defines, with unlisted inflections removed: 10×10, 20 black squares, 5 seconds, 20,000 nodes, seeds 1–8. Five solved (2, 3, 4, 6, 7). Seeds 1, 5, and 8 hit the clock. `AAHS`, `RNAS`, and `SLYS` were absent.

After noun plurals were kept, the list was 201,520 entries. Same 10×10 setup, seeds 1–8: seven solved (2 through 8). Seed 1 hit the clock. `FILMS` is kept. `AAHS`, `SLYS`, `ABDUCTS`, and `ABLES` stay out.

### 5.2 15×15 probe

This is not a size the app offers, and it is not the test that finishes M5. The run called `generate_template` and `fill` on the 201,520-word clued list. The harness sits outside this repo. Profiles, and the consistency pass that was dropped, are in `docs/fill-search-speed.md`.

The code default for 15×15 is 36 to 40 black squares. This probe used 45 to 90 instead (a 20% floor and a 40% cap), at most 10 three-letter entries, 20,000 nodes, and 60 seconds. White-first search stopped at the floor. Seeds 1–4 had 45 black squares. Seed 5 had 46. The mean was 45.2 of 225 (20.1%). Each pattern finished in under 0.15 seconds.

Before the in-place search, the same five seeds at 60 seconds solved 2 of 5: seed 2 in 10.92 seconds, seed 3 in 1.13. Seeds 1, 4, and 5 timed out at 43/60, 57/60, and 28/56 squares placed.

After that change:

| Seed | Black | Slots | Status | Placed | Time | Attempts |
|---:|---:|---:|---|---:|---:|---:|
| 1 | 45 | 60 | Timeout | 47/60 | 60 s | 46 |
| 2 | 45 | 66 | Solved | 66/66 | 6.20 s | 6 |
| 3 | 45 | 64 | Solved | 64/64 | 0.31 s | 1 |
| 4 | 45 | 60 | Solved | 60/60 | 4.26 s | 4 |
| 5 | 46 | 56 | Timeout | 34/56 | 60 s | 41 |

Three of five solved. The search ran at about 14,000 to 18,000 nodes per second, and about 40,000 on seed 3, which finished in one attempt of 12,374 nodes. Seeds 1 and 5 returned `Timeout`: no fill, and no proof there is none. None of these runs returned `Exhausted`.

36 to 40 black squares is more open than this 45-square floor, and that default window was not the one timed here. Fewer black squares mean longer entries and more crossings, so a fill is harder. On the unfiltered 10×10 run, grids with 26 or fewer entries solved 0 of 15, and grids with 30 or more solved 21 of 22. Those grids sat near the old 8-black floor, so that split is about entry shape, not a sweep of how dense the black squares were.

Published density, read 2026-11-29 and not re-measured on these grids: a weekday New York Times 15×15 is more open. Margaret Farrar's ceiling was one sixth of the grid. A Wolfram note states that as fewer than 38 black squares. Will Shortz's construction sheet says that old 16% cap is no longer strict. A Times cryptic 15×15 is on the order of 30% black, with answers of at least 4 letters and about half the letters checked. That pattern fails V2 and is out of scope (§2). Sources: Raymond Simon, ACES, 2021-05-06; Wolfram Demonstrations, Crossword Grid Maker; Shortz's rules as posted at barelybad.com; cruci2.com; Wikipedia, "Cryptic crossword".

## 6. Thesaurus

### 6.1 What you type

The query is free text, up to 400 characters: letters, spaces, hyphens, and apostrophes. It is trimmed and lowercased. Internal spaces become `_` for a headword lookup. A pause of about 80 ms is assumed before the query runs `[INFERENCE]`. A clue copied from the list uses the same limit.

Opening the panel, or focusing the search box, starts a query. Results are not sent until the panel is open.

The context is the active entry. The core builds the pattern from the letters on screen: one character per square, a letter if you filled it, `_` if you didn't. The screen does not build that pattern itself.

### 6.2 What comes back

At most 50 candidates. Each has a `word`, an optional part-of-speech label, and a `source` of `synonym` or `gloss`, plus whether the list was cut off and how many matches there were before the cut.

### 6.3 Filters

| Filter | Default | Notes |
|---|---|---|
| Length equals the entry | On | Turn it off to see other lengths |
| Pattern matches the letters you filled | On | Empty squares are wildcards |
| Hide words already used in other entries | On | Avoids a repeated answer (V6). The entry you are filling is not hidden |
| Letters `a`–`z` only | Always | Multi-word and hyphenated headwords are dropped |
| Loose gloss matches | On | A match on the words of a definition ranks last. There is no chip for this filter |

### 6.4 Order

The order does not change between runs.

1. Synonyms of a headword that matches the query exactly.
2. Sense order in the file. The first sense of a headword is rank 1, and the part of speech is shown. WordNet's own index order is not available in v1.
3. Word-list score, highest first, when there is one.
4. Alphabetical.

### 6.5 Where the words come from

On startup, `lexicon::load` writes `thesaurus.json` under the app's lexicon folder from `dictionary.jsonl.gz`. Open English WordNet rows that share a `synset_id` are one sense, and the lemmas are the synonyms. A noun plural with no dictionary row is added to the sense whose gloss is the stem's clue. If no sense has that gloss, one is appended, containing the stem and the plural. A query that starts with `Plural.` ignores that prefix when it matches gloss words, so a copied plural clue still finds the stem. The index is loaded once and then only read. `scripts/build_thesaurus.py` is not part of this path (§8.4). Tests use `data/fixtures/thesaurus_mini.json` (§11). `thesaurus.json` is not committed.

### 6.6 Picking a word

Picking a word writes it into the active entry as letters you typed. They are not checked and not revealed. The pick is allowed only when the word is the same length as the entry and matches the pattern. Otherwise the status says the word doesn't fit, and nothing changes. Auto-advance and the completion check run afterward.

### 6.7 Query API

```rust
// core/src/thesaurus.rs
pub struct ThesaurusIndex { /* headword -> Vec<Sense>; Sense { rank, label, lemmas, gloss } */ }

impl ThesaurusIndex {
    pub fn from_path(path: &Path) -> anyhow::Result<Self>;
    pub fn from_json_str(json: &str) -> anyhow::Result<Self>;
    pub fn search(&self, query: &str, filter: &CandidateFilter, limit: usize) -> SearchResult;
}

pub struct Pattern { /* one Option<char> per cell */ }
impl Pattern {
    pub fn parse(s: &str) -> Result<Pattern, PatternError>;   // "_A_E"; '_' or '.' is blank
    pub fn from_cells(cells: &[Option<char>]) -> Pattern;
    pub fn matches(&self, word: &str) -> bool;
}

pub struct CandidateFilter {
    pub length: Option<u8>,
    pub pattern: Option<Pattern>,
    pub exclude: std::collections::HashSet<String>,
    pub include_gloss_matches: bool,
}
```

## 7. Architecture

### 7.1 Stack

| | Choice |
|---|---|
| Shell | Tauri 2.12.7, `tauri-build` 2.7.6, `tauri-plugin-dialog` 2.8.4 |
| Rust | The desktop crate asks for 1.90. The core crate asks for 1.75 |
| Screen | Vite and TypeScript: `typescript` ^7.0.2, `vite` ^8.3.8, `@tauri-apps/api` ^2.12.5 |
| Core types | No serde derives on the game types. Puzzle files and saved progress use their own structs |
| Hidden answers | The screen receives an allow-list. A solution letter appears only after it is revealed (§7.4) |
| Changes | One reducer: `Session::dispatch` calls `reduce` |
| Game rules in TypeScript | None |

### 7.2 Layout

The screen calls `get_state` and `dispatch`. The Tauri shell holds the session. The core, `xword-core`, owns the grid, the play state, the thesaurus, and `reduce`. It does not depend on Tauri.

```
core/            grid, puzzle, play, fill, thesaurus, persistence
src-tauri/       session, IPC, menu, first-launch download
ui-web/          grid, clues, thesaurus, keys
data/fixtures/   tests only. No word list (§8.7)
scripts/         build_thesaurus.py, not used at install
docs/            this spec, the runbook, the wireframe, fill notes
```

The word list is not in the binary and not in git. The first launch downloads it (§8.7). The earlier anagram app embedded its word list twice. This app does not do that.

### 7.3 State

`PlayState` holds the puzzle id, the letters on screen, a mark per square, the cursor, the direction, whether you are playing or solved, whether you used a reveal, and the elapsed time. A mark is none, wrong, correct, or revealed. Any reveal sets `helped`, and that flag stays for the puzzle.

The thesaurus panel holds whether it is open, the query, the results, and a status line.

### 7.4 What crosses to the screen

Two commands. `get_state` reads. `dispatch` is the only way to change anything: it locks the session, runs `reduce`, and returns the new screen state. While the app is still downloading, the page asks for state every 500 ms. That poll stops once play starts. A thesaurus query or pick is a dispatched action, so the reducer stays the only place state changes. A query costs one dispatch per pause in typing.

| Field | When it is sent | What it may contain |
|---|---|---|
| `cells[].letter` | Playing or solved | A letter you typed or picked, or a revealed solution letter. Never an unrevealed solution letter. While installing, `cells` and `clues` are empty |
| `cells[].mark` | Always | `none`, `wrong`, `correct`, or `revealed` |
| `clues[].text` | Playing or solved | Clues are not answers. Empty while installing |
| `seed`, `rows`, `cols`, `elapsedMs` | Always | The toolbar (§9.1). `elapsedMs` is the play clock |
| Thesaurus label, length, and pattern | Always | The active entry, built by the core (§6.1) |
| Any answer string | Never | No `solution`, `answer`, or `word` field on the state object |
| Thesaurus results | Panel open | May include an answer that is still in the grid (Q8) |

Check sends a mark, not the expected letter. Reveal marks the square and writes the solution letter into the letters you can see, so the screen state needs no extra field.

### 7.5 Actions

| Action | When | Effect |
|---|---|---|
| `NewPuzzle` | Any time | Loads a puzzle. Restores saved progress when the hash matches (§10) |
| Move, next or previous entry, toggle direction, set cursor | Playing | Keys in §9, and clicks |
| Type, backspace, delete | Playing | Editing |
| Check letter, word, or puzzle | Playing | Marks squares wrong or correct |
| Reveal letter, word, or puzzle | Playing | Marks squares revealed and sets `helped` |
| Thesaurus open, close, query, pick, or set a filter | Playing | §6 |

Completion is checked after every letter and every reveal. Actions are tagged JSON in camelCase. A non-letter is rejected.

### 7.6 What was copied, and what was not

The shape follows the anagram app: a small allow-list to the screen, a mutex around the session, a poisoned lock reported as an internal error, two commands, a startup dialog, a leak test, a strict TypeScript setup on port 1420, and a pure key map. The patterns were copied. v1 does not share a crate with that app (Q11).

Do not copy its embedded word list, its text-interface panic where a minimum size exceeds a maximum, or its habit of quitting on Esc. Ignore `src-tauri/gen/` in git. `data/words.json` is a pipeline example only: it has no 3-letter words and no synonyms, so it is neither the fill list nor the thesaurus (§8.1).

## 8. Data and licensing

The notices that have to travel with the downloads are also in [ATTRIBUTION.md](../ATTRIBUTION.md).

### 8.1 Why the old word file is not used

Anagram's `data/words.json` has 86,587 entries, lengths 4–10, a definition cut at the first semicolon and at 280 characters, and proper nouns included. It has no synonyms and no 3-letter words. A thesaurus cannot be built from it, and it is too narrow for a grid that needs lengths 3–15.

The WordNet dictionary files are not in this repo. `make data-thesaurus` needs `WN_DIR`. An older notice says WordNet 3.0 while a script comment points at 3.1. WordNet stores a word count in two hex digits, and a parser that reads those digits as decimal may be wrong `[INFERENCE]`. Check that on real files before trusting the script.

### 8.2 WordNet license

Princeton WordNet's notice is a short permissive license. You may use, copy, modify, and distribute the data without a fee, provided the copyright notice and the disclaimer stay on every copy. There is no warranty. Princeton's name may not be used to promote a distribution. The thesaurus may use WordNet. The fill scores do not (§8.5). Generated clues use the Open English WordNet and Webster's 1913 rows inside CloudBytes v2, and both stay. This app is not a commercial product, so OPTED's request to contact Project Gutenberg first does not apply (§8.3). The About panel shows the notice. The download stores it beside the files (§8.7).

### 8.3 Sources that were considered

"Checked" means the license was read at the source. Anything marked `[INFERENCE]`, and any row that was not checked, has to be read at the source before it is shipped. Grid patterns are not in this table (§8.6).

| Source | What it is | License | Fit |
|---|---|---|---|
| Crossword Nexus `xwordlist.dict` | Scored fill list, `WORD;score` | MIT, copyright 2021 Crossword-Nexus. The notice has to ship. SHA-256 `a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4`. 509,173 `A`–`Z` entries of length 3–15, counted 2026-11-27. The list is crowdsourced and its provenance is not stated | **The score list** (§8.5) |
| Chris Jones crossword-wordlist | Crossword word list | No license. Sources include the Times and the Journal | Rejected |
| Peter Broda word lists | Crossword word lists | No published terms. The author asks that the lists not be sold | Rejected |
| Matt Abate word lists | Crossword word lists | CC BY-NC-SA 4.0 | Rejected. The non-commercial term fights an MIT app |
| Princeton WordNet 3.x | Synsets, synonyms, glosses | Permissive, notice required | Thesaurus only, and not the v1 install path (§8.4) |
| CloudBytes English Dictionary v2 | Clues. 388,587 rows: 212,659 Open English WordNet, 175,928 Webster 1913. 224,946 distinct strings. SHA-256 `688939ede847d453bdfa3579f77f359923723b6b76f18af4bb6ddafbe7759554` | Their code is MIT. Webster rows are public domain in the US, with OPTED's conditions below. WordNet rows are CC BY 4.0 plus the WordNet notice | **The definitions** (§5.1, §8.5) |
| Open English WordNet | The definitions are already in the file above | CC BY 4.0. The notice in `LICENSE-DATA.md` has to ship | Used, including synonyms that share a `synset_id` |
| Moby Thesaurus II | A large synonym list | Public domain `[INFERENCE]` | Not checked. Not used |
| SCOWL | Spelling lists | Permissive `[INFERENCE]` | Not checked. Not used |
| dwyl/english-words | A spelling list | MIT, not re-checked | Not used |
| ENABLE | A fill list, no definitions | Treated cautiously `[INFERENCE]` | Not used until someone checks it |
| Collins or Scrabble-derived lists | Scored fill lists | Unclear or restrictive `[INFERENCE]` | Do not ship without written permission |
| Spread the Word | A crossword list | CC BY-NC-SA 4.0 | Rejected |
| XWord Info | Crossword lists | Distribution is prohibited | Rejected |
| Wiktionary / Kaikki | Glosses and synonyms | CC BY-SA 4.0 | Share-alike could force the app's license. Avoid unless that is accepted |
| Datamuse | An online lookup | Terms not checked | Out. Play is offline (§2, Q14) |

OPTED's conditions on the Webster's 1913 rows, as quoted by CloudBytes: if you redistribute the material, the content stays in the public domain and easy to read as plain text at no cost; credit OPTED, Project Gutenberg, and the 1913 Webster's Unabridged Dictionary; contact Project Gutenberg before putting it in a commercial product. Personal and research use has no further restriction stated there. The Open English WordNet rows need the CC BY 4.0 notice and the Princeton WordNet 3.1 notice on every copy. The installer stores `LICENSE-DATA.md` next to the dictionary (§8.7). About shows that file and the Crossword Nexus MIT notice. The name Project Gutenberg is not part of the app name and is not used to promote it. A credit with a link is not that kind of use.

### 8.4 Optional WordNet export

`scripts/build_thesaurus.py` can read WordNet and write `thesaurus.json` as headword, sense rank, part of speech, lemmas, and gloss. Single-token `a`–`z` lemmas only. It is not how v1 installs the thesaurus. Its output is not committed. Check the hex word-count parse on real files first. The size of that export is unknown `[INFERENCE]`.

This repo cannot rebuild that file today. The WordNet dictionary files are absent. A rebuild would have to download them, and that export would be the only source of those synonyms. v1 does not do this (§8.7).

### 8.5 Fill word list

The fill list is Crossword Nexus `xwordlist.dict`.

| | |
|---|---|
| Source | `github.com/Crossword-Nexus/collaborative-word-list`, file `xwordlist.dict` |
| License | MIT, copyright 2021 Crossword-Nexus. The installer stores the notice next to the list. About shows it |
| Format | `WORD;score` per line, no header, uppercase. Digits are allowed, as in `0AD;25`. Scores run from 0 to 100 |
| Size | 8,301,868 bytes. 509,173 lines are `A`–`Z` and length 3–15. SHA-256 `a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4` |
| Provenance | Not stated upstream. Entries arrive by pull request |
| Definitions | CloudBytes v2, SHA-256 `688939ede847d453bdfa3579f77f359923723b6b76f18af4bb6ddafbe7759554`. 388,587 rows, 224,946 distinct strings (§8.3) |
| What is kept | An `A`–`Z` entry of length 3–15 that is a CloudBytes headword, or a noun plural under §5.1. The Nexus score stays. 150,310 headword matches plus 51,210 plurals is 201,520, counted before the `ery` rows are dropped on read |

The scores are the list's own. They were not remeasured. How well that 201,520-word list fills a grid is §5.1 and §5.2. A compound with no row of its own does not get a clue made out of its pieces. `CRAFTVODKA` is not "craft" plus "vodka".

### 8.6 Grid templates

v1 does not ship a hand-drawn grid, a hand-written 15×15, or a third-party pattern library. Patterns come from `core/src/template_gen.rs`.

| | Decision |
|---|---|
| Source | The generator in this repo |
| 10×10 | The puzzles you play. 20 black squares (§5.1) |
| 15×15 | The default is 36 to 40 black squares and at most 10 three-letter entries. A numbering fixture or the §5.2 probe may use one. It is not a puzzle the app offers. The probe used 45 to 90 |
| Checks | Symmetry, entries of at least 3, and one connected group of open squares (V1–V5). The generator applies these |
| `texjer/xword` | Not used |
| Gecode | `examples/crossword.cpp` may be a test fixture only. Its MIT license covers the code, not the grid data. Do not ship that data until its provenance is confirmed (Q16) |

These pattern libraries were rejected: `rrgeorge-pdcontributions/Crosswords-Patterns` (GPL-3.0, unless the app itself becomes GPL-compatible), Crossword Compiler's built-in grids (proprietary), New York Times grids (copyrighted), `dado3212/crossword-grid-builder` (no license, and it contains Times data), ClueGrid and CrosswordGrids.com (rejected, reason not written down), Puzzle Digest (no redistribution grant), Words Up (terms unclear), and the Wikimedia British crossword diagram (British style, not a 15×15 American grid).

A note, not legal advice `[INFERENCE]`: a bare pattern of black squares is probably not copyrightable. The whole puzzle, clues and fill included, can be.

An LLM that proposes grids is deferred. It is not part of v1. The current generator already builds every pattern. An unmeasured claim says a million random symmetric grids produced none that passed the validator, so a model loop would need a measurement first. A rough cost, not confirmed here, was under $7 for 20 grids even at a 0.5% success rate `[INFERENCE]`. Revisit only if the backtracker cannot supply enough valid patterns for a size it is asked to build. If that spike happens: 20 target grids, up to 200 attempts each, a $10 cap, and a 2-hour cap. Pass means 20 valid grids within 400 attempts. The app itself never calls a model. A spike would write candidates only as a measurement.

### 8.7 First launch

The git repo and the app do not contain a dictionary or a word list. `data/fixtures/` stays in the repo for tests. The first launch downloads the lexicon into `~/Library/Application Support/dev.crossword.desktop/lexicon/` on macOS. Play, including a new puzzle and the thesaurus, waits until every file below is present and its hash matches. A mismatch is deleted and downloaded again. That download is the only network use. After it, the app is offline (§2, Q14).

| File | Where it comes from | Check |
|---|---|---|
| `xwordlist.dict` | Crossword Nexus, `main/xwordlist.dict` | SHA-256 `a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4` |
| `dictionary.jsonl.gz` | CloudBytes v2 | SHA-256 `688939ede847d453bdfa3579f77f359923723b6b76f18af4bb6ddafbe7759554` |
| `LICENSE-DATA.md` | CloudBytes v2 | Stored beside the dictionary. No hash pinned |
| Nexus `LICENSE` | Crossword Nexus | Stored beside the word list. No hash pinned |
| WordNet dictionary files | Not downloaded | `lexicon::load` builds `thesaurus.json` from the CloudBytes file. `build_thesaurus.py` does not run at install |

The 201,520-word fill list is derived on disk from those downloads (§5.1). It is a cache, not a second file from the network. The Webster rows stay in the dictionary file.

## 9. Keyboard and the window

### 9.1 Window

The regions follow `docs/wireframe.html`. Where the picture and this section disagree, this section wins. The picture shows a 15×15 with placeholder clues. Play is the generated 10×10 (§5.1).

The window is 1240×720, which fits a 13-inch laptop at 1440×900 with the menu bar and the Dock visible. The title is Crossword. The page does not draw its own title bar.

The toolbar shows the seed (`seed-1`), the size (`10×10`), and the elapsed time, all from the screen state (§7.4). Check offers letter, word, and puzzle. Reveal offers letter and word. Reveal Puzzle stays on the menu and asks first (§9.2). New puzzle asks first when any square has a letter.

Under the toolbar, the grid is on the left, kept square and sized to the puzzle. On the right, the thesaurus sits above the Across clues. Down is a full-width band underneath both columns.

The thesaurus heading names the active entry. Under it are the search box, the length and pattern (§7.4), and three chips that start on: Length, Pattern, and Hide used (§6.3). Gloss matching is on and has no chip. Only the result list scrolls.

Across is a vertical list. Its heading stays put while the list scrolls. Each Down clue is one row, and the text runs across the band. Odd rows have a light stripe, including the Copy button. The current clue replaces that stripe with the entry highlight, still across the full width. Choosing a clue moves the cursor and does not jump the list's scroll position. Copy selects that entry, puts the clue in the thesaurus search, and opens the panel.

The picture's pixel sizes, a 516px grid and a 156px Down band among them, are only a sketch. The window does not lock those numbers.

### 9.2 Keys

| Key | What it does | Notes |
|---|---|---|
| Arrows | Move one open square. Left and Right set Across. Up and Down set Down | At a block or the edge, the cursor stays and the direction still changes |
| Tab / Shift+Tab | Next or previous entry, cursor on its first empty square | Wraps |
| Space | Swap direction | Only when the square belongs to both entries |
| A–Z | Type, then advance inside the entry | US-3 |
| Backspace | Clear the square if it has a letter. Otherwise step back and clear | |
| Delete | Clear the square. Don't move | |
| Enter in the grid | Open the thesaurus and focus the search | Focusing the search box also opens it |
| Enter, Up, Down in the list | Pick the highlighted word, or move the highlight | |
| Esc | Close the thesaurus, or cancel a confirm dialog. Never quits | |
| ⌘L / ⌘⇧L / ⌘⌥L | Check letter, word, or puzzle | Q12 |
| ⌘E / ⌘⇧E | Reveal letter or word | Reveal Puzzle is the menu, and it asks first |
| ⌘N / ⌘Q | New puzzle, asking first if you have started. Quit | The system menu |

Grid keys do nothing while the search field is focused.

### 9.3 Accessibility

The grid is a `grid`, and each square is a `gridcell` with a label such as "Row 1, column 2, 1 down, letter B, unchecked". A black square is labelled "Black square". The grid is one tab stop. Arrow keys are handled by the app.

Clues sit in two labelled sections, each a list of buttons. The active clue has `aria-current="true"`. Check, reveal, and solved messages use a polite live region. A wrong square has a mark and the word "incorrect", not a color alone. Dialogs trap focus. WCAG 2.1 AA contrast is the target and has not been measured `[INFERENCE]`. Honor `prefers-reduced-motion`.

## 10. Saving

| | |
|---|---|
| Progress | One JSON file per puzzle under the app support folder, `progress/<puzzle-id>.json`. On macOS that folder is `~/Library/Application Support/dev.crossword.desktop/` `[INFERENCE]` on the exact Tauri path |
| What is stored | `schemaVersion` 1, the puzzle id, a sha256 of the puzzle, letters and marks in row order, the cursor, the direction, `helped`, the elapsed time, and when it was finished |
| What is not stored | An unrevealed solution letter. `letters` holds what you typed and what was revealed |
| How it is written | A temp file in the same directory, then a rename. Debounced by 500 ms, and again when the window closes |
| When it is discarded | If the puzzle id or the hash does not match, the old progress is dropped and a notice is shown |
| The seed | One integer, the grid now on screen. New puzzle scans upward from it (§5.1) |
| Optional config | `~/.config/crossword/config.toml`, read in Rust. Keys: `autoAdvance`, `defaultPuzzle` |
| Network | None after the first launch |

## 11. Tests

| What | Command |
|---|---|
| Numbering on the 3×3, 5×5, 7×7, and one generated 15×15 pattern | `cargo test -p xword-core --locked` |
| One bad fixture per rule V1–V8 | same |
| Generator output passes symmetry, minimum length, and connectivity (§8.6) | Not pinned to a command yet |
| Pattern and thesaurus filters on `data/fixtures/thesaurus_mini.json`, about 30 headwords | `cargo test -p xword-core --locked` |
| Every action in §7.5, including navigation, auto-advance, marks, and completion | same |
| A 10×10 with 20 black squares on the 201,520-word list, a clue on every entry, a timeout that returns a partial fill, and seeded 5×5 and 7×7 fills | same |
| Save and load, a hash mismatch that discards progress, and no temp file left after an error | same |
| Random actions that never send `solution` or `answer`, never send an unrevealed letter, and never send the expected letter from a check | `cargo test -p xword-desktop --locked` |
| The key table and the accessibility labels | `npm --prefix ui-web run test` |
| Types and the UI build | `npm --prefix ui-web run typecheck` and `run build` |
| Launch, type, check, reveal, resume, and pick a thesaurus word by hand | Not run as an automated test |

Fixtures live in `data/fixtures/puzzles/`, `data/fixtures/invalid/`, and `data/fixtures/thesaurus_mini.json`. Puzzles you play are generated at runtime (§5.1). There is no `data/puzzles/` pack.

## 12. Milestones

| | Done when |
|---|---|
| M0 Scaffold | `cargo test --workspace --locked` and `npm --prefix ui-web run test` pass, and `get_state` returns a fixture |
| M1 Load and render | Fixtures load, numbering tests pass, V1–V8 fail or warn as specified, and the grid and clues render from screen state |
| M2 Input | The §9 keys are covered by reducer and keymap tests, and the leak sweep passes |
| M3 Check, reveal, finish, save | Marks are tested per scope, completion is tested, save and resume round-trip, and a reveal sets `helped` |
| M4 Thesaurus | The gloss index is written by `lexicon::load`. Filter and ranking tests pass on the mini index. A pick fits or is rejected. `build_thesaurus.py --help` exits 0, and install does not run the script |
| M5 Generator | A 10×10 with 20 black squares on the 201,520-word list, a clue on every entry, seeded 5×5 and 7×7 fills, and generated grids that pass V1–V8. The §5.2 probe and the model idea in §8.6 are not part of this |
| M6 Package | `cargo tauri build --bundles app` produces `Crossword.app` with no lexicon inside. The first launch shows a notice, downloads and checks §8.7, then opens a generated puzzle. About shows the Nexus MIT notice and the CloudBytes notices |
| M7 Later | 21×21 grids. Not in v1 |

## 13. Risks

| | Risk | What we do about it |
|---|---|---|
| R1 | A skip on the clock is not a proof that the grid has no fill. On demand, that clock is 5 seconds (§5.1). The 15×15 probe solved 3 of 5 seeds in 60 seconds | Stay on 10×10, 20 black squares, 5 seconds. There is no hand-written 15×15 to fall back on. The probe's 45-square floor is denser than the 15×15 default |
| R2 | The Nexus list is crowdsourced, its provenance is unstated, and the scores are its own. 509,173 entries are `A`–`Z` and length 3–15 | Download the pinned file (§8.7). Build the 201,520-word cache locally. Store the MIT notice beside it. Do not download an unlicensed list |
| R3 | WordNet's notice has to ship. Open English WordNet is CC BY 4.0. Webster's 1913 rows need the OPTED credit, and a commercial product is asked to contact Project Gutenberg first. Wiktionary is share-alike. Moby is unchecked | This app is not commercial. Download `LICENSE-DATA.md` and the Nexus notice (§8.7) and show them in About. Leave Wiktionary and Datamuse out (§8.3) |
| R4 | A grid can break numbering, symmetry, or the unchecked-letter rule | Validate V1–V8 on load. `make validate-puzzles` |
| R5 | One headword has several senses, as `happy` does | File order is the sense rank. The label is the part of speech. Gloss matches stay on |
| R6 | The WordNet script may misread a hex count, the dictionary files are absent, and 3.0 and 3.1 have been mixed up | Check real files and pin one version |
| R7 | `cargo tauri` can rewrite `src-tauri/Cargo.toml`. The desktop crate needs Rust 1.90 | Keep `Cargo.lock`, build with `--locked`, and read the diff after a Tauri command |
| R8 | An editor, rebus, a daily puzzle, or 21×21 slips into v1 | Non-goals (§2) and the open questions (§14). The 10×10 generator is in scope (§5.1) |
| R9 | The parent directory `/Users/vijay/git/personal` is its own git repo. Commands run there can sweep this project in | This project is its own repo. Do not stage or commit through the parent |
| R10 | Anagram embedded about 15 MB of word list twice | This lexicon is not in the binary (§8.7). Measure the download instead |
| R11 | The first dictionary sense can be the unfamiliar one (`BACON`, `TENOR`, `FOREGO`, `LED`) or a cross-reference (`PYE`). A gloss can contain its answer (V8) | Do not place a string that has no clue. Mark noun plurals with `Plural. `. Warn on V8. Do not delete the answer out of a gloss. That leaves a broken sentence |
| R12 | A grid set used without clear rights, including Gecode's sample grids | Generate patterns here (§8.6). Gecode's grid data stays in tests until Q16 is answered |

## 14. Open questions

1. **Which sizes does v1 play?** 10×10, with 20 black squares (§5.1). 5×5 and 7×7 are fixtures. 15×15 is a numbering fixture or the §5.2 probe, not a size the app offers. 21×21 waits for M7. The window is §9.1.
2. **Where does a puzzle come from?** From the fill solver only (§5.1): 20 black squares, the 201,520-word clued list, dictionary clues, and a scan of seeds. There is no bundled hand-written puzzle. `.puz` import is still later.
3. **Where does the thesaurus come from?** From the CloudBytes download (§8.7). Rows that share a `synset_id` are synonyms. Gloss text matches a meaning you type. `lexicon::load` writes `thesaurus.json`. The WordNet script is a later option and is not downloaded, because no URL or hash is pinned. Moby is still unchecked.
4. **Rebus in v1?** No. The file reserves `rebus`. That is v2.
5. **A daily puzzle?** No in v1. Later, if ever, it would be an offline seed chosen from the date, not a bundled pack.
6. **Share anagram's data pipeline?** No. Copy and extend the parsers. No cross-repo dependency.
7. **Where is the git repo?** `https://github.com/inventum/crossword.git`, on `main`. Do not stage or commit through the parent directory (R9).
8. **May the thesaurus show an answer that is still in the grid?** Yes. It is a dictionary, and the reducer does not special-case answers. Hiding those answers until a check is the alternative, not the rule.
9. **Does auto-advance start on?** Yes, and it can be turned off.
10. **Where is progress stored?** One JSON file per puzzle in the app support folder (§10).
11. **Share a core crate with anagram?** No in v1 (§7.6).
12. **Check and reveal shortcuts?** ⌘L, ⌘⇧L, and ⌘⌥L check. ⌘E and ⌘⇧E reveal a letter or a word. Reveal Puzzle is the menu, and it asks first.
13. **Who writes the clues?** CloudBytes (§5.1). Nobody writes a clue by hand. A noun plural with no row of its own uses the stem's definition prefixed with `Plural. `. A string with no clue is not placed. V8 warns when a clue contains its answer.
14. **Is the network allowed during play?** No. The lexicon download at first launch is the only network use (§8.7). Datamuse and a puzzle store stay out.
15. **Generate during play, or ship a bundle of puzzles?** During play. Store the current seed and scan forward (§5.1). A pre-built bundle is not a path.
16. **Where do the Gecode sample grids come from?** Still open. They may be test fixtures only (§8.6). They are not shipped until that is confirmed.
