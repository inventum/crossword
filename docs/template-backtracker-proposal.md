# 15x15 template backtracker (proposal)

- **Status:** implemented; gate results below
- **Date:** 2026-11-26

## 1. Problem

- Random symmetric rejection sampling (`core/src/template_gen.rs`) accepts 2.5% at 5x5 and 0.0975% at 7x7 with the filters, and 0 of 10,000,000 at 15x15 (black window 36-40, 2x2 ban, 3-letter cap 10, validator).
- The validator rejected 9.12M of 10M draws. With the cap disabled, the result is still 0.
- 15x15 has 113 independent cells under 180-degree symmetry (112 pairs plus the centre). Blind sampling cannot reach valid templates reliably.
- The earlier figure of about 10 valid per 1M random draws (no filters) was not reproduced.

## 2. Proposed design

A depth-first backtracker over the 113 independent cells, in row-major order, with propagation so that invalid states are pruned during placement.

### 2.1 Grid state

- 225 cells, each `UNKNOWN` (-1), `WHITE` (0), or `BLACK` (1).
- Assigning a cell also assigns its 180-degree partner (index `224 - i`). The centre (7,7) is its own partner.
- Track `black_count` and `unknown_count`. Pair delta is 2; centre delta is 1.
- Prune if `black_count > 40` or `black_count + unknown_count < 36`.

### 2.2 Run-length propagation (min entry length 3, both directions)

- Treat the grid edge as `BLACK` for run purposes.
- When a `WHITE` cell has a `BLACK` or edge immediately before it in a cardinal direction, the next two cells in that direction must be `WHITE`.
- If either is `UNKNOWN`, force it `WHITE` (and its partner) and push it onto a propagation queue.
- If either is `BLACK`, or lies outside the grid, prune.
- This makes every white run of length 3 or more in both directions, and every white cell part of an across and a down entry.

### 2.3 2x2 black ban (propagation)

- When a 2x2 block has 3 `BLACK` cells and one `UNKNOWN`, force the `UNKNOWN` to `WHITE` (and its partner).
- If the 4th cell is `BLACK`, prune.

### 2.4 Optimistic connectivity

- After each `BLACK` placement, BFS over all cells that are not `BLACK` (`WHITE` and `UNKNOWN`).
- If they form two or more components, prune. No later assignment can reconnect them.
- This is necessary, not sufficient. The full validator still runs on each complete leaf.

### 2.5 3-letter entry bound

- Count completed 3-letter white runs incrementally (bounded on both ends by `BLACK` or edge).
- Prune when the count exceeds `MAX_THREE_LETTER`.

### 2.6 Search control

- Branch order at each step: try `WHITE` with probability about 0.82, else `BLACK`. Randomised by a seeded RNG, so the same seed gives the same template.
- Per-attempt backtrack limit. On limit, restart with a new seed-derived value.
- Overall time budget. Return a typed error on failure; never loop unbounded.

### 2.7 Leaf checks

- Full validator: symmetry, runs of 3+, connectivity, and all white cells in both an across and a down entry.
- Then the existing filter checks, for safety.

## 3. Why this design

- Run-length and 2x2 rules are enforced by propagation, which covers the partner side: cells in the second half are forced, not checked late.
- Optimistic connectivity prunes disconnected islands early. The earlier measurement showed the validator (connectivity and runs) as the binding rejection, so these rules must be incremental.
- Border cells are handled by treating the edge as `BLACK`.

## 4. Evidence status

- An external prototype (Python, not in this repo) reported about 15-60 ms and 12-85 backtracks per valid 15x15 template, with a 3-letter cap of about 16-20. [UNVERIFIED] No code or seed was shared. Our cap default is 10, so the numbers are not comparable.
- Our own measurements: rejection sampling only (section 1).

## 5. Acceptance gate (for the implementation step)

- At 15x15 with the cap fixed at the chosen value: at least 100 valid templates, each within 1 s. The same seed reproduces the same template.
- Record backtracks per template, time per template, and the cap used.
- Also run the same gate with the other cap value for comparison.
- If the gate fails: stop and report. Do not add a constructive search without approval.

## 6. Open decisions

1. Backtracker (this proposal) or hand-curated 15x15 templates? **Resolved:** the backtracker. SPEC §8.6 does not keep a hand-drawn set.
2. `MAX_THREE_LETTER` for 15x15: 10 (current default) or 16-20 (external benchmark)?

## 7. Alternatives considered

- **Hand-curated templates:** no search needed; limited variety. Not the v1 plan. SPEC §8.6 generates patterns in-house.
- **MCMC over valid templates:** needs a valid seed; acceptance rate about 2-5% [UNVERIFIED]; slower mixing.
- **Leaf-only backtracking:** reported to time out in the external prototype [UNVERIFIED].

## 8. Out of scope

- Fill (MRV solver, unchanged), clues, the quality grader (corner clumps, 3-letter share, fill rate), and the Tauri UI.

## 9. Results

Release build, 15x15, window 36..=40, seeds 1..=100, 1 s budget per template. Times are wall-clock per call, all 100 runs. Backtracks are totals over all attempts of one template. Per-attempt backtrack limit 1000 (`GenParams::backtrack_limit`).

| Cap | Valid (of 100) | Backtracks median / max | Attempts max | Time median / max | Failures | Same-seed repro (10 seeds) |
|-----|----------------|-------------------------|--------------|-------------------|----------|----------------------------|
| 10 | 100 | 2123 / 19063 | 19 | 1.8 ms / 19.6 ms | none | 10/10 |
| 16 | 100 | 1178 / 10511 | 11 | 1.1 ms / 10.0 ms | none | 10/10 |
| 20 | 100 | 1053 / 9589 | 10 | 1.0 ms / 9.7 ms | none | 10/10 |

- Default 15x15 cap: **10**. It passes the gate, so the cap is unchanged. Chosen because it is the current default and passes; no other criterion used.
- Measured with a throwaway harness in `/tmp` (removed). Its checks: validator reparse, window, cap, and time.

Deviations from the proposal:

- Per-attempt backtrack limit (1000) and restart policy are chosen here; the proposal left the value open.
- `Rejections`, `sample`, and the rejection sampler's tests are removed. `screen` and `Reject` stay as the leaf check (section 2.7). `Stop` stays for `GenError::Exhausted`.
- `GenParams::max_attempts` now counts restarts. `Generated` and `GenError::Exhausted` report `backtracks` instead of `rejections`.
