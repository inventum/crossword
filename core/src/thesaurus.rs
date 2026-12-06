//! Thesaurus index. No `from_embedded`. No `anyhow`.

use std::collections::{HashMap, HashSet};
#[cfg(feature = "native-io")]
use std::path::Path;

use serde::Deserialize;

/// One sense in the install file.
///
/// `rank` on a loaded headword is that headword's 1-based order, not the
/// number stored in the file. `from_json_str` sorts by the stored number and
/// renumbers from 1.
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
    message: String,
}

impl ThesaurusError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ThesaurusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ThesaurusError {}

/// Shared synset. Rank lives on each headword, because the file rank is
/// renumbered per lemma.
#[derive(Debug, Clone)]
struct StoredSense {
    label: String,
    lemmas: Vec<String>,
    gloss: String,
}

#[derive(Debug, Clone, Copy)]
struct HeadRef {
    sense_id: u32,
    rank: u16,
}

/// Headword index. Synonyms resolve through `by_lemma`. Gloss hits resolve
/// through `gloss_index`. A query does not walk `senses`.
#[derive(Debug, Clone, Default)]
pub struct ThesaurusIndex {
    senses: Vec<StoredSense>,
    by_lemma: HashMap<String, Vec<HeadRef>>,
    gloss_index: HashMap<String, Vec<u32>>,
}

/// At most this many candidates leave `search`, whatever limit the caller passes.
const RESULT_CAP: usize = 50;

impl ThesaurusIndex {
    pub fn empty() -> Self {
        Self::default()
    }

    #[cfg(feature = "native-io")]
    pub fn from_path(path: &Path) -> Result<Self, ThesaurusError> {
        let json = std::fs::read_to_string(path)
            .map_err(|err| ThesaurusError::new(format!("could not read thesaurus file: {err}")))?;
        Self::from_json_str(&json)
    }

    pub fn from_json_str(json: &str) -> Result<Self, ThesaurusError> {
        let file: ThesaurusFile = serde_json::from_str(json)
            .map_err(|err| ThesaurusError::new(format!("invalid thesaurus json: {err}")))?;
        Self::from_file_senses(file.senses)
    }

    fn from_file_senses(file_senses: Vec<FileSense>) -> Result<Self, ThesaurusError> {
        let mut senses = Vec::new();
        let mut grouped: HashMap<String, Vec<(u64, usize, u32)>> = HashMap::new();

        for (seq, file_sense) in file_senses.into_iter().enumerate() {
            let lemmas = normalize_lemmas(file_sense.lemmas);
            if lemmas.is_empty() {
                continue;
            }
            let sense_id = u32::try_from(senses.len())
                .map_err(|_| ThesaurusError::new("too many thesaurus senses"))?;
            for lemma in &lemmas {
                grouped
                    .entry(lemma.clone())
                    .or_default()
                    .push((file_sense.rank, seq, sense_id));
            }
            senses.push(StoredSense {
                label: file_sense.label,
                lemmas,
                gloss: file_sense.gloss,
            });
        }

        let mut by_lemma = HashMap::with_capacity(grouped.len());
        for (lemma, mut refs) in grouped {
            refs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
            let head_refs = refs
                .into_iter()
                .enumerate()
                .map(|(index, (_, _, sense_id))| HeadRef {
                    sense_id,
                    rank: u16::try_from(index + 1).unwrap_or(u16::MAX),
                })
                .collect();
            by_lemma.insert(lemma, head_refs);
        }

        let mut gloss_index: HashMap<String, Vec<u32>> = HashMap::new();
        for (sense_id, sense) in senses.iter().enumerate() {
            let sense_id = sense_id as u32;
            for token in gloss_tokens(&sense.gloss) {
                gloss_index.entry(token).or_default().push(sense_id);
            }
        }
        for ids in gloss_index.values_mut() {
            ids.sort_unstable();
            ids.dedup();
        }

        Ok(Self {
            senses,
            by_lemma,
            gloss_index,
        })
    }

