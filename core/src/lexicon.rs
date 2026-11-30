//! Lexicon pins, clue cache, and thesaurus export. No network.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Read;
use std::path::Path;

use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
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
        let key = normalize_upper(word);
        self.clues.get(&key).map(String::as_str)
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
///
/// License files have no pinned digest. A missing license is not a mismatch.
pub fn check_hashes(dir: &Path, pins: &Pinned) -> Result<(), LexiconError> {
    let xwordlist = hash_file(&dir.join("xwordlist.dict"))?;
    let dictionary = hash_file(&dir.join("dictionary.jsonl.gz"))?;
    if xwordlist != pins.xwordlist_sha256 || dictionary != pins.dictionary_sha256 {
        return Err(LexiconError::message("lexicon hash mismatch"));
    }
    Ok(())
}

/// Gunzips `dictionary.jsonl.gz`, writes `fill-cache.txt` and `thesaurus.json`,
/// and returns the clue cache plus the fill word list.
pub fn load(dir: &Path) -> Result<Lexicon, LexiconError> {
    let dictionary = read_gzip(&dir.join("dictionary.jsonl.gz"))?;
    let (heads, thesaurus) = ingest_dictionary(&dictionary)?;
    let list_text = read_text(&dir.join("xwordlist.dict"))?;
    let (cache, clues) = build_fill(&list_text, &heads);
    write_bytes(&dir.join("fill-cache.txt"), cache.as_bytes())?;
    write_json(&dir.join("thesaurus.json"), &thesaurus)?;
    Ok(Lexicon {
        words: WordList::parse(&cache),
        clues,
    })
}

#[derive(Deserialize)]
struct RawRow {
    word: String,
    #[serde(default)]
    pos: Option<String>,
    #[serde(default)]
    definition: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    synset_id: Option<String>,
}

#[derive(Default)]
struct HeadAcc {
    first_any: Option<String>,
    first_oewn: Option<String>,
    noun: bool,
}

struct Headword {
    clue: String,
    noun: bool,
}

impl HeadAcc {
    fn into_head(self) -> Headword {
        Headword {
            clue: self.first_oewn.or(self.first_any).unwrap_or_default(),
            noun: self.noun,
        }
    }
}

#[derive(Serialize)]
struct SenseOut {
    rank: u64,
    label: String,
    lemmas: BTreeSet<String>,
    gloss: String,
}

#[derive(Serialize)]
struct ThesaurusFile {
    senses: Vec<SenseOut>,
}

fn ingest_dictionary(
    text: &str,
) -> Result<(HashMap<String, Headword>, ThesaurusFile), LexiconError> {
    let mut accs: HashMap<String, HeadAcc> = HashMap::new();
    let mut senses = Vec::new();
    let mut groups: HashMap<String, usize> = HashMap::new();
    let mut row_number = 0u64;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let row: RawRow = serde_json::from_str(line)
            .map_err(|_| LexiconError::message("invalid dictionary row"))?;
        row_number += 1;
        observe_head(&mut accs, &row);
        observe_sense(&mut senses, &mut groups, row_number, &row);
    }
    let heads = accs
        .into_iter()
        .map(|(key, acc)| (key, acc.into_head()))
        .collect();
    Ok((heads, ThesaurusFile { senses }))
}

fn observe_head(accs: &mut HashMap<String, HeadAcc>, row: &RawRow) {
    let key = normalize_upper(&row.word);
    if key.is_empty() {
        return;
    }
    let definition = row.definition.clone().unwrap_or_default();
    let acc = accs.entry(key).or_default();
    if acc.first_any.is_none() {
        acc.first_any = Some(definition.clone());
    }
    if row.source.as_deref() == Some("oewn") && acc.first_oewn.is_none() {
        acc.first_oewn = Some(definition);
    }
    if row.pos.as_deref() == Some("noun") {
        acc.noun = true;
    }
}

fn observe_sense(
    senses: &mut Vec<SenseOut>,
    groups: &mut HashMap<String, usize>,
    rank: u64,
    row: &RawRow,
) {
    let label = row.pos.clone().unwrap_or_default();
    let gloss = row.definition.clone().unwrap_or_default();
    if row.source.as_deref() == Some("oewn") {
        if let Some(id) = row.synset_id.as_ref().filter(|id| !id.is_empty()) {
            if let Some(&index) = groups.get(id) {
                if let Some(lemma) = single_token_lemma(&row.word) {
                    senses[index].lemmas.insert(lemma);
                }
                return;
            }
            groups.insert(id.clone(), senses.len());
            let mut lemmas = BTreeSet::new();
            if let Some(lemma) = single_token_lemma(&row.word) {
                lemmas.insert(lemma);
            }
            senses.push(SenseOut {
                rank,
                label,
                lemmas,
                gloss,
            });
            return;
        }
    }
    let mut lemmas = BTreeSet::new();
    if let Some(lemma) = headword_lemma(&row.word) {
        lemmas.insert(lemma);
    }
    senses.push(SenseOut {
        rank,
        label,
        lemmas,
        gloss,
    });
}

