//! Lexicon fixtures are bytes in this file. No download and no machine-wide dictionary.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use xword_core::lexicon::{check_hashes, load, production_pins, Lexicon, Pinned};
use xword_core::thesaurus::{CandidateFilter, ThesaurusIndex};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> Self {
        let n = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("xword-lexicon-{}-{nanos}-{n}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn load_fixture(xword: &str, dict: &str) -> (TempDir, Lexicon) {
    let dir = TempDir::new();
    std::fs::write(dir.path().join("xwordlist.dict"), xword).unwrap();
    std::fs::write(
        dir.path().join("dictionary.jsonl.gz"),
        gzip_bytes(dict.as_bytes()),
    )
    .unwrap();
    let lex = load(dir.path()).unwrap_or_else(|err| panic!("load: {err}"));
    (dir, lex)
}

fn assert_words(lex: &Lexicon, expected: &[(&str, u32, &str)]) {
    let got: Vec<(&str, u32, &str)> = lex
        .word_list()
        .words()
        .iter()
        .map(|word| {
            (
                word.text.as_str(),
                word.score,
                lex.clue(&word.text).unwrap_or(""),
            )
        })
        .collect();
    let expect: Vec<(&str, u32, &str)> = expected
        .iter()
        .copied()
        .map(|(word, score, clue)| (word, score, clue))
        .collect();
    assert_eq!(got, expect);
    assert_eq!(lex.word_list().dropped(), 0);
}

fn cache_text(words: &[(&str, u32, &str)]) -> String {
    let mut out = String::new();
    for (word, score, _) in words {
        out.push_str(word);
        out.push(';');
        out.push_str(&score.to_string());
        out.push('\n');
    }
    out
}

#[test]
fn empty_lexicon_has_no_words() {
    let lex = Lexicon::empty();
    assert!(lex.clue("FILM").is_none());
    assert!(lex.word_list().words().is_empty());
}

#[test]
fn sha256_helper_matches_known_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
}

#[test]
fn production_pins_reject_wrong_bytes_and_caller_digests_accept() {
    let pins = production_pins();
    assert_eq!(
        pins.xwordlist_sha256,
        "a945a839a5f1e6f48caf9c8de446e5cd85f3567d7f62afcf54c6b738e8906ff4"
    );
    assert_eq!(
        pins.dictionary_sha256,
        "688939ede847d453bdfa3579f77f359923723b6b76f18af4bb6ddafbe7759554"
    );

    let dir = TempDir::new();
    let xword = b"not-the-real-list\n";
    let dictionary = b"not-the-real-dictionary";
    std::fs::write(dir.path().join("xwordlist.dict"), xword).unwrap();
    std::fs::write(dir.path().join("dictionary.jsonl.gz"), dictionary).unwrap();
    // No LICENSE file. A missing unpinned hash is not a mismatch.

    let err = check_hashes(dir.path(), &pins).unwrap_err();
    assert_eq!(err.to_string(), "lexicon hash mismatch");

    let own = Pinned {
        xwordlist_sha256: sha256_hex(xword),
        dictionary_sha256: sha256_hex(dictionary),
    };
    assert!(check_hashes(dir.path(), &own).is_ok());

    let mut wrong = own.clone();
    let flip = if own.xwordlist_sha256.starts_with('0') {
        "1"
    } else {
        "0"
    };
    wrong.xwordlist_sha256.replace_range(0..1, flip);
    assert!(check_hashes(dir.path(), &wrong).is_err());
}

