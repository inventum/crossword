//! Numbering helpers over a puzzle mask. Not a second puzzle store.

use std::collections::BTreeSet;

use crate::puzzle::Puzzle;
use crate::template::Dir;

/// A numbered across or down entry. Runs shorter than 3 are not entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberedEntry {
    pub number: u16,
    pub row: usize,
    pub col: usize,
    pub len: usize,
    pub answer: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Run {
    pub row: usize,
    pub col: usize,
    pub len: usize,
    pub answer: String,
}

/// Reading-order clue numbers. `None` is a cell that does not start an entry.
///
/// A cell is numbered when it starts an across entry, a down entry, or both.
/// An entry is a maximal open run of length at least 3. One number serves both
/// directions when a cell starts both.
pub fn numbers(puzzle: &Puzzle) -> Vec<Option<u16>> {
    let Some(n) = puzzle.rows.checked_mul(puzzle.cols) else {
        return Vec::new();
    };
    let mut out = vec![None; n];
    if !dimensions_match(puzzle) {
        return out;
    }
    let mut starts = BTreeSet::new();
    for dir in [Dir::Across, Dir::Down] {
        for run in runs(puzzle, dir) {
            if run.len >= 3 {
                starts.insert((run.row, run.col));
            }
        }
    }
    let mut number = 1u16;
    for (row, col) in starts {
        out[row * puzzle.cols + col] = Some(number);
        number = number.saturating_add(1);
    }
    out
}

/// Across entries in clue-number order.
pub fn across_entries(puzzle: &Puzzle) -> Vec<NumberedEntry> {
    numbered(puzzle, Dir::Across)
}

/// Down entries in clue-number order.
pub fn down_entries(puzzle: &Puzzle) -> Vec<NumberedEntry> {
    numbered(puzzle, Dir::Down)
}

pub(crate) fn dimensions_match(puzzle: &Puzzle) -> bool {
    match puzzle.rows.checked_mul(puzzle.cols) {
        Some(n) => n == puzzle.solution.len(),
        None => false,
    }
}

pub(crate) fn runs(puzzle: &Puzzle, dir: Dir) -> Vec<Run> {
    let rows = puzzle.rows;
    let cols = puzzle.cols;
    if rows == 0 || cols == 0 || !dimensions_match(puzzle) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let (outer, inner) = match dir {
        Dir::Across => (rows, cols),
        Dir::Down => (cols, rows),
    };
    for major in 0..outer {
        let mut minor = 0;
        while minor < inner {
            let (row, col) = coords(dir, major, minor);
            if cell_char(puzzle, row, col).is_none() {
                minor += 1;
                continue;
            }
            let start_minor = minor;
            let mut answer = String::new();
            while minor < inner {
                let (row, col) = coords(dir, major, minor);
                match cell_char(puzzle, row, col) {
                    Some(ch) => {
                        answer.push(ch.to_ascii_uppercase());
                        minor += 1;
                    }
                    None => break,
                }
            }
            let (row, col) = coords(dir, major, start_minor);
            out.push(Run {
                row,
                col,
                len: answer.len(),
                answer,
            });
        }
    }
    out
}

fn numbered(puzzle: &Puzzle, dir: Dir) -> Vec<NumberedEntry> {
    if !dimensions_match(puzzle) {
        return Vec::new();
    }
    let nums = numbers(puzzle);
    let cols = puzzle.cols;
    let mut entries: Vec<NumberedEntry> = runs(puzzle, dir)
        .into_iter()
        .filter(|run| run.len >= 3)
        .map(|run| NumberedEntry {
            number: nums[run.row * cols + run.col].unwrap_or(0),
            row: run.row,
            col: run.col,
            len: run.len,
            answer: run.answer,
        })
        .collect();
    entries.sort_by_key(|entry| entry.number);
    entries
}

fn coords(dir: Dir, major: usize, minor: usize) -> (usize, usize) {
    match dir {
        Dir::Across => (major, minor),
        Dir::Down => (minor, major),
    }
}

fn cell_char(puzzle: &Puzzle, row: usize, col: usize) -> Option<char> {
    if row >= puzzle.rows || col >= puzzle.cols {
        return None;
    }
    let index = row.checked_mul(puzzle.cols)?.checked_add(col)?;
    match puzzle.solution.get(index) {
        Some(Some(ch)) => Some(*ch),
        _ => None,
    }
}
