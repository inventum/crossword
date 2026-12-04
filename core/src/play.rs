//! Play state. These types do not derive serde.

use crate::grid::{self, NumberedEntry};
use crate::puzzle::Puzzle;
use crate::template::Dir;

/// `Playing` or `Solved`. The installing screen is a desktop phase, not a play phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Playing,
    Solved,
}

/// Check and reveal marks. `None` means unchecked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    None,
    Wrong,
    Correct,
    Revealed,
}

/// Keyboard arrows. Slot direction stays `template::Dir`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Left,
    Right,
    Up,
    Down,
}

/// Letters the player has typed or revealed. Same length as `Puzzle::solution`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayState {
    pub puzzle_id: String,
    pub seed: u64,
    pub letters: Vec<Option<char>>,
    pub marks: Vec<Mark>,
    pub cursor: (usize, usize),
    pub direction: Dir,
    pub phase: Phase,
    pub helped: bool,
    pub elapsed_ms: u64,
}

pub(crate) fn navigate(puzzle: &Puzzle, state: &mut PlayState, nav: Nav) {
    state.direction = match nav {
        Nav::Left | Nav::Right => Dir::Across,
        Nav::Up | Nav::Down => Dir::Down,
    };
    let (row, col) = state.cursor;
    let target = match nav {
        Nav::Left => col.checked_sub(1).map(|col| (row, col)),
        Nav::Right => col
            .checked_add(1)
            .filter(|col| *col < puzzle.cols)
            .map(|col| (row, col)),
        Nav::Up => row.checked_sub(1).map(|row| (row, col)),
        Nav::Down => row
            .checked_add(1)
            .filter(|row| *row < puzzle.rows)
            .map(|row| (row, col)),
    };
    if let Some((row, col)) = target {
        if is_open(puzzle, row, col) {
            state.cursor = (row, col);
        }
    }
}

/// Next (`delta` 1) or previous (`delta` -1) entry in the current direction.
/// The cursor lands on that entry's first empty cell, or its first cell.
pub(crate) fn step_entry(puzzle: &Puzzle, state: &mut PlayState, delta: isize) {
    let list = entries_in(puzzle, state.direction);
    if list.is_empty() {
        return;
    }
    let Some(index) = list
        .iter()
        .position(|entry| contains(entry, state.direction, state.cursor.0, state.cursor.1))
    else {
        return;
    };
    let len = list.len() as isize;
    let next = (index as isize + delta).rem_euclid(len) as usize;
    let cursor = first_empty(puzzle, state, &list[next], state.direction);
    state.cursor = cursor;
}

pub(crate) fn toggle_direction(puzzle: &Puzzle, state: &mut PlayState) {
    let (row, col) = state.cursor;
    let across = entry_at(puzzle, Dir::Across, row, col).is_some();
    let down = entry_at(puzzle, Dir::Down, row, col).is_some();
    if across && down {
        state.direction = flip(state.direction);
    }
}

pub(crate) fn set_cursor(puzzle: &Puzzle, state: &mut PlayState, row: usize, col: usize) {
    if !is_open(puzzle, row, col) {
        return;
    }
    state.cursor = (row, col);
    if entry_at(puzzle, state.direction, row, col).is_none() {
        let other = flip(state.direction);
        if entry_at(puzzle, other, row, col).is_some() {
            state.direction = other;
        }
    }
}

pub(crate) fn type_letter(puzzle: &Puzzle, state: &mut PlayState, ch: char, auto_advance: bool) {
    if !ch.is_ascii_alphabetic() {
        return;
    }
    let ch = ch.to_ascii_uppercase();
    let (row, col) = state.cursor;
    let Some(index) = open_index(puzzle, state, row, col) else {
        return;
    };
    let Some(entry) = entry_at(puzzle, state.direction, row, col) else {
        return;
    };
    state.letters[index] = Some(ch);
    state.marks[index] = Mark::None;
    let cells = cells_of(&entry, state.direction);
    let full = cells
        .iter()
        .all(|&(cell_row, cell_col)| letter_at(puzzle, state, cell_row, cell_col).is_some());
    if full && auto_advance {
        step_entry(puzzle, state, 1);
    } else if let Some(pos) = cells.iter().position(|&cell| cell == (row, col)) {
        if let Some(&next) = cells.get(pos + 1) {
            state.cursor = next;
        }
    }
    finish_if_solved(puzzle, state);
}

