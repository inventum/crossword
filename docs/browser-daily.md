# Browser daily

A static page plays one precomputed 10×10 a day. The solver stays on a native runner. The browser runs `app::reduce` on a puzzle file that already has clues. This is the later daily from SPEC.md §14 question 5: an offline seed chosen from the date, not a pack and not a live search.

The page and the filenames use the UTC date. A 14-day buffer does not pick a second timezone.

## 1. Daily file

One file per date, `daily/YYYY-MM-DD.json`:

```json
{
  "date": "2026-12-05",
  "seed": 20261205,
  "puzzle": {},
  "thesaurus": { "senses": [] }
}
```

`puzzle` is a `PuzzleFile` (`core/src/puzzle_file.rs`). `Puzzle` has no serde derive. `thesaurus` is the object `ThesaurusIndex::from_json_str` already reads. The fields are `rank`, `label`, `lemmas`, and `gloss`, the same names `lexicon::load` writes. `PuzzleFile` is camelCase. These four names are single words, so the case does not matter.

`seed` is the seed that solved, which may differ from the date seed. Same seed, word list, and solver rebuild the same grid (SPEC.md §5.1). The page never rebuilds it. It loads this file.

The thesaurus slice is every sense whose lemmas include an answer. Lemmas in `thesaurus.json` are lowercase (`normalize_lower` in `lexicon.rs`). Compare the answer in that form. A case-sensitive match against the grid keeps nothing.

`search` does not scan the word list. Length and a pattern such as `_A_E` filter the hits. With the query set to an answer, the hits are the other lemmas in those senses that fit the open entry. `passes` drops the query itself. Copying a clue matches gloss tokens, and only against senses in this slice. That finds the clue's sense when the clue is that gloss, or `Plural. ` plus that gloss. It does not find a Webster clue that is not one of those glosses. Keeping every lemma of the grid's lengths is almost the full thesaurus, so the file does not do that.

## 2. Generator

A scheduled workflow, plus a manual run, on a native runner. Compute the window in UTC. A laptop's local date is not the window.

1. Download the four install files the desktop app already uses (`src-tauri/src/install.rs`). Check the two pinned hashes (SPEC.md §8.7). Do not commit the word list or the dictionary.
2. `lexicon::load`, then `SeedSource::puzzle_for_seed`. That sets the template budget and the fill budget to 5 seconds each. `GenParams::for_size` leaves the template budget at 10 seconds, so do not call `generate_template` with those params unchanged. Do not call `scan_forward`. It starts at `current + 1` and cannot skip a seed already kept.
3. Walk the dates from today through today+13, in that order, one date at a time. For 2026-12-05 the first seed is `20261205` (`year * 10000 + month * 100 + day`). Call `puzzle_for_seed` on that seed, then on the following integers, up to 50 calls. A seed already stored for an earlier date in this window is skipped and does not count as a call. Inside one month those date seeds are one apart, so a failed day would otherwise take the next day's seed.
4. Write the file. Filter `thesaurus.json` as in §1. Ship the Nexus `LICENSE` and `LICENSE-DATA.md` in the same commit. The clues are those glosses.
5. If any date still has no puzzle after 50 calls, publish nothing. A failed run leaves the previous set up. On success, replace the published set with this window and the two license files.

Publish on a `gh-pages` branch, or another tree the app does not bundle. `ui-web/public` is copied into `ui-web/dist`, and Tauri's `frontendDist` is that directory, so a `public/daily/` folder would land in the desktop app.

The workflow needs a small native binary that calls `SeedSource` and writes this JSON. `fill_poc` does not attach clues.

## 3. Core

Add a default Cargo feature, `native-io`. `src-tauri` already depends on `xword-core` with no feature list, so the desktop build keeps the feature.

Gate the filesystem functions, the private helpers they call, and `app::resume`:

- `lexicon::load`, `lexicon::check_hashes`, and the private readers and writers (`read_text`, `read_gzip`, `write_bytes`, `write_json`, `hash_file`)
- `persist::load`, `store`, `load_current`, `store_current`, `write_atomic`, and `temp_path` (`temp_path` uses `std::process::id`)
- `ThesaurusIndex::from_path`
- `app::resume`

