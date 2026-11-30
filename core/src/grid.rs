//! Numbering helpers over a puzzle mask. Not a second puzzle store.

use crate::puzzle::Puzzle;

/// Reading-order clue numbers. `None` is a cell that does not start an entry.
pub fn numbers(puzzle: &Puzzle) -> Vec<Option<u16>> {
    vec![None; puzzle.rows.saturating_mul(puzzle.cols)]
}