pub(crate) fn backspace(puzzle: &Puzzle, state: &mut PlayState) {
    let (row, col) = state.cursor;
    let Some(index) = open_index(puzzle, state, row, col) else {
        return;
    };
    if state.letters[index].is_some() {
        clear_cell(state, index);
        return;
    }
    let Some(entry) = entry_at(puzzle, state.direction, row, col) else {
        return;
    };
    let cells = cells_of(&entry, state.direction);
    let Some(pos) = cells.iter().position(|&cell| cell == (row, col)) else {
        return;
    };
    if pos == 0 {
        return;
    }
    let (prev_row, prev_col) = cells[pos - 1];
    state.cursor = (prev_row, prev_col);
    if let Some(prev) = cell_index(puzzle, prev_row, prev_col) {
        clear_cell(state, prev);
    }
}

pub(crate) fn delete_letter(puzzle: &Puzzle, state: &mut PlayState) {
    let (row, col) = state.cursor;
    let Some(index) = open_index(puzzle, state, row, col) else {
        return;
    };
    clear_cell(state, index);
}

pub(crate) fn check_letter(puzzle: &Puzzle, state: &mut PlayState) {
    let (row, col) = state.cursor;
    set_mark(puzzle, state, row, col);
}

pub(crate) fn check_word(puzzle: &Puzzle, state: &mut PlayState) {
    let (row, col) = state.cursor;
    let Some(entry) = entry_at(puzzle, state.direction, row, col) else {
        return;
    };
    for (cell_row, cell_col) in cells_of(&entry, state.direction) {
        set_mark(puzzle, state, cell_row, cell_col);
    }
}

pub(crate) fn check_puzzle(puzzle: &Puzzle, state: &mut PlayState) {
    for row in 0..puzzle.rows {
        for col in 0..puzzle.cols {
            set_mark(puzzle, state, row, col);
        }
    }
}

pub(crate) fn reveal_letter(puzzle: &Puzzle, state: &mut PlayState) {
    let (row, col) = state.cursor;
    if write_solution(puzzle, state, row, col) {
        state.helped = true;
        finish_if_solved(puzzle, state);
    }
}

pub(crate) fn reveal_word(puzzle: &Puzzle, state: &mut PlayState) {
    let (row, col) = state.cursor;
    let Some(entry) = entry_at(puzzle, state.direction, row, col) else {
        return;
    };
    let mut wrote = false;
    for (cell_row, cell_col) in cells_of(&entry, state.direction) {
        wrote |= write_solution(puzzle, state, cell_row, cell_col);
    }
    if wrote {
        state.helped = true;
        finish_if_solved(puzzle, state);
    }
}

pub(crate) fn reveal_puzzle(puzzle: &Puzzle, state: &mut PlayState) {
    let mut wrote = false;
    for row in 0..puzzle.rows {
        for col in 0..puzzle.cols {
            wrote |= write_solution(puzzle, state, row, col);
        }
    }
    if wrote {
        state.helped = true;
        finish_if_solved(puzzle, state);
    }
}

pub(crate) fn finish_if_solved(puzzle: &Puzzle, state: &mut PlayState) {
    if state.phase != Phase::Solved && is_complete(puzzle, state) {
        state.phase = Phase::Solved;
    }
}

/// Every open cell matches the solution. A grid with no open cells is not solved.
pub(crate) fn is_complete(puzzle: &Puzzle, state: &PlayState) -> bool {
    if puzzle.solution.len() != state.letters.len() {
        return false;
    }
    let mut open = false;
    for (expected, letter) in puzzle.solution.iter().zip(state.letters.iter()) {
        let Some(expected) = expected else {
            continue;
        };
        open = true;
        let Some(letter) = letter else {
            return false;
        };
        if !letter.eq_ignore_ascii_case(expected) {
            return false;
        }
    }
    open
}