    pub fn search(&self, query: &str, filter: &CandidateFilter, limit: usize) -> SearchResult {
        let query_normalized = normalize_query(query);
        let tokens = gloss_tokens(gloss_query_text(query));
        let mut best: HashMap<String, Scored> = HashMap::new();

        if let Some(refs) = self.by_lemma.get(&query_normalized) {
            for href in refs {
                let Some(sense) = self.senses.get(href.sense_id as usize) else {
                    continue;
                };
                for lemma in &sense.lemmas {
                    if !passes(lemma, &query_normalized, filter) {
                        continue;
                    }
                    consider(
                        &mut best,
                        Scored {
                            word: lemma.clone(),
                            rank: href.rank,
                            label: sense.label.clone(),
                            source: CandidateSource::Synonym,
                        },
                    );
                }
            }
        }

        if filter.include_gloss_matches && !tokens.is_empty() {
            for sense_id in self.gloss_sense_ids(&tokens) {
                let Some(sense) = self.senses.get(sense_id as usize) else {
                    continue;
                };
                for lemma in &sense.lemmas {
                    if !passes(lemma, &query_normalized, filter) {
                        continue;
                    }
                    let rank = self
                        .by_lemma
                        .get(lemma)
                        .and_then(|refs| refs.iter().find(|href| href.sense_id == sense_id))
                        .map(|href| href.rank)
                        .unwrap_or(u16::MAX);
                    consider(
                        &mut best,
                        Scored {
                            word: lemma.clone(),
                            rank,
                            label: sense.label.clone(),
                            source: CandidateSource::GlossMatch,
                        },
                    );
                }
            }
        }

        let total_before_limit = best.len();
        let mut ranked: Vec<Scored> = best.into_values().collect();
        ranked.sort_by(|left, right| {
            source_ord(left.source)
                .cmp(&source_ord(right.source))
                .then(left.rank.cmp(&right.rank))
                .then(left.word.cmp(&right.word))
        });
        let cap = limit.min(RESULT_CAP);
        let candidates = ranked
            .into_iter()
            .take(cap)
            .map(|scored| Candidate {
                word: scored.word,
                sense_label: if scored.label.is_empty() {
                    None
                } else {
                    Some(scored.label)
                },
                source: scored.source,
            })
            .collect();

        SearchResult {
            candidates,
            total_before_limit,
            query_normalized,
        }
    }

    /// Sense ids whose gloss contains every token. Missing a token returns
    /// nothing. The walk is the intersection of those postings.
    fn gloss_sense_ids(&self, tokens: &[String]) -> Vec<u32> {
        let mut lists: Vec<&[u32]> = Vec::with_capacity(tokens.len());
        for token in tokens {
            match self.gloss_index.get(token) {
                Some(ids) => lists.push(ids.as_slice()),
                None => return Vec::new(),
            }
        }
        lists.sort_by_key(|ids| ids.len());
        let mut matched = lists[0].to_vec();
        for list in lists.into_iter().skip(1) {
            matched = intersect_sorted(&matched, list);
            if matched.is_empty() {
                break;
            }
        }
        matched
    }
}

struct Scored {
    word: String,
    rank: u16,
    label: String,
    source: CandidateSource,
}

fn source_ord(source: CandidateSource) -> u8 {
    match source {
        CandidateSource::Synonym => 0,
        CandidateSource::GlossMatch => 1,
    }
}

fn consider(best: &mut HashMap<String, Scored>, scored: Scored) {
    match best.get(&scored.word) {
        Some(previous) if !outranks(&scored, previous) => {}
        _ => {
            best.insert(scored.word.clone(), scored);
        }
    }
}

fn outranks(candidate: &Scored, current: &Scored) -> bool {
    (source_ord(candidate.source), candidate.rank) < (source_ord(current.source), current.rank)
}

fn passes(word: &str, query_key: &str, filter: &CandidateFilter) -> bool {
    if word == query_key || !word.bytes().all(|byte| byte.is_ascii_lowercase()) {
        return false;
    }
    if let Some(length) = filter.length {
        if word.len() != usize::from(length) {
            return false;
        }
    }
    if let Some(pattern) = &filter.pattern {
        if !pattern.matches(word) {
            return false;
        }
    }
    !filter
        .exclude
        .iter()
        .any(|item| item.eq_ignore_ascii_case(word))
}

