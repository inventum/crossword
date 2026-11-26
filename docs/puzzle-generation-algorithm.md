# How a crossword puzzle gets made

This guide explains, in order, how a crossword puzzle is built. It is written for a developer who has not built one before. It describes what exists in the repo today and what is planned. The full rules are in [docs/SPEC.md](SPEC.md). This guide does not repeat them.

## The big picture

Here is how the planned generator builds a puzzle.

![How the generator builds a puzzle](puzzle-generation-flow.svg)

The diagram covers the planned generator (M5). Authored puzzles skip it.

## Vocabulary

A **grid** is the rectangle of cells. A **block** is a black cell that no letter goes in. An **open** cell holds one letter of the answer.

An **entry** is a run of open cells, read across or down, that is bounded by blocks or the edge. Its length must be at least 3. A **slot** is the same kind of run, seen from the fill side: a place where a word still has to go. The words "slot" and "entry" refer to the same cells. This guide uses "slot" while a grid is being filled and "entry" once it is done.

A **template** is a block pattern with no letters yet. **Fill** means putting letters into the open cells so every entry is a real word.

## The grid and its rules

The v1 playable size is 15 by 15. The grid must have 180-degree rotational symmetry, so a block at row `r`, column `c` has a matching block at the opposite corner. Every open cell must belong to one across entry and one down entry. Each entry must be at least 3 letters long. Those rules and the others are listed in SPEC §4.3 (V1 to V8).

These checks matter because a letter that sits in only one entry is not checked by any crossing word. Nothing else confirms it, so a wrong letter there can go unnoticed.

## Crossings

A **crossing** is a cell that belongs to both an across entry and a down entry. Its letter is shared by both words. This shared letter is what makes a crossword a constraint problem and not just a list of words.

```
  col: 0 1 2
row 0:  B A D     across row 0: "BAD"
row 1:  A R E     across row 1: "ARE"
row 2:  D E N     across row 2: "DEN"

down col 0: B A D = "BAD"
down col 1: A R E = "ARE"
down col 2: D E N = "DEN"
```

In this 3 by 3 grid, the cell at row 0, column 1 holds `A`. It is the crossing of the across entry in row 0 and the down entry in column 1. Any word placed in one of those entries must agree with the letter in that cell.

To see why crossings matter, change one letter in the example. Put `Z` at row 0, column 1 instead of `A`. The across entry in row 0 becomes `BZD`, which is not a word. The down entry in column 1 becomes `ZRE`, which is not a word either. One changed cell breaks two entries at once. A fill solver has to catch this and backtrack.

## Numbering

Numbering is a fixed rule, not a choice. A cell starts an across entry if the cell to its left is a block or the edge, and the cell to its right is open. Down works the same way with up and down. Numbers go in reading order, and one number can start both an across and a down entry.

In the 3 by 3 example, cell 1 (row 0, column 0) starts both an across and a down entry. Cells 2 and 3 start down entries. Cells 4 and 5 start across entries. The core derives these numbers, so authors do not type them. Authored clue numbers must still match the derived ones, or the file fails validation.

## What exists today

Today the app only plays authored puzzles. An author writes a JSON file with the grid, the letters, and the clues. The loader checks the file against the validation rules (V1 to V8) and derives the numbers. A puzzle that fails a required rule is rejected.

Nothing in the repo generates a grid yet, and no grid templates are in the repo yet. Authored puzzles are the only puzzle source for v1 (SPEC §5 and Q2).

## What is planned: the generator (M5)

The generator is a planned stretch goal, scheduled as milestone M5. It is not built. Its job is to take a template and produce a fill. The steps below describe the plan, not working code.

The first step is the template. A template is a block pattern with no letters. It must meet the template rules in SPEC §5 (V1 to V5).

15 by 15 templates are drawn in-house by hand. They are not taken from a third party. The target is 10 to 20 grids, each with 180-degree rotational symmetry. The templates are stored in a plain text file, one grid per block. `#` is a black square and `.` is a white square. An illustrative 5 by 5 example (not a shipped template) looks like this:

```
#....
.....
.....
.....
....#
```

A small project validator checks each grid for 180-degree symmetry, entry length of 3 or more, and connectivity. It has no third-party dependency and is separate from the puzzle validator (V1 to V8).

Smaller test sizes can be enumerated or searched at random. Gecode `examples/crossword.cpp` grids may be used as test fixtures only. They are not shipped until their provenance is confirmed (SPEC §14, Q16).

`texjer/xword` (MIT) may serve as a candidate generator for 15 by 15 grids. Its output is generated, not hand-curated, so it never replaces the hand-drawn set. Generated grids must pass the template validator.

## Why the fill step is hard

A 15 by 15 grid has many slots, and each slot may match many words before any crossing is checked. Trying every combination is not practical, so the solver has to prune early. The number of candidates per slot is not measured in this repo.

Pruning works in two places. Before a word is placed, the solver checks that it fits the letters already in the grid. After a word is placed, forward checking checks the slots that cross it. If a crossing slot is left with no candidate, the solver knows this branch cannot succeed and stops working on it.

Both checks are cheap compared with a full search. They do not prove that a fill exists. A fill may still fail after a long search, and the budgets exist for that case.

## Fill by backtracking

Next, the generator extracts the slots from the template. It also loads the fill word list, indexed by length, position, and letter. Candidates for each slot are sorted by score.

The solver then uses backtracking. It picks one slot, tries a candidate, and moves on. If a slot has no candidate that fits, it undoes the last choice and tries another. Forward checking removes words that would leave a crossing slot with no candidate.

