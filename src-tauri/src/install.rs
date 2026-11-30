//! Installer stub. `ensure_production` fails closed and its error text has no URL.

use std::path::Path;

use xword_core::lexicon::{self, Lexicon, Pinned};
use xword_core::thesaurus::ThesaurusIndex;

use crate::dto::Notice;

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
    fetch: impl FnMut(&str) -> Result<Vec<u8>, InstallError>,
    status: impl FnMut(&str),
) -> Result<Prepared, InstallError> {
    let _ = (dir, pins, fetch, status);
    Err(InstallError::new("Could not install the word list."))
}

pub fn ensure_production(
    dir: &Path,
    status: impl FnMut(&str),
) -> Result<Prepared, InstallError> {
    let _ = (dir, status);
    Err(InstallError::new("Could not install the word list."))
}

/// True when `pins` is `None`. Otherwise true only when the pinned digests match.
pub fn lexicon_ready(dir: &Path, pins: Option<&Pinned>) -> bool {
    match pins {
        None => true,
        Some(pins) => lexicon::check_hashes(dir, pins).is_ok(),
    }
}

/// License notices. Empty until the installer stores the license files.
pub fn notices(_dir: &Path) -> Vec<Notice> {
    Vec::new()
}
