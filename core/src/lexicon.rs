//! Lexicon pins, clue cache, and thesaurus export. No network.

use std::collections::HashMap;
#[cfg(feature = "native-io")]
use std::collections::{BTreeSet, HashSet};
#[cfg(feature = "native-io")]
use std::io::Read;
#[cfg(feature = "native-io")]
use std::path::Path;

#[cfg(feature = "native-io")]
use flate2::read::GzDecoder;
#[cfg(feature = "native-io")]
use serde::{Deserialize, Serialize};
#[cfg(feature = "native-io")]
use sha2::{Digest, Sha256};

use crate::wordlist::WordList;

const XWORDLIST_SHA256: &str = "a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4";
const DICTIONARY_SHA256: &str = "688939ede847d453bdfa3579f77f359923723b6b76f18af4bb6ddafbe7759554";

/// Headwords removed while reading `dictionary.jsonl.gz`.
/// `ERY` is Webster's `fry` with the leading F missing. The file on disk stays
/// the pinned download; these rows are not ingested.
#[cfg(feature = "native-io")]
const DROPPED_HEADWORDS: &[&str] = &["ERY"];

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
    #[cfg(feature = "native-io")]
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
#[cfg(feature = "native-io")]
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
#[cfg(feature = "native-io")]
pub fn load(dir: &Path) -> Result<Lexicon, LexiconError> {
    let dictionary = read_gzip(&dir.join("dictionary.jsonl.gz"))?;
    let (heads, mut thesaurus) = ingest_dictionary(&dictionary)?;
    let list_text = read_text(&dir.join("xwordlist.dict"))?;
    let (cache, clues, plurals) = build_fill(&list_text, &heads);
    attach_plurals(&mut thesaurus.senses, plurals);
    write_bytes(&dir.join("fill-cache.txt"), cache.as_bytes())?;
    write_json(&dir.join("thesaurus.json"), &thesaurus)?;
    Ok(Lexicon {
        words: WordList::parse(&cache),
        clues,
    })
}

#[cfg(feature = "native-io")]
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

#[cfg(feature = "native-io")]
#[derive(Default)]
struct HeadAcc {
    first_any: Option<String>,
    first_oewn: Option<String>,
    noun: bool,
}

#[cfg(feature = "native-io")]
struct Headword {
    clue: String,
    noun: bool,
}

/// A fill-list plural with no dictionary row. `gloss` is the stem clue, without the `Plural. ` prefix.
#[cfg(feature = "native-io")]
struct PluralLemma {
    plural: String,
    stem: String,
    gloss: String,
}

#[cfg(feature = "native-io")]
impl HeadAcc {
    fn into_head(self) -> Headword {
        Headword {
            clue: self.first_oewn.or(self.first_any).unwrap_or_default(),
            noun: self.noun,
        }
    }
}

#[cfg(feature = "native-io")]
#[derive(Serialize)]
struct SenseOut {
    rank: u64,
    label: String,
    lemmas: BTreeSet<String>,
    gloss: String,
}

#[cfg(feature = "native-io")]
#[derive(Serialize)]
struct ThesaurusFile {
    senses: Vec<SenseOut>,
}

#[cfg(feature = "native-io")]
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
        if dropped_headword(&row.word) {
            continue;
        }
        observe_head(&mut accs, &row);
        observe_sense(&mut senses, &mut groups, row_number, &row);
    }
    let heads = accs
        .into_iter()
        .map(|(key, acc)| (key, acc.into_head()))
        .collect();
    Ok((heads, ThesaurusFile { senses }))
}

#[cfg(feature = "native-io")]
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

#[cfg(feature = "native-io")]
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

#[cfg(feature = "native-io")]
fn build_fill(
    text: &str,
    heads: &HashMap<String, Headword>,
) -> (String, HashMap<String, String>, Vec<PluralLemma>) {
    let mut cache = String::new();
    let mut clues = HashMap::new();
    let mut plurals = Vec::new();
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
        } else if let Some((stem, head)) = noun_stem(&word, heads) {
            if !head.clue.is_empty() {
                plurals.push(PluralLemma {
                    plural: normalize_lower(&word),
                    stem: normalize_lower(&stem),
                    gloss: head.clue.clone(),
                });
            }
            format!("Plural. {}", head.clue)
        } else {
            continue;
        };
        cache.push_str(&word);
        cache.push(';');
        cache.push_str(&score.to_string());
        cache.push('\n');
        clues.insert(word, clue);
    }
    (cache, clues, plurals)
}

