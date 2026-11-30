//! Lexicon pins and loaders. The parser body is a stub. No network.

use std::collections::HashMap;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::wordlist::WordList;

const XWORDLIST_SHA256: &str = "a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4";
const DICTIONARY_SHA256: &str = "688939ede847d453bdfa3579f77f359923723b6b76f18af4bb6ddafbe7759554";

/// Expected digests for the two pinned lexicon files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pinned {
    pub xwordlist_sha256: String,
    pub dictionary_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexiconError {
    message: String,
}

impl LexiconError {
    fn message(text: impl Into<String>) -> Self {
        Self {
            message: text.into(),
        }
    }
}

impl std::fmt::Display for LexiconError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for LexiconError {}

/// Clue cache and fill word list. `empty` has no entries.
pub struct Lexicon {
    words: WordList,
    clues: HashMap<String, String>,
}

impl Lexicon {
    pub fn empty() -> Self {
        Self {
            words: WordList::parse(""),
            clues: HashMap::new(),
        }
    }

    pub fn clue(&self, word: &str) -> Option<&str> {
        self.clues.get(word).map(String::as_str)
    }

    pub fn word_list(&self) -> &WordList {
        &self.words
    }
}

pub fn production_pins() -> Pinned {
    Pinned {
        xwordlist_sha256: XWORDLIST_SHA256.to_string(),
        dictionary_sha256: DICTIONARY_SHA256.to_string(),
    }
}

/// Compares `xwordlist.dict` and `dictionary.jsonl.gz` to `pins`.
pub fn check_hashes(dir: &Path, pins: &Pinned) -> Result<(), LexiconError> {
    let xwordlist = hash_file(&dir.join("xwordlist.dict"))?;
    let dictionary = hash_file(&dir.join("dictionary.jsonl.gz"))?;
    if xwordlist != pins.xwordlist_sha256 || dictionary != pins.dictionary_sha256 {
        return Err(LexiconError::message("lexicon hash mismatch"));
    }
    Ok(())
}

/// Gunzips the dictionary and writes the fill cache and thesaurus. The body is a stub.
pub fn load(_dir: &Path) -> Result<Lexicon, LexiconError> {
    Err(LexiconError::message("lexicon is not loaded"))
}

fn hash_file(path: &Path) -> Result<String, LexiconError> {
    let bytes = std::fs::read(path).map_err(|_| LexiconError::message("missing lexicon file"))?;
    Ok(sha256_hex(&bytes))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest.iter() {
        hex.push(hex_digit(byte >> 4));
        hex.push(hex_digit(byte & 0x0f));
    }
    hex
}

fn hex_digit(nibble: u8) -> char {
    char::from(b"0123456789abcdef"[nibble as usize])
}
