//! Puzzle-file DTO. `Puzzle` itself has no serde derive.

use serde::{Deserialize, Serialize};

use crate::puzzle::{Clue, Puzzle};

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

fn map_clues(clues: &[Clue]) -> Vec<FileClue> {
    clues
        .iter()
        .map(|clue| FileClue {
            number: clue.number,
            text: clue.text.clone(),
        })
        .collect()
}