fn normalize_lemmas(raw: Vec<String>) -> Vec<String> {
    let mut lemmas = Vec::new();
    let mut seen = HashSet::new();
    for lemma in raw {
        let Some(normalized) = normalize_lemma(&lemma) else {
            continue;
        };
        if seen.insert(normalized.clone()) {
            lemmas.push(normalized);
        }
    }
    lemmas
}

fn normalize_lemma(raw: &str) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphabetic() {
            out.push(ch.to_ascii_lowercase());
        } else {
            return None;
        }
    }
    Some(out)
}

/// Trimmed, lowercased query. Internal whitespace becomes a single `_`.
/// Characters other than letters, apostrophes, and hyphens are dropped.
fn normalize_query(query: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for ch in query.trim().chars() {
        if ch.is_ascii_alphabetic() || ch == '-' || ch == '\'' || ch == '’' {
            if gap && !out.is_empty() {
                out.push('_');
            }
            gap = false;
            if ch == '’' {
                out.push('\'');
            } else {
                out.push(ch.to_ascii_lowercase());
            }
        } else if ch.is_whitespace() && !out.is_empty() {
            gap = true;
        }
    }
    out
}

/// Clue text for a plural with no row of its own starts with `Plural. `.
/// That prefix is not part of the stem gloss, so it is not a required token.
fn gloss_query_text(query: &str) -> &str {
    let trimmed = query.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 7 && bytes[..7].eq_ignore_ascii_case(b"plural.") {
        let rest = trimmed[7..].trim_start();
        if !rest.is_empty() {
            return rest;
        }
    }
    trimmed
}

/// Lowercase `[a-z]` runs of length at least 2, in order, without duplicates.
fn gloss_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut seen = HashSet::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() {
            current.push(ch.to_ascii_lowercase());
            continue;
        }
        push_token(&mut current, &mut tokens, &mut seen);
    }
    push_token(&mut current, &mut tokens, &mut seen);
    tokens
}

fn push_token(current: &mut String, tokens: &mut Vec<String>, seen: &mut HashSet<String>) {
    if current.len() >= 2 && seen.insert(current.clone()) {
        tokens.push(std::mem::take(current));
    } else {
        current.clear();
    }
}

fn intersect_sorted(left: &[u32], right: &[u32]) -> Vec<u32> {
    let mut matched = Vec::new();
    let mut i = 0;
    let mut j = 0;
    while i < left.len() && j < right.len() {
        match left[i].cmp(&right[j]) {
            std::cmp::Ordering::Equal => {
                matched.push(left[i]);
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    matched
}

#[derive(Debug, Deserialize)]
struct ThesaurusFile {
    senses: Vec<FileSense>,
}

#[derive(Debug, Deserialize)]
struct FileSense {
    rank: u64,
    label: String,
    lemmas: Vec<String>,
    gloss: String,
}

/// Pattern over entry cells. `_` or `.` is a blank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    cells: Vec<Option<char>>,
}

/// Why `Pattern::parse` rejected a string.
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
        if s.is_empty() {
            return Err(PatternError);
        }
        let mut cells = Vec::with_capacity(s.len());
        for ch in s.chars() {
            match ch {
                '_' | '.' => cells.push(None),
                letter if letter.is_ascii_alphabetic() => {
                    cells.push(Some(letter.to_ascii_uppercase()));
                }
                _ => return Err(PatternError),
            }
        }
        Ok(Pattern { cells })
    }

    pub fn from_cells(cells: &[Option<char>]) -> Pattern {
        Pattern {
            cells: cells
                .iter()
                .map(|cell| {
                    cell.map(|ch| {
                        if ch.is_ascii_alphabetic() {
                            ch.to_ascii_uppercase()
                        } else {
                            ch
                        }
                    })
                })
                .collect(),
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
