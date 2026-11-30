//! Progress files. The clock stays in the desktop session.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// `current.json`: the seed of the grid now shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentFile {
    pub schema_version: u32,
    pub seed: u64,
}

/// One saved puzzle. Letters are user or revealed letters only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressFile {
    pub schema_version: u32,
    pub puzzle_id: String,
    pub puzzle_sha256: String,
    pub seed: u64,
    pub letters: Vec<Option<String>>,
    pub marks: Vec<MarkName>,
    pub cursor: ProgressCursor,
    pub direction: DirectionName,
    pub helped: bool,
    pub elapsed_ms: u64,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressCursor {
    pub row: usize,
    pub col: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkName {
    None,
    Wrong,
    Correct,
    Revealed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DirectionName {
    Across,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistError {
    NotFound,
    HashMismatch,
}

impl std::fmt::Display for PersistError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PersistError::NotFound => "saved progress is missing",
            PersistError::HashMismatch => "saved progress did not match this puzzle",
        })
    }
}

impl std::error::Error for PersistError {}

pub fn load(_path: &Path, _expected_sha256: &str) -> Result<ProgressFile, PersistError> {
    Err(PersistError::NotFound)
}

pub fn store(_path: &Path, _file: &ProgressFile) -> Result<(), PersistError> {
    Ok(())
}

pub fn load_current(_dir: &Path) -> Result<u64, PersistError> {
    Err(PersistError::NotFound)
}

pub fn store_current(dir: &Path, seed: u64) -> Result<(), PersistError> {
    let _ = (
        dir,
        CurrentFile {
            schema_version: 1,
            seed,
        },
    );
    Ok(())
}
