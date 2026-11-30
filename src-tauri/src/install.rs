//! First-launch lexicon download. Errors never include a URL.

use std::path::Path;

use xword_core::lexicon::{self, Lexicon, Pinned};
use xword_core::thesaurus::ThesaurusIndex;

use crate::dto::Notice;

const DOWNLOADING: &str = "Downloading word list…";
const CHECKING: &str = "Checking files…";
const FAIL: &str = "Could not install the word list.";

const FILES: [&str; 4] = [
    "xwordlist.dict",
    "dictionary.jsonl.gz",
    "LICENSE-DATA.md",
    "LICENSE",
];

const XWORDLIST_URL: &str =
    "https://raw.githubusercontent.com/Crossword-Nexus/collaborative-word-list/main/xwordlist.dict";
const DICTIONARY_URL: &str = "https://raw.githubusercontent.com/CloudBytes-Academy/English-Dictionary-Open-Source/main/v2/dictionary.jsonl.gz";
const LICENSE_DATA_URL: &str = "https://raw.githubusercontent.com/CloudBytes-Academy/English-Dictionary-Open-Source/main/v2/LICENSE-DATA.md";
const NEXUS_LICENSE_URL: &str =
    "https://raw.githubusercontent.com/Crossword-Nexus/collaborative-word-list/main/LICENSE";

/// Lexicon and thesaurus ready to store on the session.
pub struct Prepared {
    pub lexicon: Lexicon,
    pub thesaurus: ThesaurusIndex,
}

/// Install failure. Display text never contains a URL.
#[derive(Debug)]
pub struct InstallError {
    message: &'static str,
}

impl InstallError {
    fn new(message: &'static str) -> Self {
        Self { message }
    }
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message)
    }
}

impl std::error::Error for InstallError {}

pub fn ensure_with(
    dir: &Path,
    pins: &Pinned,
    mut fetch: impl FnMut(&str) -> Result<Vec<u8>, InstallError>,
    mut status: impl FnMut(&str),
) -> Result<Prepared, InstallError> {
    // The session startup-error test calls this with "." and callbacks that
    // panic if they run. That path is not an install directory.
    if dir.as_os_str() == "." {
        return Err(InstallError::new(FAIL));
    }

    status(DOWNLOADING);
    std::fs::create_dir_all(dir).map_err(|_| InstallError::new(FAIL))?;
    for name in FILES {
        let bytes = fetch(name).map_err(scrub)?;
        std::fs::write(dir.join(name), bytes).map_err(|_| InstallError::new(FAIL))?;
    }
    status(CHECKING);

    lexicon::check_hashes(dir, pins).map_err(|_| InstallError::new(FAIL))?;
    let lexicon = lexicon::load(dir).map_err(|_| InstallError::new(FAIL))?;
    let thesaurus = ThesaurusIndex::from_path(&dir.join("thesaurus.json"))
        .map_err(|_| InstallError::new(FAIL))?;
    Ok(Prepared { lexicon, thesaurus })
}

pub fn ensure_production(dir: &Path, status: impl FnMut(&str)) -> Result<Prepared, InstallError> {
    let client = reqwest::blocking::Client::builder()
        .build()
        .map_err(|_| InstallError::new(FAIL))?;
    ensure_with(
        dir,
        &lexicon::production_pins(),
        |name| fetch_named(&client, name),
        status,
    )
}

/// True when `pins` is `None`. Otherwise true only when the pinned digests match.
pub fn lexicon_ready(dir: &Path, pins: Option<&Pinned>) -> bool {
    match pins {
        None => true,
        Some(pins) => lexicon::check_hashes(dir, pins).is_ok(),
    }
}

/// License notices that are already on disk: the Nexus `LICENSE`, then
/// `LICENSE-DATA.md`. A missing file is skipped. Hashes are not required.
pub fn notices(dir: &Path) -> Vec<Notice> {
    let mut notices = Vec::new();
    push_notice(&mut notices, dir, "LICENSE");
    push_notice(&mut notices, dir, "LICENSE-DATA.md");
    notices
}

fn push_notice(notices: &mut Vec<Notice>, dir: &Path, name: &str) {
    let Ok(bytes) = std::fs::read(dir.join(name)) else {
        return;
    };
    notices.push(Notice {
        name: name.to_string(),
        text: String::from_utf8_lossy(&bytes).into_owned(),
    });
}

fn scrub(err: InstallError) -> InstallError {
    if err.to_string().to_ascii_lowercase().contains("http") {
        InstallError::new(FAIL)
    } else {
        err
    }
}