#[test]
fn load_keeps_both_sources_and_prefers_oewn_clue() {
    let dict = r#"{"id":"oewn-alpha","word":"alpha","pos":"noun","wordtype":null,"definition":"oewn alpha","examples":["An alpha."],"synset_id":"a","source":"oewn","base_word":null}
{"word":"alpha","pos":"noun","definition":"webster alpha","source":"webster1913","synset_id":null,"wordtype":"n.","examples":[],"base_word":null}
{"word":"beta","pos":"noun","definition":"webster beta","source":"webster1913","synset_id":null}
{"word":"gamma","pos":"noun","definition":"webster gamma","source":"webster1913","synset_id":null}
{"word":"gamma","pos":"noun","definition":"oewn gamma","source":"oewn","synset_id":"g"}
{"word":"Li Po","pos":"noun","definition":"a poet","source":"oewn","synset_id":"lipo"}
{"word":"Tex.","pos":"noun","definition":"a state","source":"oewn","synset_id":"tex"}
"#;
    let (dir, lex) = load_fixture(
        "alpha;10\nBETA;20\ngamma;30\nLIPO;40\nTEX;50\nLI PO;1\nAB;2\nA1B;3\n",
        dict,
    );
    let expected = [
        ("ALPHA", 10, "oewn alpha"),
        ("BETA", 20, "webster beta"),
        ("GAMMA", 30, "oewn gamma"),
        ("LIPO", 40, "a poet"),
        ("TEX", 50, "a state"),
    ];
    assert_words(&lex, &expected);
    assert_eq!(lex.clue("Tex."), Some("a state"));
    assert_eq!(lex.clue("Li Po"), Some("a poet"));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("fill-cache.txt")).unwrap(),
        cache_text(&expected)
    );
    // "Li Po" has a space, so the grouped sense keeps no single-token lemma.
    assert_eq!(
        std::fs::read_to_string(dir.path().join("thesaurus.json")).unwrap(),
        r#"{"senses":[{"rank":1,"label":"noun","lemmas":["alpha"],"gloss":"oewn alpha"},{"rank":2,"label":"noun","lemmas":["alpha"],"gloss":"webster alpha"},{"rank":3,"label":"noun","lemmas":["beta"],"gloss":"webster beta"},{"rank":4,"label":"noun","lemmas":["gamma"],"gloss":"webster gamma"},{"rank":5,"label":"noun","lemmas":["gamma"],"gloss":"oewn gamma"},{"rank":6,"label":"noun","lemmas":[],"gloss":"a poet"},{"rank":7,"label":"noun","lemmas":["tex"],"gloss":"a state"}]}"#
    );
}

#[test]
fn ery_rows_are_removed_when_the_dictionary_is_read() {
    let dict = r#"{"word":"ery","pos":"noun","definition":"A dish of anything fried.","source":"webster1913","synset_id":null}
{"word":"ery","pos":"noun","definition":"A state of excitement; as, to be in a fry.","source":"webster1913","synset_id":null}
{"word":"fry","pos":"noun","definition":"The young of any fish.","source":"oewn","synset_id":"fry"}
{"word":"eryngo","pos":"noun","definition":"a plant","source":"oewn","synset_id":"eryngo"}
"#;
    let (dir, lex) = load_fixture("ERY;30\nFRY;80\nERYNGO;40\nERYS;10\n", dict);
    assert!(lex.clue("ERY").is_none());
    assert!(lex.clue("ERYS").is_none());
    assert_words(
        &lex,
        &[
            ("FRY", 80, "The young of any fish."),
            ("ERYNGO", 40, "a plant"),
        ],
    );
    let thesaurus = std::fs::read_to_string(dir.path().join("thesaurus.json")).unwrap();
    assert!(!thesaurus.contains("\"ery\""));
    assert!(thesaurus.contains("\"fry\""));
    assert!(thesaurus.contains("\"eryngo\""));
}

