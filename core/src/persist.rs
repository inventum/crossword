//! Progress files. The clock stays in the desktop session.

#[cfg(feature = "native-io")]
use std::fs::{self, File};
#[cfg(feature = "native-io")]
use std::io::Write;
#[cfg(feature = "native-io")]
use std::path::{Path, PathBuf};
#[cfg(feature = "native-io")]
use std::sync::atomic::{AtomicU64, Ordering};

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

const SCHEMA_VERSION: u32 = 1;

#[cfg(feature = "native-io")]
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Loads `path` when `puzzleSha256` equals `expected_sha256`.
///
/// The digest is the caller's string. This does not open a puzzle file.
#[cfg(feature = "native-io")]
pub fn load(path: &Path, expected_sha256: &str) -> Result<ProgressFile, PersistError> {
    let bytes = fs::read(path).map_err(|_| PersistError::NotFound)?;
    let file: ProgressFile = serde_json::from_slice(&bytes).map_err(|_| PersistError::NotFound)?;
    if file.puzzle_sha256 != expected_sha256 {
        return Err(PersistError::HashMismatch);
    }
    checked(file)
}

/// Writes `file` by creating a temp file in the same directory, then renaming it.
///
/// `elapsed_ms` is stored as given. This function does not read a clock.
#[cfg(feature = "native-io")]
pub fn store(path: &Path, file: &ProgressFile) -> Result<(), PersistError> {
    let bytes = serde_json::to_vec(file).map_err(|_| PersistError::NotFound)?;
    write_atomic(path, &bytes)
}

/// Reads `dir/current.json` and returns its seed.
#[cfg(feature = "native-io")]
pub fn load_current(dir: &Path) -> Result<u64, PersistError> {
    let bytes = fs::read(dir.join("current.json")).map_err(|_| PersistError::NotFound)?;
    let file: CurrentFile = serde_json::from_slice(&bytes).map_err(|_| PersistError::NotFound)?;
    if file.schema_version != SCHEMA_VERSION {
        return Err(PersistError::NotFound);
    }
    Ok(file.seed)
}

/// Writes `dir/current.json` with `schemaVersion` 1 and `seed`.
#[cfg(feature = "native-io")]
pub fn store_current(dir: &Path, seed: u64) -> Result<(), PersistError> {
    let file = CurrentFile {
        schema_version: SCHEMA_VERSION,
        seed,
    };
    let bytes = serde_json::to_vec(&file).map_err(|_| PersistError::NotFound)?;
    write_atomic(&dir.join("current.json"), &bytes)
}

pub(crate) fn checked(file: ProgressFile) -> Result<ProgressFile, PersistError> {
    if file.schema_version != SCHEMA_VERSION || file.letters.len() != file.marks.len() {
        return Err(PersistError::NotFound);
    }
    for letter in &file.letters {
        if let Some(text) = letter {
            if text.chars().count() != 1 {
                return Err(PersistError::NotFound);
            }
        }
    }
    Ok(file)
}

#[cfg(feature = "native-io")]
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), PersistError> {
    let tmp = temp_path(path)?;
    let write_result = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    write_result.map_err(|_| PersistError::NotFound)
}

#[cfg(feature = "native-io")]
fn temp_path(path: &Path) -> Result<PathBuf, PersistError> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = path.file_name().ok_or(PersistError::NotFound)?;
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut name = file_name.to_os_string();
    name.push(format!(".{}.{seq}.tmp", std::process::id()));
    Ok(parent.join(name))
}