fn build_fill(text: &str, heads: &HashMap<String, Headword>) -> (String, HashMap<String, String>) {
    let mut cache = String::new();
    let mut clues = HashMap::new();
    let mut seen = HashSet::new();
    for line in text.lines() {
        let Some((word, score)) = parse_list_line(line) else {
            continue;
        };
        if !seen.insert(word.clone()) {
            continue;
        }
        let clue = if let Some(head) = heads.get(&word) {
            head.clue.clone()
        } else if let Some(clue) = plural_clue(&word, heads) {
            clue
        } else {
            continue;
        };
        cache.push_str(&word);
        cache.push(';');
        cache.push_str(&score.to_string());
        cache.push('\n');
        clues.insert(word, clue);
    }
    (cache, clues)
}

/// `A`–`Z` token and score. Digits, spaces, and other non-letters are dropped.
fn parse_list_line(line: &str) -> Option<(String, u32)> {
    let (word, score) = line.split_once(';')?;
    let word = word.trim().to_ascii_uppercase();
    if !(3..=15).contains(&word.len()) || !word.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return None;
    }
    let score = score.trim().parse::<u32>().ok()?;
    Some((word, score))
}

fn plural_clue(word: &str, heads: &HashMap<String, Headword>) -> Option<String> {
    let stem = noun_stem(word, heads)?;
    Some(format!("Plural. {}", stem.clue))
}

/// First noun stem among the D-1 gates. A miss, or a non-noun, tries the next gate.
fn noun_stem<'a>(word: &str, heads: &'a HashMap<String, Headword>) -> Option<&'a Headword> {
    let len = word.len();
    if len >= 5 && word.ends_with("IES") {
        if let Some(head) = noun_head(heads, &format!("{}Y", &word[..len - 3])) {
            return Some(head);
        }
    }
    if len >= 5 && word.ends_with("ES") {
        if let Some(head) = noun_head(heads, &word[..len - 2]) {
            return Some(head);
        }
    }
    if len >= 4 && word.ends_with('S') && !word.ends_with("SS") {
        if let Some(head) = noun_head(heads, &word[..len - 1]) {
            return Some(head);
        }
    }
    None
}

fn noun_head<'a>(heads: &'a HashMap<String, Headword>, stem: &str) -> Option<&'a Headword> {
    heads.get(stem).filter(|head| head.noun)
}

/// Uppercase, then delete every character that is not `A`–`Z`.
fn normalize_upper(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() {
            out.push(ch.to_ascii_uppercase());
        }
    }
    out
}

fn normalize_lower(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

fn single_token_lemma(word: &str) -> Option<String> {
    if word.contains(' ') || word.contains('-') {
        return None;
    }
    headword_lemma(word)
}

fn headword_lemma(word: &str) -> Option<String> {
    let lemma = normalize_lower(word);
    if lemma.is_empty() {
        None
    } else {
        Some(lemma)
    }
}

fn read_text(path: &Path) -> Result<String, LexiconError> {
    std::fs::read_to_string(path).map_err(|_| LexiconError::message("missing lexicon file"))
}

fn read_gzip(path: &Path) -> Result<String, LexiconError> {
    let file =
        std::fs::File::open(path).map_err(|_| LexiconError::message("missing lexicon file"))?;
    let mut decoder = GzDecoder::new(file);
    let mut text = String::new();
    decoder
        .read_to_string(&mut text)
        .map_err(|_| LexiconError::message("invalid dictionary gzip"))?;
    Ok(text)
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), LexiconError> {
    std::fs::write(path, bytes).map_err(|_| LexiconError::message("could not write lexicon cache"))
}

fn write_json(path: &Path, thesaurus: &ThesaurusFile) -> Result<(), LexiconError> {
    let file = std::fs::File::create(path)
        .map_err(|_| LexiconError::message("could not write lexicon cache"))?;
    serde_json::to_writer(file, thesaurus)
        .map_err(|_| LexiconError::message("could not write lexicon cache"))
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