/// Puts each plural on the sense that supplied the stem clue. The length filter
/// can then keep `gams` when the gloss is indexed only on `gam`.
#[cfg(feature = "native-io")]
fn attach_plurals(senses: &mut Vec<SenseOut>, plurals: Vec<PluralLemma>) {
    if plurals.is_empty() {
        return;
    }
    let mut by_stem: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, sense) in senses.iter().enumerate() {
        for lemma in &sense.lemmas {
            by_stem.entry(lemma.clone()).or_default().push(index);
        }
    }
    let mut extra: HashMap<(String, String), (u64, BTreeSet<String>)> = HashMap::new();
    for plural in plurals {
        if plural.plural.is_empty() || plural.stem.is_empty() || plural.gloss.is_empty() {
            continue;
        }
        let mut attached = false;
        if let Some(ids) = by_stem.get(&plural.stem) {
            for &id in ids {
                if senses[id].gloss == plural.gloss {
                    senses[id].lemmas.insert(plural.plural.clone());
                    attached = true;
                }
            }
        }
        if attached {
            continue;
        }
        let rank = by_stem
            .get(&plural.stem)
            .and_then(|ids| ids.iter().map(|&id| senses[id].rank).min())
            .unwrap_or(u64::MAX);
        let slot = extra
            .entry((plural.stem.clone(), plural.gloss.clone()))
            .or_insert_with(|| {
                let mut lemmas = BTreeSet::new();
                lemmas.insert(plural.stem.clone());
                (rank, lemmas)
            });
        slot.1.insert(plural.plural);
    }
    let mut extra: Vec<_> = extra.into_iter().collect();
    extra.sort_by(|left, right| left.0.cmp(&right.0));
    for ((_, gloss), (rank, lemmas)) in extra {
        senses.push(SenseOut {
            rank,
            label: "noun".to_string(),
            lemmas,
            gloss,
        });
    }
}

/// `A`–`Z` token and score. Digits, spaces, and other non-letters are dropped.
#[cfg(feature = "native-io")]
fn parse_list_line(line: &str) -> Option<(String, u32)> {
    let (word, score) = line.split_once(';')?;
    let word = word.trim().to_ascii_uppercase();
    if !(3..=15).contains(&word.len()) || !word.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return None;
    }
    let score = score.trim().parse::<u32>().ok()?;
    Some((word, score))
}

/// First noun stem among the D-1 gates. A miss, or a non-noun, tries the next gate.
#[cfg(feature = "native-io")]
fn noun_stem<'a>(
    word: &str,
    heads: &'a HashMap<String, Headword>,
) -> Option<(String, &'a Headword)> {
    let len = word.len();
    if len >= 5 && word.ends_with("IES") {
        let stem = format!("{}Y", &word[..len - 3]);
        if let Some(head) = noun_head(heads, &stem) {
            return Some((stem, head));
        }
    }
    if len >= 5 && word.ends_with("ES") {
        let stem = word[..len - 2].to_string();
        if let Some(head) = noun_head(heads, &stem) {
            return Some((stem, head));
        }
    }
    if len >= 4 && word.ends_with('S') && !word.ends_with("SS") {
        let stem = word[..len - 1].to_string();
        if let Some(head) = noun_head(heads, &stem) {
            return Some((stem, head));
        }
    }
    None
}

#[cfg(feature = "native-io")]
fn noun_head<'a>(heads: &'a HashMap<String, Headword>, stem: &str) -> Option<&'a Headword> {
    heads.get(stem).filter(|head| head.noun)
}

#[cfg(feature = "native-io")]
fn dropped_headword(word: &str) -> bool {
    let key = normalize_upper(word);
    DROPPED_HEADWORDS.contains(&key.as_str())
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

#[cfg(feature = "native-io")]
fn normalize_lower(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

#[cfg(feature = "native-io")]
fn single_token_lemma(word: &str) -> Option<String> {
    if word.contains(' ') || word.contains('-') {
        return None;
    }
    headword_lemma(word)
}

#[cfg(feature = "native-io")]
fn headword_lemma(word: &str) -> Option<String> {
    let lemma = normalize_lower(word);
    if lemma.is_empty() {
        None
    } else {
        Some(lemma)
    }
}

#[cfg(feature = "native-io")]
fn read_text(path: &Path) -> Result<String, LexiconError> {
    std::fs::read_to_string(path).map_err(|_| LexiconError::message("missing lexicon file"))
}

#[cfg(feature = "native-io")]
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

#[cfg(feature = "native-io")]
fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), LexiconError> {
    std::fs::write(path, bytes).map_err(|_| LexiconError::message("could not write lexicon cache"))
}

#[cfg(feature = "native-io")]
fn write_json(path: &Path, thesaurus: &ThesaurusFile) -> Result<(), LexiconError> {
    let file = std::fs::File::create(path)
        .map_err(|_| LexiconError::message("could not write lexicon cache"))?;
    serde_json::to_writer(file, thesaurus)
        .map_err(|_| LexiconError::message("could not write lexicon cache"))
}

#[cfg(feature = "native-io")]
fn hash_file(path: &Path) -> Result<String, LexiconError> {
    let bytes = std::fs::read(path).map_err(|_| LexiconError::message("missing lexicon file"))?;
    Ok(sha256_hex(&bytes))
}

#[cfg(feature = "native-io")]
fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest.iter() {
        hex.push(hex_digit(byte >> 4));
        hex.push(hex_digit(byte & 0x0f));
    }
    hex
}

#[cfg(feature = "native-io")]
fn hex_digit(nibble: u8) -> char {
    char::from(b"0123456789abcdef"[nibble as usize])
}