#[test]
fn noun_plural_uses_stem_clue_with_prefix() {
    let dict = r#"{"word":"film","pos":"noun","definition":"a movie","source":"oewn","synset_id":"fn"}
{"word":"film","pos":"verb","definition":"to record","source":"oewn","synset_id":"fv"}
{"word":"pony","pos":"noun","definition":"a small horse","source":"oewn","synset_id":"pony"}
{"word":"fox","pos":"noun","definition":"a canine","source":"oewn","synset_id":"fox"}
{"word":"abduct","pos":"verb","definition":"to kidnap","source":"oewn","synset_id":null}
{"word":"babies","pos":"noun","definition":"infants","source":"oewn","synset_id":null}
{"word":"ally","pos":"adjective","definition":"joined","source":"oewn","synset_id":"ally"}
{"word":"alli","pos":"noun","definition":"a stem","source":"oewn","synset_id":"alli"}
{"word":"glas","pos":"noun","definition":"a shard","source":"oewn","synset_id":"glas"}
{"word":"bu","pos":"noun","definition":"a syllable","source":"oewn","synset_id":"bu"}
{"word":"cat","pos":"verb","definition":"to yowl","source":"oewn","synset_id":"cat-v"}
{"word":"cat","pos":"noun","definition":"a feline","source":"webster1913","synset_id":null}
{"word":"aah","pos":"interjection","definition":"a cry","source":"oewn","synset_id":"aah"}
{"word":"be","pos":"noun","definition":"a letter","source":"oewn","synset_id":"be"}
{"word":"abcdefghijklmno","pos":"noun","definition":"fifteen","source":"oewn","synset_id":"n15"}
{"word":"abcdefghijklmnop","pos":"noun","definition":"sixteen","source":"oewn","synset_id":"n16"}
"#;
    let (dir, lex) = load_fixture(
        "film;80\nFILMS;70\nPONY;30\nponies;20\nFOX;15\nFOXES;14\nABDUCT;12\nABDUCTS;11\nBABIES;10\nALLIES;9\nGLASS;8\nBUS;7\nCAT;16\nCATS;6\nFILM;1\nAAHS;5\nBEES;2\nABCDEFGHIJKLMNO;4\nABCDEFGHIJKLMNOP;3\n",
        dict,
    );
    let expected = [
        ("FILM", 80, "a movie"),
        ("FILMS", 70, "Plural. a movie"),
        ("PONY", 30, "a small horse"),
        ("PONIES", 20, "Plural. a small horse"),
        ("FOX", 15, "a canine"),
        ("FOXES", 14, "Plural. a canine"),
        ("ABDUCT", 12, "to kidnap"),
        ("BABIES", 10, "infants"),
        ("ALLIES", 9, "Plural. a stem"),
        ("CAT", 16, "to yowl"),
        ("CATS", 6, "Plural. to yowl"),
        ("ABCDEFGHIJKLMNO", 4, "fifteen"),
    ];
    assert_words(&lex, &expected);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("fill-cache.txt")).unwrap(),
        cache_text(&expected)
    );
    let thesaurus = std::fs::read_to_string(dir.path().join("thesaurus.json")).unwrap();
    for sense in [
        r#"{"rank":1,"label":"noun","lemmas":["film","films"],"gloss":"a movie"}"#,
        r#"{"rank":3,"label":"noun","lemmas":["ponies","pony"],"gloss":"a small horse"}"#,
        r#"{"rank":4,"label":"noun","lemmas":["fox","foxes"],"gloss":"a canine"}"#,
        r#"{"rank":8,"label":"noun","lemmas":["alli","allies"],"gloss":"a stem"}"#,
        r#"{"rank":11,"label":"verb","lemmas":["cat","cats"],"gloss":"to yowl"}"#,
    ] {
        assert!(thesaurus.contains(sense), "{sense}");
    }
    for absent in [
        "ABDUCTS",
        "GLASS",
        "BUS",
        "AAHS",
        "BEES",
        "ABCDEFGHIJKLMNOP",
    ] {
        assert!(lex.clue(absent).is_none(), "{absent}");
    }
}

#[test]
fn plural_gloss_search_finds_the_entry_length() {
    let dict = r#"{"word":"gam","pos":"noun","definition":"a herd of whales","source":"oewn","synset_id":"gam"}
{"word":"school","pos":"noun","definition":"a group of pupils","source":"oewn","synset_id":"pod"}
{"word":"pod","pos":"noun","definition":"a herd of whales","source":"oewn","synset_id":"pod"}
"#;
    let (dir, lex) = load_fixture(
        "GAM;40\nGAMS;40\nPOD;90\nPODS;80\nSCHOOL;10\n",
        dict,
    );
    assert_eq!(lex.clue("GAMS"), Some("Plural. a herd of whales"));
    assert_eq!(lex.clue("POD"), Some("a herd of whales"));
    assert_eq!(lex.clue("PODS"), Some("Plural. a herd of whales"));
    let index = ThesaurusIndex::from_path(&dir.path().join("thesaurus.json")).unwrap();
    assert_eq!(
        search_words(&index, "a herd of whales", 4),
        ["gams", "pods"]
    );
    assert_eq!(
        search_words(&index, "Plural. a herd of whales", 4),
        ["gams", "pods"]
    );
    assert_eq!(search_words(&index, "a herd of whales", 3), ["gam", "pod"]);
}