Leave the schema and digest checks (`checked`, and the `puzzle_sha256` compare in `load`) compiled. They do not touch `std::fs`. Add an always-on apply that runs those checks and then what `apply_progress` does, including the length and cursor checks in `resume`. `resume` becomes the path-shaped caller of that apply, behind `native-io`.

`Lexicon`, `ProgressFile`, `from_json_str`, `app::reduce`, and `Session::from_puzzle` stay compiled. `app.rs` uses those types on every build. Gating `lexicon.rs` or `persist.rs` as whole modules breaks the desktop crate. Cfg the `std::fs` imports with the helpers, or a wasm build still fails on the import.

`fill` and `template_gen` stay in the lib. Both call `Instant::now`. On `wasm32-unknown-unknown` that panics unless the standard library was built with its JS clock. The page does not call either function.

`Session::from_puzzle` builds a `StdRng`. `rand` 0.8's default features pull `getrandom` 0.2, which refuses `wasm32-unknown-unknown` unless the `js` feature is on. `default-features = false` on `xword-core` turns off `native-io` only. It does not remove `rand`. The wasm crate depends on `getrandom` 0.2 with `js` for that target alone. Cargo then enables `js` for the copy `rand` uses. A host build of the same crate must not enable it. `Session.rng` is unused. Leave it.

The wasm crate is a workspace member and must typecheck on the host, so `make test` still runs `cargo test --workspace --locked`.

## 4. One wire format

`ui_state` and the action JSON live in `src-tauri/src/dto.rs`. `reduce` returns `Result<(), GenStop>`, not `UiState`. It always takes a `Ctx`: the sliced thesaurus, an empty lexicon, and a `PuzzleSource` that returns the loaded puzzle. That source is not `SeedSource`. `Session` is not serde, and `UiState` omits the solution, so the page cannot rebuild a session from the view it rendered.

Move the action DTO, `UiState`, and `ui_state` into `core`. The desktop shell and the wasm crate both call them. Notices and the clock stay in the shell, as they do in `session.rs`. Update the README line that says only `src-tauri/src/dto.rs` crosses the boundary, in that same change.

The wasm crate keeps the `Session` in Rust memory. It exports three calls: load this daily JSON and return the first `UiState` JSON, dispatch one action JSON and return the next `UiState` JSON, and build the `ProgressFile` JSON for a caller-supplied `elapsed_ms`. `wasm32-unknown-unknown` plus `wasm-bindgen`. Not WASI.

While the phase is `playing`, `session.state.elapsed_ms` stays at the base value. `flush` stores `live_elapsed`, not that field (`src-tauri/src/session.rs`). The host passes the same live total into the save. A save taken from the session field alone writes `0` until the puzzle is solved. `completed_at` is also set in the shell, and only once the phase is `solved`.

## 5. Page

`ui-web/src/ipc.ts` checks `window.__TAURI_INTERNALS__`. Without it, `dispatch` throws `not running in Tauri` when `latest` is null, and otherwise returns `latest` without applying the action. Keep Tauri `invoke` on the Tauri branch. The other branch calls the wasm exports and stores the returned `UiState` as `latest`, which is what the first `get_state` already replays. The same queue covers both. There is no install phase and no poll.

On startup, fetch `daily/YYYY-MM-DD.json` for today's UTC date, relative to the page base. GitHub project pages are not served at the host root. A missing file is a failed load. The page does not generate.

Save under `localStorage` key `daily:YYYY-MM-DD`. The value is the `ProgressFile` JSON, with the live `elapsedMs` from §4. On load, build the session from the puzzle file, then apply the saved progress. The apply rejects a digest that is not `app::puzzle_sha256` of that puzzle.

The New control and ⌘N send `{ type: 'newPuzzle' }` (`requestNewPuzzle` in `ui-web/src/render/index.ts`). On this page that loads another day's file. It does not dispatch `Action::NewPuzzle`.

The Pages build sets Vite `base` to `/crossword/` and `VITE_WASM_URL` to `wasm/crossword_wasm.js`, then copies the wasm-bindgen package to `wasm/` on `gh-pages`. The desktop build sets neither, so its asset paths stay at `/` and it does not fetch that package. The pages job replaces the site files and leaves `daily/` in place. The daily job replaces `daily/` and leaves the site in place.
