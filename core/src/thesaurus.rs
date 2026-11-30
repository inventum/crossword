//! Thesaurus index. No `from_embedded`. No `anyhow`.

use std::collections::{HashMap, HashSet};
use std::path::Path;

/// One sense in the install file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sense {
    pub rank: u16,
    pub label: String,
    pub lemmas: Vec<String>,
    pub gloss: String,
}

/// Why a thesaurus file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThesaurusError {
    message: &'static str,
}

impl std::fmt::Display for ThesaurusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message)
    }
}

impl std::error::Error for ThesaurusError {}

/// Headword index. The stub has no entries.
#[derive(Debug, Clone, Default)]
pub struct ThesaurusIndex {
    by_lemma: HashMap<String, Vec<Sense>>,
}

impl ThesaurusIndex {
    pub fn empty() -> Self {
        Self {
            by_lemma: HashMap::new(),
        }
    }

    pub fn from_path(_path: &Path) -> Result<Self, ThesaurusError> {
        Err(ThesaurusError {
            message: "thesaurus is not loaded",
        })
    }

    pub fn from_json_str(_json: &str) -> Result<Self, ThesaurusError> {
        Err(ThesaurusError {
            message: "thesaurus is not loaded",
        })
    }

    pub fn search(&self, query: &str, filter: &CandidateFilter, limit: usize) -> SearchResult {
        let _ = (self.by_lemma.len(), filter, limit);
        SearchResult {
            candidates: Vec::new(),
            total_before_limit: 0,
            query_normalized: query.to_string(),
        }
    }
}

/// Pattern over entry cells. `_` or `.` is a blank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    cells: Vec<Option<char>>,
}

/// Why `Pattern::parse` rejected a string. The stub parser accepts every string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternError;

impl std::fmt::Display for PatternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid pattern")
    }
}

impl std::error::Error for PatternError {}

impl Pattern {
    pub fn parse(s: &str) -> Result<Pattern, PatternError> {
        let cells = s
            .chars()
            .map(|ch| match ch {
                '_' | '.' => None,
                other => Some(other.to_ascii_uppercase()),
            })
            .collect();
        Ok(Pattern { cells })
    }

    pub fn from_cells(cells: &[Option<char>]) -> Pattern {
        Pattern {
            cells: cells.to_vec(),
        }
    }

    pub fn matches(&self, word: &str) -> bool {
        let letters: Vec<char> = word.chars().collect();
        if letters.len() != self.cells.len() {
            return false;
        }
        self.cells.iter().zip(letters).all(|(cell, ch)| match cell {
            None => true,
            Some(expected) => expected.eq_ignore_ascii_case(&ch),
        })
    }
}

#[derive(Debug, Clone)]
pub struct CandidateFilter {
    pub length: Option<u8>,
    pub pattern: Option<Pattern>,
    pub exclude: HashSet<String>,
    pub include_gloss_matches: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub word: String,
    pub sense_label: Option<String>,
    pub source: CandidateSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateSource {
    Synonym,
    GlossMatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub candidates: Vec<Candidate>,
    pub total_before_limit: usize,
    pub query_normalized: String,
}

/// Panel state held on the session. The first three filters and gloss matching default on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThesaurusPanel {
    pub open: bool,
    pub query: String,
    pub results: Option<SearchResult>,
    pub status: Option<String>,
    pub match_length: bool,
    pub match_pattern: bool,
    pub exclude_filled: bool,
    pub include_gloss: bool,
}

impl Default for ThesaurusPanel {
    fn default() -> Self {
        Self {
            open: false,
            query: String::new(),
            results: None,
            status: None,
            match_length: true,
            match_pattern: true,
            exclude_filled: true,
            include_gloss: true,
        }
    }
}