Two limits keep the search from running forever. A node budget caps the work for one attempt, and the solver restarts with a different seed when it hits the cap. An overall time budget stops the run. The 10-second figure in SPEC §5 is a starting guess `[INFERENCE]`.

## Walkthrough on a 5x5 grid

Take an open 5x5 grid with no blocks. It has five across slots (rows 0 to 4) and five down slots (columns 0 to 4), so ten slots in total. Each slot needs a 5-letter word, and each crossing cell must match both words. The word lists below are made up for teaching. They are not the real list.

Step 1. Nothing is placed yet, so every slot has all its candidates. The solver picks one slot, here across row 0, and tries `CRANE`. The down slots now have one fixed letter each: column 0 starts with `C`, column 1 with `R`, column 2 with `A`, column 3 with `N`, and column 4 with `E`.

Step 2. The solver counts candidates for each remaining slot under its current pattern. Suppose down column 2 (pattern `A????`) has two candidates, `ALIEN` and `ABOUT`, and the other slots have more. The solver tries `ALIEN` first. Its letters `L`, `I`, `E`, `N` now fix the next letter of each across row.

Step 3. Suppose across row 1 (pattern `??L??`) has no candidate in the list. Every choice for this slot is a dead end. The solver undoes `ALIEN`, tries `ABOUT`, and recounts. If that also leaves a dead end, it backs up to `CRANE` and tries the next candidate for row 0.

Step 4. A complete fill is found when every open cell belongs to a placed word and no answer repeats (V6). The solver then scores the fill. In a bad case the same search runs for the full budget and returns the best partial fill it saw.

## Choosing the next slot

Most-constrained-slot ordering means: at each step, pick the open slot with the fewest candidates that still fit its pattern. A slot with one candidate must be filled next, or the solver learns it cannot be. A slot with many candidates can wait.

This order finds dead ends early. In the walkthrough, counting candidates for each slot after step 1 shows that column 2 is tighter than row 4. The solver works on the tight slot first, so a bad choice fails fast instead of deep in the search.

Ties are broken with a seeded random number generator (SPEC §5). The same seed gives the same order, which makes a failing run repeatable.

## Time budgets and restarts

A **node budget** caps the work for one attempt. A node is one placement of a candidate. When an attempt uses up its nodes, the solver stops that attempt and does not keep searching the same branch.

A **restart** begins a new attempt from scratch, with a different seed. Restarts help when an early choice is bad but the search has no way to see that until much later. Each restart gets a fresh node budget.

The **overall time budget** is a hard limit across all attempts. Timing on real templates is not measured yet, and M5 requires recording it.

If the solver fails, it returns the best partial fill and a reason. The reason is `Timeout`, `Exhausted`, or `NoTemplate`. A partial fill is not a valid puzzle.

## How scores rank candidates and fills

Each word in the fill list has a score from 0 to 100 (see below). Candidates for a slot are sorted by that score, so the solver tries high-scoring words first. The sort changes which fill is found first. It does not change which fills are valid.

A whole fill has a quality score. It starts from the mean word score across all entries. It then takes penalties for low-score words and for too many 3-letter entries. A hard floor rejects any fill that contains a word below the minimum score, whatever its average.

Two fills can both be valid. The one with the higher quality score is the better result. Ranking happens only among fills the solver has found. It does not measure how close the solver came to a better fill.

## Word list and scores

The fill list is the Crossword Nexus collaborative word list, file `xwordlist.dict`. It is MIT licensed, and its notice must ship with the app. The plan keeps only entries made of letters A to Z, with lengths from 3 to 15. Entries with digits or spaces are dropped.

Each entry has a score from 0 to 100, given by the list itself. This project does not measure those scores. The entry count is `[UNVERIFIED]`, and the list's provenance is not stated upstream. The fill quality is also unmeasured, so it needs testing before M5 is accepted (R2).

## Clues come from people

The generator's output is only a fill. Clues are not generated. Authors write them.

WordNet glosses can be offered to an author as a starting point. A gloss is a short definition. Any suggestion that contains its own answer as a case-insensitive substring is removed before display. Glosses often contain the answer and read poorly as clues (R11), so this filter is strict. The final clue check (V8) is looser: it only rejects a clue that contains its answer as a whole word.

## Where each validation rule is checked

The validation rules from SPEC §4.3 run at different points. Some run when a template is chosen, some when the fill is done, and some when a file is loaded. The table lists the step that checks each rule.

| Rule | What it checks | Where it runs |
|------|----------------|---------------|
| V1 | Rectangular grid, correct size, only `#` and `A`–`Z` | Loading a puzzle file |
| V2 | Every open cell is in an across and a down entry | Slot extraction, before fill |
| V3 | Every entry is at least 3 long | Slot extraction, before fill |
| V4 | 180-degree symmetry | Template choice; an error for generated puzzles, a warning for authored ones |
| V5 | All open cells form one connected region | Template choice, before fill |
| V6 | No duplicate answers, ignoring case | During fill, on each placement |
| V7 | Each entry has a clue, and authored numbers match derived numbers | Loading a file; clue pass after fill |
| V8 | A final clue does not contain its own answer as a whole word | Final clue check; a warning, not an error |

The early rules (V1 to V5) are cheap and catch broken templates before the search starts. V6 is checked during the search, because it depends on which words have already been placed. V7 and V8 depend on clues, which come from authors, so they run after the fill is accepted.

## Where to read next

The full rules, numbering details, validation list, and risks are in [docs/SPEC.md](SPEC.md). Start with §4 for the grid and validation, §5 for the generator plan, §8.6 for template sources, and §13 for risks.