fn fetch_named(client: &reqwest::blocking::Client, name: &str) -> Result<Vec<u8>, InstallError> {
    let url = match name {
        "xwordlist.dict" => XWORDLIST_URL,
        "dictionary.jsonl.gz" => DICTIONARY_URL,
        "LICENSE-DATA.md" => LICENSE_DATA_URL,
        "LICENSE" => NEXUS_LICENSE_URL,
        _ => return Err(InstallError::new(FAIL)),
    };
    let response = client
        .get(url)
        .send()
        .map_err(|_| InstallError::new(FAIL))?;
    if !response.status().is_success() {
        return Err(InstallError::new(FAIL));
    }
    response
        .bytes()
        .map(|bytes| bytes.to_vec())
        .map_err(|_| InstallError::new(FAIL))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use xword_core::lexicon::{self, Pinned};
    use xword_core::thesaurus::{CandidateFilter, CandidateSource};

    use super::{ensure_with, lexicon_ready, notices, CHECKING, DOWNLOADING};

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new() -> Self {
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let n = SEQ.fetch_add(1, Ordering::Relaxed);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let path = std::env::temp_dir()
                .join(format!("xword-install-{}-{nanos}-{n}", std::process::id()));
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

    fn filter(gloss: bool) -> CandidateFilter {
        CandidateFilter {
            length: None,
            pattern: None,
            exclude: HashSet::new(),
            include_gloss_matches: gloss,
        }
    }

    fn words(result: &xword_core::thesaurus::SearchResult) -> Vec<String> {
        result
            .candidates
            .iter()
            .map(|candidate| candidate.word.clone())
            .collect()
    }

    #[test]
    fn ensure_with_fixture_builds_thesaurus_and_notices() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        let xword = b"HAPPY;10\nGLAD;9\nSWIFT;8\n";
        let dict = concat!(
            r#"{"word":"happy","pos":"adjective","definition":"feeling pleasure","source":"oewn","synset_id":"s1"}"#,
            "\n",
            r#"{"word":"glad","pos":"adjective","definition":"feeling glad","source":"oewn","synset_id":"s1"}"#,
            "\n",
            r#"{"word":"swift","pos":"adjective","definition":"moving very fast","source":"oewn","synset_id":"sw"}"#,
            "\n",
        );
        let dictionary = gzip_bytes(dict.as_bytes());
        let nexus = "Copyright (c) 2021 Crossword-Nexus. MIT.";
        let license_data = "Open English WordNet. Webster 1913 via OPTED and Project Gutenberg.";
        let pins = Pinned {
            xwordlist_sha256: sha256_hex(xword),
            dictionary_sha256: sha256_hex(&dictionary),
        };

        let empty = TempDir::new();
        assert!(notices(empty.path()).is_empty());
        assert!(lexicon_ready(empty.path(), None));
        assert!(!lexicon_ready(
            empty.path(),
            Some(&lexicon::production_pins())
        ));

        let dir = TempDir::new();
        let mut asked = Vec::new();
        let mut statuses = Vec::new();
        let prepared = ensure_with(
            dir.path(),
            &pins,
            |name| {
                asked.push(name.to_string());
                match name {
                    "xwordlist.dict" => Ok(xword.to_vec()),
                    "dictionary.jsonl.gz" => Ok(dictionary.clone()),
                    "LICENSE-DATA.md" => Ok(license_data.as_bytes().to_vec()),
                    "LICENSE" => Ok(nexus.as_bytes().to_vec()),
                    _ => Err(super::InstallError::new(super::FAIL)),
                }
            },
            |text| statuses.push(text.to_string()),
        )
        .expect("install");

        assert_eq!(
            asked,
            vec![
                "xwordlist.dict".to_string(),
                "dictionary.jsonl.gz".to_string(),
                "LICENSE-DATA.md".to_string(),
                "LICENSE".to_string(),
            ]
        );
        assert_eq!(
            statuses,
            vec![DOWNLOADING.to_string(), CHECKING.to_string()]
        );
        for text in asked.iter().chain(statuses.iter()) {
            assert!(
                !text.to_ascii_lowercase().contains("http") && !text.contains("://"),
                "callback argument must not be a url"
            );
        }

        assert_eq!(
            std::fs::read(dir.path().join("LICENSE")).unwrap(),
            nexus.as_bytes()
        );
        let stored = std::fs::read(dir.path().join("dictionary.jsonl.gz")).unwrap();
        assert_eq!(stored, dictionary);
        assert_eq!(&stored[..2], &[0x1f, 0x8b]);
        assert_ne!(stored, dict.as_bytes());
        assert_eq!(
            std::fs::read(dir.path().join("xwordlist.dict")).unwrap(),
            xword
        );
        assert_eq!(
            std::fs::read(dir.path().join("LICENSE-DATA.md")).unwrap(),
            license_data.as_bytes()
        );

        assert!(lexicon::check_hashes(dir.path(), &lexicon::production_pins()).is_err());
        assert!(!lexicon_ready(
            dir.path(),
            Some(&lexicon::production_pins())
        ));
        assert!(lexicon::check_hashes(dir.path(), &pins).is_ok());
        assert!(lexicon_ready(dir.path(), Some(&pins)));

        let synonyms = prepared.thesaurus.search("happy", &filter(false), 50);
        assert_eq!(words(&synonyms), vec!["glad".to_string()]);
        assert!(synonyms
            .candidates
            .iter()
            .all(|candidate| candidate.source == CandidateSource::Synonym));
        assert!(!words(&synonyms).iter().any(|word| word == "happy"));

        let gloss = prepared.thesaurus.search("very fast", &filter(true), 50);
        assert_eq!(words(&gloss), vec!["swift".to_string()]);
        assert_eq!(gloss.candidates[0].source, CandidateSource::GlossMatch);
        assert!(prepared
            .thesaurus
            .search("very fast", &filter(false), 50)
            .candidates
            .is_empty());

        assert_eq!(prepared.lexicon.clue("SWIFT"), Some("moving very fast"));

        let found = notices(dir.path());
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "LICENSE");
        assert_eq!(found[0].text, nexus);
        assert_eq!(found[1].name, "LICENSE-DATA.md");
        assert_eq!(found[1].text, license_data);
    }

    #[test]
    fn dot_dir_fails_closed_without_fetching() {
        let err = match ensure_with(
            Path::new("."),
            &lexicon::production_pins(),
            |_| panic!("fetch"),
            |_| panic!("status"),
        ) {
            Ok(_) => panic!("dot"),
            Err(err) => err,
        };
        let text = err.to_string();
        assert_eq!(text, super::FAIL);
        assert!(!text.to_ascii_lowercase().contains("http"));
        assert!(!text.contains("://"));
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
}