fn search_words(index: &ThesaurusIndex, query: &str, length: u8) -> Vec<String> {
    index
        .search(query, &length_filter(length), 50)
        .candidates
        .into_iter()
        .map(|candidate| candidate.word)
        .collect()
}

fn length_filter(length: u8) -> CandidateFilter {
    CandidateFilter {
        length: Some(length),
        pattern: None,
        exclude: HashSet::new(),
        include_gloss_matches: true,
    }
}

#[test]
fn oewn_synset_is_one_sense_and_webster_null_is_its_own() {
    let dict = r#"{"id":"oewn-happy","word":"Happy","pos":"adjective","wordtype":null,"definition":"enjoying pleasure","examples":["I am glad."],"synset_id":"s1","source":"oewn","base_word":null}
{"word":"glad","pos":"adjective","definition":"feeling glad","source":"oewn","synset_id":"s1"}
{"word":"light-hearted","pos":"adjective","definition":"blithe","source":"oewn","synset_id":"s1"}
{"word":"good humor","pos":"noun","definition":"a mood","source":"oewn","synset_id":"s1"}
{"word":"joy","pos":"noun","definition":"a delight","source":"webster1913","synset_id":null}
{"word":"hmm","pos":null,"definition":"a sound","source":"oewn","synset_id":null}
{"word":"well-known","pos":"adjective","definition":"famous","source":"webster1913","synset_id":null}
"#;
    let (dir, lex) = load_fixture("", dict);
    assert!(lex.word_list().words().is_empty());
    assert_eq!(
        std::fs::read_to_string(dir.path().join("fill-cache.txt")).unwrap(),
        ""
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("thesaurus.json")).unwrap(),
        r#"{"senses":[{"rank":1,"label":"adjective","lemmas":["glad","happy"],"gloss":"enjoying pleasure"},{"rank":5,"label":"noun","lemmas":["joy"],"gloss":"a delight"},{"rank":6,"label":"","lemmas":["hmm"],"gloss":"a sound"},{"rank":7,"label":"adjective","lemmas":["wellknown"],"gloss":"famous"}]}"#
    );
}

#[test]
fn load_rejects_invalid_gzip() {
    let dir = TempDir::new();
    std::fs::write(dir.path().join("xwordlist.dict"), b"").unwrap();
    std::fs::write(dir.path().join("dictionary.jsonl.gz"), b"not gzip").unwrap();
    match load(dir.path()) {
        Err(err) => assert_eq!(err.to_string(), "invalid dictionary gzip"),
        Ok(_) => panic!("expected invalid gzip"),
    }
}

#[test]
fn load_rejects_invalid_dictionary_json() {
    let dir = TempDir::new();
    std::fs::write(dir.path().join("xwordlist.dict"), b"").unwrap();
    std::fs::write(
        dir.path().join("dictionary.jsonl.gz"),
        gzip_bytes(b"not json\n"),
    )
    .unwrap();
    match load(dir.path()) {
        Err(err) => assert_eq!(err.to_string(), "invalid dictionary row"),
        Ok(_) => panic!("expected invalid dictionary row"),
    }
}

#[test]
fn load_rejects_a_missing_dictionary() {
    let dir = TempDir::new();
    std::fs::write(dir.path().join("xwordlist.dict"), b"").unwrap();
    match load(dir.path()) {
        Err(err) => assert_eq!(err.to_string(), "missing lexicon file"),
        Ok(_) => panic!("expected missing dictionary"),
    }
}

fn gzip_bytes(plain: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(plain.len() + 32);
    out.extend_from_slice(&[0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff]);
    let mut start = 0;
    loop {
        let end = (start + 65535).min(plain.len());
        let last = end == plain.len();
        out.push(if last { 1 } else { 0 });
        let len = (end - start) as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(&plain[start..end]);
        if last {
            break;
        }
        start = end;
    }
    out.extend_from_slice(&crc32(plain).to_le_bytes());
    out.extend_from_slice(&(plain.len() as u32).to_le_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if crc & 1 == 1 {
                crc = (crc >> 1) ^ 0xedb8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn sha256_hex(message: &[u8]) -> String {
    let mut state = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut data = message.to_vec();
    let bit_len = (message.len() as u64).wrapping_mul(8);
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());

    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    for chunk in data.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut hex = String::with_capacity(64);
    for word in state {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}
