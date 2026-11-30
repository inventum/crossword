//! Puzzle-file DTO. `Puzzle` itself has no serde derive.

use serde::{Deserialize, Serialize};

use crate::puzzle::{Clue, Puzzle, ValidateOutcome};

/// On-disk puzzle. Field order matches the canonical JSON object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PuzzleFile {
    pub schema_version: u32,
    pub id: String,
    pub title: String,
    pub author: String,
    pub rows: usize,
    pub cols: usize,
    pub grid: Vec<String>,
    pub rebus: serde_json::Map<String, serde_json::Value>,
    pub clues: FileClues,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileClues {
    pub across: Vec<FileClue>,
    pub down: Vec<FileClue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileClue {
    pub number: u16,
    pub text: String,
}

/// Maps a puzzle into the file DTO. `None` cells become `#`.
pub fn to_file(puzzle: &Puzzle) -> PuzzleFile {
    let mut grid = Vec::with_capacity(puzzle.rows);
    for row in 0..puzzle.rows {
        let mut line = String::with_capacity(puzzle.cols);
        for col in 0..puzzle.cols {
            let index = row.saturating_mul(puzzle.cols).saturating_add(col);
            match puzzle.solution.get(index).copied().flatten() {
                Some(ch) => line.push(ch.to_ascii_uppercase()),
                None => line.push('#'),
            }
        }
        grid.push(line);
    }
    PuzzleFile {
        schema_version: 1,
        id: puzzle.id.clone(),
        title: puzzle.title.clone(),
        author: puzzle.author.clone(),
        rows: puzzle.rows,
        cols: puzzle.cols,
        grid,
        rebus: serde_json::Map::new(),
        clues: FileClues {
            across: map_clues(&puzzle.clues_across),
            down: map_clues(&puzzle.clues_down),
        },
    }
}

/// Compact JSON. The digest of these bytes is `puzzleSha256`, lowercase hex.
pub fn canonical_bytes(file: &PuzzleFile) -> Vec<u8> {
    match serde_json::to_vec(file) {
        Ok(bytes) => bytes,
        Err(_) => Vec::new(),
    }
}

/// Parses a puzzle file. Field order on the way back out is `canonical_bytes`.
pub fn from_json_str(text: &str) -> Result<PuzzleFile, serde_json::Error> {
    serde_json::from_str(text)
}

/// Builds a puzzle from a file that passes V1. Later rules are `Puzzle::validate`.
pub fn to_puzzle(file: &PuzzleFile) -> Result<Puzzle, ValidateOutcome> {
    if let Some(message) = v1_grid(file) {
        return Err(ValidateOutcome {
            errors: vec![message],
            warnings: Vec::new(),
        });
    }
    let mut solution = Vec::with_capacity(file.rows * file.cols);
    for row in &file.grid {
        for ch in row.chars() {
            if ch == '#' {
                solution.push(None);
            } else {
                solution.push(Some(ch));
            }
        }
    }
    Ok(Puzzle {
        id: file.id.clone(),
        title: file.title.clone(),
        author: file.author.clone(),
        rows: file.rows,
        cols: file.cols,
        solution,
        clues_across: map_file_clues(&file.clues.across),
        clues_down: map_file_clues(&file.clues.down),
    })
}

/// V1 on the file grid, then V2–V8 on the puzzle. A warning does not reject the file.
pub fn validate(file: &PuzzleFile) -> ValidateOutcome {
    match to_puzzle(file) {
        Ok(puzzle) => puzzle.validate(),
        Err(outcome) => outcome,
    }
}

fn v1_grid(file: &PuzzleFile) -> Option<String> {
    if file.rows.checked_mul(file.cols).is_none() {
        return Some(
            "V1: grid is not rectangular or its size does not match rows and cols".to_string(),
        );
    }
    if file.grid.len() != file.rows || file.grid.iter().any(|row| row.chars().count() != file.cols)
    {
        return Some(
            "V1: grid is not rectangular or its size does not match rows and cols".to_string(),
        );
    }
    let bad = file
        .grid
        .iter()
        .flat_map(|row| row.chars())
        .any(|ch| ch != '#' && !ch.is_ascii_uppercase());
    if bad {
        return Some("V1: grid contains a character other than # or A-Z".to_string());
    }
    None
}

fn map_file_clues(clues: &[FileClue]) -> Vec<Clue> {
    clues
        .iter()
        .map(|clue| Clue {
            number: clue.number,
            text: clue.text.clone(),
        })
        .collect()
}

fn map_clues(clues: &[Clue]) -> Vec<FileClue> {
    clues
        .iter()
        .map(|clue| FileClue {
            number: clue.number,
            text: clue.text.clone(),
        })
        .collect()
}
