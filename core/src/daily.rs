//! Precomputed daily bundle. No filesystem and no clock.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::Value;

use crate::grid;
use crate::puzzle::Puzzle;
use crate::puzzle_file::{self, PuzzleFile};

/// Calls to `puzzle_for_seed` for one date. A skipped seed does not count.
pub const SCAN_CALLS: u32 = 50;

/// `2026-12-05` is `20261205`.
pub fn date_seed(year: i32, month: u32, day: u32) -> u64 {
    let year = u64::try_from(year).unwrap_or(0);
    year * 10_000 + u64::from(month) * 100 + u64::from(day)
}

/// The seed for call number `call_index` in `0..SCAN_CALLS`.
///
/// Seeds in `reserved` are skipped and do not advance `call_index`.
/// `call_index >= SCAN_CALLS` returns `None`.
pub fn candidate_seed(origin: u64, reserved: &BTreeSet<u64>, call_index: u32) -> Option<u64> {
    if call_index >= SCAN_CALLS {
        return None;
    }
    let last = origin.saturating_add(u64::from(SCAN_CALLS) + reserved.len() as u64);
    let mut seed = origin;
    let mut index = 0u32;
    loop {
        if !reserved.contains(&seed) {
            if index == call_index {
                return Some(seed);
            }
            index = index.saturating_add(1);
        }
        if seed >= last || seed == u64::MAX {
            return None;
        }
        seed += 1;
    }
}

/// UTC calendar date `delta` days from `year-month-day`.
pub fn add_utc_days(year: i32, month: u32, day: u32, delta: i64) -> (i32, u32, u32) {
    civil_from_days(days_from_civil(year, month, day).saturating_add(delta))
}

/// UTC date of a Unix timestamp. The time of day is discarded.
pub fn utc_date(unix_secs: u64) -> (i32, u32, u32) {
    civil_from_days((unix_secs / 86_400) as i64)
}

pub fn format_date(year: i32, month: u32, day: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// Senses whose lemmas include an answer, compared as lowercase letters.
pub fn filter_thesaurus(json: &str, answers: &[impl AsRef<str>]) -> Result<Value, serde_json::Error> {
    let file: ThesaurusFile = serde_json::from_str(json)?;
    let wanted: Vec<String> = answers.iter().map(|answer| letters_lower(answer.as_ref())).collect();
    let senses: Vec<SenseOut> = file
        .senses
        .into_iter()
        .filter(|sense| {
            sense.lemmas.iter().any(|lemma| {
                let key = letters_lower(lemma);
                !key.is_empty() && wanted.iter().any(|answer| answer == &key)
            })
        })
        .collect();
    serde_json::to_value(ThesaurusFile { senses })
}

pub fn entry_answers(puzzle: &Puzzle) -> Vec<String> {
    let mut answers = Vec::new();
    for entry in grid::across_entries(puzzle) {
        answers.push(entry.answer);
    }
    for entry in grid::down_entries(puzzle) {
        answers.push(entry.answer);
    }
    answers
}

/// One published day. `puzzle` is a `PuzzleFile`. `thesaurus` is the filtered sense list.
#[derive(Debug, Clone, PartialEq, serde::Serialize, Deserialize)]
pub struct DailyFile {
    pub date: String,
    pub seed: u64,
    pub puzzle: PuzzleFile,
    pub thesaurus: Value,
}

pub fn bundle(
    date: &str,
    seed: u64,
    puzzle: &Puzzle,
    thesaurus_json: &str,
) -> Result<DailyFile, serde_json::Error> {
    let answers = entry_answers(puzzle);
    Ok(DailyFile {
        date: date.to_string(),
        seed,
        puzzle: puzzle_file::to_file(puzzle),
        thesaurus: filter_thesaurus(thesaurus_json, &answers)?,
    })
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, Deserialize)]
struct ThesaurusFile {
    senses: Vec<SenseOut>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, Deserialize)]
struct SenseOut {
    rank: u64,
    label: String,
    lemmas: Vec<String>,
    gloss: String,
}

fn letters_lower(text: &str) -> String {
    text.chars()
        .filter(|ch| ch.is_ascii_alphabetic())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let year = i64::from(year);
    let month = u64::from(month);
    let day = u64::from(day);
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + i64::try_from(doe).unwrap_or(0) - 719_468
}