pub(crate) fn entries_in(puzzle: &Puzzle, dir: Dir) -> Vec<NumberedEntry> {
    match dir {
        Dir::Across => grid::across_entries(puzzle),
        Dir::Down => grid::down_entries(puzzle),
    }
}

pub(crate) fn entry_at(puzzle: &Puzzle, dir: Dir, row: usize, col: usize) -> Option<NumberedEntry> {
    entries_in(puzzle, dir)
        .into_iter()
        .find(|entry| contains(entry, dir, row, col))
}

pub(crate) fn cells_of(entry: &NumberedEntry, dir: Dir) -> Vec<(usize, usize)> {
    (0..entry.len)
        .map(|step| match dir {
            Dir::Across => (entry.row, entry.col + step),
            Dir::Down => (entry.row + step, entry.col),
        })
        .collect()
}

pub(crate) fn cell_index(puzzle: &Puzzle, row: usize, col: usize) -> Option<usize> {
    if row >= puzzle.rows || col >= puzzle.cols {
        return None;
    }
    let index = row.checked_mul(puzzle.cols)?.checked_add(col)?;
    if index >= puzzle.solution.len() {
        return None;
    }
    Some(index)
}

pub(crate) fn letter_at(
    puzzle: &Puzzle,
    state: &PlayState,
    row: usize,
    col: usize,
) -> Option<char> {
    let index = cell_index(puzzle, row, col)?;
    state.letters.get(index).copied().flatten()
}

fn is_open(puzzle: &Puzzle, row: usize, col: usize) -> bool {
    cell_index(puzzle, row, col).is_some_and(|index| puzzle.solution[index].is_some())
}

fn open_index(puzzle: &Puzzle, state: &PlayState, row: usize, col: usize) -> Option<usize> {
    let index = cell_index(puzzle, row, col)?;
    if puzzle.solution.get(index)?.is_none() {
        return None;
    }
    if index >= state.letters.len() || index >= state.marks.len() {
        return None;
    }
    Some(index)
}

fn contains(entry: &NumberedEntry, dir: Dir, row: usize, col: usize) -> bool {
    match dir {
        Dir::Across => entry.row == row && col >= entry.col && col < entry.col + entry.len,
        Dir::Down => entry.col == col && row >= entry.row && row < entry.row + entry.len,
    }
}

fn first_empty(
    puzzle: &Puzzle,
    state: &PlayState,
    entry: &NumberedEntry,
    dir: Dir,
) -> (usize, usize) {
    let cells = cells_of(entry, dir);
    let Some(start) = cells.first().copied() else {
        return state.cursor;
    };
    cells
        .into_iter()
        .find(|&(row, col)| letter_at(puzzle, state, row, col).is_none())
        .unwrap_or(start)
}

fn clear_cell(state: &mut PlayState, index: usize) {
    if index < state.letters.len() {
        state.letters[index] = None;
    }
    if index < state.marks.len() {
        state.marks[index] = Mark::None;
    }
}

/// Writes `wrong` or `correct`. Does not write the solution letter.
fn set_mark(puzzle: &Puzzle, state: &mut PlayState, row: usize, col: usize) {
    let Some(index) = cell_index(puzzle, row, col) else {
        return;
    };
    if index >= state.letters.len() || index >= state.marks.len() {
        return;
    }
    let Some(expected) = puzzle.solution[index] else {
        return;
    };
    let correct = state.letters[index].is_some_and(|have| have.eq_ignore_ascii_case(&expected));
    state.marks[index] = if correct { Mark::Correct } else { Mark::Wrong };
}

fn write_solution(puzzle: &Puzzle, state: &mut PlayState, row: usize, col: usize) -> bool {
    let Some(index) = cell_index(puzzle, row, col) else {
        return false;
    };
    if index >= state.letters.len() || index >= state.marks.len() {
        return false;
    }
    let Some(letter) = puzzle.solution[index] else {
        return false;
    };
    state.letters[index] = Some(letter.to_ascii_uppercase());
    state.marks[index] = Mark::Revealed;
    true
}

fn flip(dir: Dir) -> Dir {
    match dir {
        Dir::Across => Dir::Down,
        Dir::Down => Dir::Across,
    }
}
