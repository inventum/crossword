# Fill search: advice and review

Recorded 2026-11-26. The advice in §1 is the proposal under review. §2 checks it against `core/src/fill.rs` and `core/src/wordlist.rs`. §3 is the solution to use.

Measured baseline this review relies on (cap 10, seeds 1–20, real `xwordlist.dict`, 509,173 kept words): 4 of 20 seeds solve at both 60 s and 120 s (seeds 5, 6, 10, 15). The other 16 hit the time budget with a partial fill. Generation is under 10 ms. The per-attempt node cap in `fill_poc` is 20,000 (`core/src/bin/fill_poc.rs`).

## 1. Advice under review

### 1.1 Search

Four mechanisms account for most 15×15 filling speed when they are absent:

1. **Forward checking + AC-3.** After each placement, propagate the new letters to every crossing slot. If any slot’s candidate set drops to empty, backtrack immediately.
2. **Bitmask filtering.** For each length, precompute a bitset per `(position, letter)`. A pattern is the bitwise AND of those masks, not a scan.
3. **Conflict-directed backjumping + restarts.** On a wipeout, jump to the most recent assignment that caused it. Restart (Luby or geometric) after a backtrack cap (the proposal used 2,000) with randomized tie-breaks.
4. **MRV + degree.** Pick the open slot with the fewest candidates. Break ties by the number of open crossings.

Diagnostic proposed for one failing seed:

- Low nodes/sec (proposal threshold: under 10,000): data structures (bitmasks).
- High nodes/sec and shallow depth oscillation: search strategy (AC-3, backjumping, restarts).

The numeric thresholds are heuristics from the proposal, not measurements on this solver.

### 1.2 Scores

A hard floor of 40 on every entry will likely collapse the solve rate. Constructors use lower-scoring glue words (about 25–39) so that long entries can score higher.

Proposed policy:

- Keep trying high scores first.
- Soft floor: for example `>= 40` on length 5+, `>= 30` on length 3–4, or a small per-grid budget of glue entries (`>= 25`) plus a minimum mean score.

### 1.3 Templates

A cap of 10 three-letter entries is inside NYT range only if the template does not contain large open stacks (several long entries stacked with no blocks). Those stacks raise the branching factor. The proposal asks whether the 16 failed seeds share high-openness regions, and suggests capping open-region density in the template generator until the solver is faster.

## 2. What the solver actually does

| Proposal item | In `fill.rs` today |
|---|---|
| MRV | Yes. Lowest candidate count wins (`dfs`, the `pick` loop). |
| Degree tie-break | No. Equal counts keep the lowest slot index. The attempt salt is not consulted. |
| Score-first values | Yes. Candidates sort by score descending, then `tie(id)`. |
| Randomized tie-break | Only among equal scores. A restart does not change which higher-scoring word is tried first, and it does not change slot order. |
| Forward checking | One hop only (`crossings_ok`): each slot that crosses the placement must still have some candidate. |
| AC-3 / MAC | No. Two unassigned slots that cross each other are not revised. |
| Persistent domains | No. Every node rebuilds counts by scanning the shortest posting list (`count` → `source` → `fits`). |
| Bitmasks | No. Index is a `HashMap` of posting lists (`wordlist.rs`). |
| Backjumping | No. A dead end undoes only the latest placement. |
| Restarts | Yes, but only when the attempt exceeds `node_budget_per_attempt`. Exhausting the tree returns `Exhausted` and does not restart. |
| Dead-end / depth counters | No. Only `attempts` and `nodes`. A node is one `dfs` call, not one placement. |
| Score floor | No. Score is a sort key only. |

### Why 120 s matches 60 s

Two facts in the code are sufficient. Neither requires AC-3 or bitmasks.

1. Each attempt stops at 20,000 `dfs` calls. Time past that attempt only starts another attempt. The four solves already finish inside one successful attempt (about 3–50 s). The sixteen failures never leave this shape of search; they only repeat it until the clock ends.
2. A new attempt changes `salt`, and `salt` changes only the order of equal-score words. Slot choice and the order of better-scoring words stay the same. Restarts are highly correlated, so a longer clock repeats a similar tree.

The proposal’s “thrashing” story (chronological search stuck in one region) is plausible and unmeasured. The correlated-restart story is already visible in the code and matches the plateau without new assumptions.

`crossings_ok` already backtracks when a direct crossing is empty. The missing pruning is propagation between unassigned slots. The missing speed is the rescan: MRV calls `count` on every open slot, and `count` walks a posting list.

## 3. Better solution

Stay with backtracking on a fixed template. A different family is a worse fit:

- SAT / CP-SAT booleanizes domains of tens of thousands of words per slot.
- Letter-level local search handles the dictionary poorly.
- Free word-placement (no black-square template) does not produce an NYT grid.

The proposal’s four mechanisms are the right toolkit, in the wrong order, and two of them are later than the code warrants. Limited discrepancy search is the alternative the proposal does not mention.

Do these in order. Stop when 15×15 solve rate is actually measured, and do not add the next mechanism on faith.

1. **Make one attempt able to differ, and measure it.** On one failing seed, log nodes/sec, dead ends, max depth, and filled-slot count at each restart. Then sweep the per-attempt node budget at a fixed wall clock (2,000 / 20,000 / 200,000). In the same change, break MRV ties by open-crossing degree, then by salt, so a restart can pick a different slot. This is the cheapest test of the plateau. The proposal’s 10,000 nodes/sec and 2,000-backtrack figures stay labels for the log, not targets.

2. **Trailed domains, before bitmasks.** Keep each slot’s current candidate ids. On placement, filter only the crossing slots; undo from a trail. MRV then reads stored sizes. Bitsets of `(length, position, letter)`, bits ordered by score rank, are the same design if the filter step is still the hot path. They are not a separate architecture. A global used-word bitset can replace the `HashSet` lookup inside `fits`.

3. **Maintaining arc consistency, one extra hop.** After a crossing domain shrinks, drop letters that domain no longer supports, and revise the unassigned slot that crosses that cell. That is the pruning `crossings_ok` does not do. Full AC-3 over the whole grid is the same idea taken to a fixpoint; implement the extra hop first and extend only if wipeouts still show up one slot too late.

4. **Limited discrepancy search, not Luby, as the restart policy.** Value order is already informative (score). Luby throws that path away. LDS stays near it: follow score order, then allow one deviation, then two. Use it after step 1 shows that correlated restarts were the plateau. Conflict-directed backjumping comes only if the depth log shows the solver undoing long stretches of unrelated placements. Dynamic backtracking / dom/wdeg is the variable-ordering upgrade if failures cluster on the same slots; plain degree is enough for step 1.

5. **Soft scores, only once a fill exists.** Do not ship a hard floor of 40. Rank by score (already done). Allow glue: a small budget of entries below 40, tighter on long entries than on 3- and 4-letter entries. Judge a grid by mean score and by how many glue entries it spent. A hard floor is an untested way to turn the current 4/20 into 0/20.

6. **Reject hard templates before a longer search.** Run a short probe (a few seconds, small node budget). Keep templates that place most of their slots; discard the rest and generate another. Cap stacked open runs in `template_gen` only if the failing seeds actually share that shape. A faster solver does not fill an unfillable grid, and these runs still time out rather than return `Exhausted`, so unfillability is not proven.

Steps 1–3 are solver work. Step 6 can proceed in parallel and may raise the solve rate without a new search algorithm. Steps 4–5 wait on the logs from step 1.
