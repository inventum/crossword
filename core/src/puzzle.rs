//! Puzzle model. These types do not derive serde.

use crate::grid;
use crate::template::Dir;

/// One clue in an across or down list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clue {
    pub number: u16,
    pub text: String,
}

/// A filled crossword. `None` in `solution` is a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Puzzle {
    pub id: String,
    pub title: String,
    pub author: String,
    pub rows: usize,
    pub cols: usize,
    pub solution: Vec<Option<char>>,
    pub clues_across: Vec<Clue>,
    pub clues_down: Vec<Clue>,
}

/// Validation split. A warning does not reject the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidateOutcome {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl Puzzle {
    /// V1–V8 on the puzzle fields. V1–V7 are errors. V8 is a warning.
    pub fn validate(&self) -> ValidateOutcome {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        if !grid::dimensions_match(self) {
            errors.push("V1: solution length does not match rows and cols".to_string());
            return ValidateOutcome { errors, warnings };
        }
        if self
            .solution
            .iter()
            .any(|cell| matches!(cell, Some(ch) if !ch.is_ascii_uppercase()))
        {
            errors.push("V1: solution contains a character other than A-Z".to_string());
            return ValidateOutcome { errors, warnings };
        }

        if has_unchecked(self) {
            errors.push(
                "V2: an open cell is not in both an across entry and a down entry".to_string(),
            );
        }
        if has_short_run(self) {
            errors.push("V3: an entry is shorter than 3".to_string());
        }
        if !symmetric(self) {
            errors.push("V4: the grid is not symmetric under a 180-degree turn".to_string());
        }
        if !one_component(self) {
            errors.push("V5: open cells are not one connected component".to_string());
        }
        for answer in duplicate_answers(self) {
            errors.push(format!("V6: duplicate answer {answer}"));
        }
        check_clues(self, &mut errors, &mut warnings);
        ValidateOutcome { errors, warnings }
    }
}

fn has_unchecked(puzzle: &Puzzle) -> bool {
    let cols = puzzle.cols;
    let n = puzzle.solution.len();
    let mut across = vec![0usize; n];
    let mut down = vec![0usize; n];
    for run in grid::runs(puzzle, Dir::Across) {
        for step in 0..run.len {
            across[run.row * cols + run.col + step] = run.len;
        }
    }
    for run in grid::runs(puzzle, Dir::Down) {
        for step in 0..run.len {
            down[(run.row + step) * cols + run.col] = run.len;
        }
    }
    puzzle
        .solution
        .iter()
        .enumerate()
        .any(|(index, cell)| cell.is_some() && (across[index] < 3 || down[index] < 3))
}

fn has_short_run(puzzle: &Puzzle) -> bool {
    grid::runs(puzzle, Dir::Across)
        .iter()
        .chain(grid::runs(puzzle, Dir::Down).iter())
        .any(|run| run.len < 3)
}

fn symmetric(puzzle: &Puzzle) -> bool {
    let (rows, cols) = (puzzle.rows, puzzle.cols);
    for row in 0..rows {
        for col in 0..cols {
            let here = puzzle.solution[row * cols + col].is_none();
            let partner = puzzle.solution[(rows - 1 - row) * cols + (cols - 1 - col)].is_none();
            if here != partner {
                return false;
            }
        }
    }
    true
}

fn one_component(puzzle: &Puzzle) -> bool {
    let cols = puzzle.cols;
    let n = puzzle.solution.len();
    let open: Vec<bool> = puzzle.solution.iter().map(|cell| cell.is_some()).collect();
    let mut seen = vec![false; n];
    let mut components = 0usize;
    for start in 0..n {
        if !open[start] || seen[start] {
            continue;
        }
        components += 1;
        if components > 1 {
            return false;
        }
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(cell) = stack.pop() {
            let (row, col) = (cell / cols, cell % cols);
            let mut next = Vec::with_capacity(4);
            if row > 0 {
                next.push(cell - cols);
            }
            if row + 1 < puzzle.rows {
                next.push(cell + cols);
            }
            if col > 0 {
                next.push(cell - 1);
            }
            if col + 1 < cols {
                next.push(cell + 1);
            }
            for neighbor in next {
                if open[neighbor] && !seen[neighbor] {
                    seen[neighbor] = true;
                    stack.push(neighbor);
                }
            }
        }
    }
    true
}

fn duplicate_answers(puzzle: &Puzzle) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut dupes: Vec<String> = Vec::new();
    let across = grid::across_entries(puzzle);
    let down = grid::down_entries(puzzle);
    for entry in across.iter().chain(down.iter()) {
        let known = seen
            .iter()
            .any(|answer| answer.eq_ignore_ascii_case(&entry.answer));
        if !known {
            seen.push(entry.answer.clone());
            continue;
        }
        if !dupes
            .iter()
            .any(|answer| answer.eq_ignore_ascii_case(&entry.answer))
        {
            dupes.push(entry.answer.clone());
        }
    }
    dupes
}

fn check_clues(puzzle: &Puzzle, errors: &mut Vec<String>, warnings: &mut Vec<String>) {
    let across = grid::across_entries(puzzle);
    let down = grid::down_entries(puzzle);
    if numbers_of(&puzzle.clues_across) != numbers_of_entries(&across) {
        errors.push("V7: across clue numbers do not match the derived numbering".to_string());
    }
    if numbers_of(&puzzle.clues_down) != numbers_of_entries(&down) {
        errors.push("V7: down clue numbers do not match the derived numbering".to_string());
    }
    for clue in &puzzle.clues_across {
        if clue.text.trim().is_empty() {
            errors.push(format!("V7: across clue {} has no text", clue.number));
        }
    }
    for clue in &puzzle.clues_down {
        if clue.text.trim().is_empty() {
            errors.push(format!("V7: down clue {} has no text", clue.number));
        }
    }
    warn_answers(warnings, "across", &puzzle.clues_across, &across);
    warn_answers(warnings, "down", &puzzle.clues_down, &down);
}

fn numbers_of(clues: &[Clue]) -> Vec<u16> {
    clues.iter().map(|clue| clue.number).collect()
}

fn numbers_of_entries(entries: &[grid::NumberedEntry]) -> Vec<u16> {
    entries.iter().map(|entry| entry.number).collect()
}

fn warn_answers(
    warnings: &mut Vec<String>,
    dir: &str,
    clues: &[Clue],
    entries: &[grid::NumberedEntry],
) {
    for entry in entries {
        let Some(clue) = clues.iter().find(|clue| clue.number == entry.number) else {
            continue;
        };
        if contains_whole_word(&clue.text, &entry.answer) {
            warnings.push(format!(
                "V8: {dir} clue {} contains its answer",
                entry.number
            ));
        }
    }
}

/// Case-insensitive whole word. A letter run inside a longer word does not match.
fn contains_whole_word(haystack: &str, word: &str) -> bool {
    let haystack = haystack.as_bytes();
    let word = word.as_bytes();
    if word.is_empty() || haystack.len() < word.len() {
        return false;
    }
    let last = haystack.len() - word.len();
    for start in 0..=last {
        if !eq_ignore_ascii(&haystack[start..start + word.len()], word) {
            continue;
        }
        let before_ok = start == 0 || !haystack[start - 1].is_ascii_alphabetic();
        let after = start + word.len();
        let after_ok = after == haystack.len() || !haystack[after].is_ascii_alphabetic();
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

fn eq_ignore_ascii(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right.iter())
        .all(|(a, b)| a.eq_ignore_ascii_case(b))
}
