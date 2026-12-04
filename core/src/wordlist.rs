//! Fill word list: `WORD;score` parsing and the `(length, position, letter)` index.

use std::cmp::Reverse;
use std::collections::HashMap;

/// Shortest word kept by the loader.
pub const MIN_LEN: usize = 3;
/// Longest word kept by the loader.
pub const MAX_LEN: usize = 15;

/// A kept entry: uppercase `A`-`Z` text and its list score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub score: u32,
}

/// Loaded word list with its index. Word ids are positions in file order after filtering.
pub struct WordList {
    words: Vec<Word>,
    by_len: Vec<Vec<u32>>,
    postings: HashMap<(usize, usize, u8), Vec<u32>>,
    dropped: usize,
}

impl WordList {
    /// Parses `WORD;score` lines. Lines that do not qualify are dropped and counted.
    pub fn parse(text: &str) -> WordList {
        let mut words = Vec::new();
        let mut dropped = 0;
        for line in text.lines() {
            match parse_line(line) {
                Some(word) => words.push(word),
                None => dropped += 1,
            }
        }

        let mut by_len: Vec<Vec<u32>> = vec![Vec::new(); MAX_LEN + 1];
        let mut postings: HashMap<(usize, usize, u8), Vec<u32>> = HashMap::new();
        for (id, word) in words.iter().enumerate() {
            let id = id as u32;
            let len = word.text.len();
            by_len[len].push(id);
            for (pos, &letter) in word.text.as_bytes().iter().enumerate() {
                postings.entry((len, pos, letter)).or_default().push(id);
            }
        }
        for list in by_len.iter_mut().chain(postings.values_mut()) {
            list.sort_by_key(|&id| (Reverse(words[id as usize].score), id));
        }

        WordList { words, by_len, postings, dropped }
    }

    /// All kept words, indexed by word id.
    pub fn words(&self) -> &[Word] {
        &self.words
    }

    /// The word with this id.
    pub fn word(&self, id: u32) -> &Word {
        &self.words[id as usize]
    }

    /// Number of lines dropped by the loader.
    pub fn dropped(&self) -> usize {
        self.dropped
    }

    /// Ids of all words of this length, best score first.
    pub fn by_length(&self, len: usize) -> &[u32] {
        match self.by_len.get(len) {
            Some(list) => list,
            None => &[],
        }
    }

    /// Ids of words of this length with `letter` at `pos`, best score first.
    pub fn postings(&self, len: usize, pos: usize, letter: u8) -> &[u32] {
        match self.postings.get(&(len, pos, letter)) {
            Some(list) => list,
            None => &[],
        }
    }
}

fn parse_line(line: &str) -> Option<Word> {
    let (text, score) = line.split_once(';')?;
    let score: u32 = score.parse().ok()?;
    let valid = (MIN_LEN..=MAX_LEN).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_uppercase());
    valid.then(|| Word { text: text.to_string(), score })
}