/// Howard Hinnant's `civil_from_days`. `days` is the count since 1970-01-01.
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year as i32, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{self, apply_saved, progress_file};
    use crate::persist::{MarkName, PersistError};
    use crate::play::Mark;
    use crate::template::Dir;

    #[test]
    fn date_seed_packs_the_calendar_date() {
        assert_eq!(date_seed(2026, 12, 5), 20_261_205);
    }

    #[test]
    fn utc_epoch_and_month_boundary() {
        assert_eq!(utc_date(0), (1970, 1, 1));
        assert_eq!(add_utc_days(2026, 12, 31, 1), (2027, 1, 1));
        assert_eq!(add_utc_days(2026, 12, 5, 13), (2026, 12, 18));
        assert_eq!(format_date(2026, 12, 5), "2026-12-05");
    }

    #[test]
    fn skipped_seed_does_not_spend_a_call() {
        let reserved = BTreeSet::from([20_261_205]);
        assert_eq!(candidate_seed(20_261_205, &reserved, 0), Some(20_261_206));
        assert_eq!(candidate_seed(20_261_205, &reserved, 49), Some(20_261_255));
        assert_eq!(candidate_seed(20_261_205, &BTreeSet::new(), 0), Some(20_261_205));
        assert_eq!(candidate_seed(20_261_205, &BTreeSet::new(), 49), Some(20_261_254));
        assert_eq!(candidate_seed(20_261_205, &BTreeSet::new(), 50), None);
    }

    #[test]
    fn filter_matches_lowercase_lemmas_only() {
        let json = r#"{
            "senses": [
                {"rank": 1, "label": "noun", "lemmas": ["cat", "kitty"], "gloss": "a feline"},
                {"rank": 2, "label": "noun", "lemmas": ["CAT"], "gloss": "upper"},
                {"rank": 3, "label": "noun", "lemmas": ["dog"], "gloss": "a canine"}
            ]
        }"#;
        let kept = filter_thesaurus(json, &["CAT"]).unwrap();
        let lemmas = kept["senses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|sense| sense["lemmas"][0].as_str().unwrap().to_string())
            .collect::<Vec<_>>();
        assert_eq!(lemmas, ["cat", "CAT"]);
    }

    #[test]
    fn apply_saved_rejects_a_bad_digest_and_cursor() {
        let session = sample_session();
        let mut bad = progress_file(&session, 300, None);
        bad.puzzle_sha256 = "0".repeat(64);
        let mut rejected = session.clone();
        assert_eq!(
            apply_saved(&mut rejected, bad).unwrap_err(),
            PersistError::HashMismatch
        );
        assert_eq!(rejected.state.letters, session.state.letters);
        assert_eq!(rejected.state.elapsed_ms, 0);

        let mut cursor = progress_file(&session, 300, None);
        cursor.cursor.row = 9;
        let mut rejected = session.clone();
        assert_eq!(
            apply_saved(&mut rejected, cursor).unwrap_err(),
            PersistError::NotFound
        );
        assert_eq!(rejected.state.cursor, (0, 0));

        let mut wide = progress_file(&session, 300, None);
        wide.letters[0] = Some("AB".to_string());
        wide.marks[0] = MarkName::None;
        assert_eq!(
            apply_saved(&mut rejected, wide).unwrap_err(),
            PersistError::NotFound
        );
        assert_eq!(rejected.state.letters, session.state.letters);
        assert_eq!(rejected.state.elapsed_ms, 0);
    }

    #[test]
    fn progress_file_uses_the_supplied_elapsed_time() {
        let session = sample_session();
        assert_eq!(session.state.elapsed_ms, 0);
        let playing = progress_file(&session, 300, None);
        assert_eq!(playing.elapsed_ms, 300);
        assert_eq!(playing.completed_at, None);
        let solved = progress_file(&session, 900, Some("2026-12-06T00:00:00Z".to_string()));
        assert_eq!(solved.elapsed_ms, 900);
        assert_eq!(solved.completed_at.as_deref(), Some("2026-12-06T00:00:00Z"));
    }

    fn sample_session() -> app::Session {
        let puzzle = Puzzle {
            id: "seed-1".to_string(),
            title: String::new(),
            author: String::new(),
            rows: 1,
            cols: 1,
            solution: vec![Some('A')],
            clues_across: Vec::new(),
            clues_down: Vec::new(),
        };
        let mut session = app::Session::from_puzzle(puzzle, 1);
        session.state.letters[0] = Some('A');
        session.state.marks[0] = Mark::Correct;
        session.state.direction = Dir::Across;
        session
    }
}
