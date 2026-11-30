//! IPC leak sweep for the desktop wire state.
//!
//! Sessions are built with `Session::from_puzzle` and a fixture puzzle.
//! Every snapshot is the `UiState` returned by `reduce_dto`, serialized to JSON.
//! The sweep does not send `newPuzzle`, read a lexicon directory, or open a socket.

use serde_json::{json, Value};
use xword_core::app::{Ctx, RejectingSource, Session};
use xword_core::grid::{self, NumberedEntry};
use xword_core::lexicon::Lexicon;
use xword_core::play::Phase;
use xword_core::puzzle::Puzzle;
use xword_core::puzzle_file;
use xword_core::template::Dir;
use xword_core::thesaurus::ThesaurusIndex;
use xword_desktop::dto::ActionDto;
use xword_desktop::reduce_dto;

const SEEDS: u64 = 12;
const STEPS_PER_SEED: usize = 30;
const V8_SEEDS: u64 = 4;
const V8_STEPS: usize = 20;

const SQUARE: &str = include_str!("../../data/fixtures/puzzles/3x3.json");
const V8: &str = include_str!("../../data/fixtures/invalid/v8.json");

const DIRS: [&str; 4] = ["left", "right", "up", "down"];
const FILTERS: [&str; 4] = ["length", "pattern", "excludeFilled", "gloss"];

enum Step {
    Navigate(&'static str),
    NextEntry,
    PrevEntry,
    ToggleDirection,
    SetCursor { row: usize, col: usize },
    TypeLetter(char),
    Backspace,
    Delete,
    CheckLetter,
    CheckWord,
    CheckPuzzle,
    RevealLetter,
    RevealWord,
    RevealPuzzle,
    ThesaurusOpen,
    ThesaurusClose,
    ThesaurusQuery(String),
    ThesaurusPick(String),
    ThesaurusSetFilter { name: &'static str, value: bool },
}

struct Snap {
    letters: Vec<Option<char>>,
    phase: Phase,
    cursor: (usize, usize),
    direction: Dir,
}

struct Report {
    findings: Vec<String>,
    dispatches: usize,
    blank_checks: usize,
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        if z == 0 {
            z = 0xA5A5_A5A5_A5A5_A5A5;
        }
        Self(z)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn gen_range(&mut self, n: usize) -> usize {
        assert!(n > 0);
        (self.next_u64() as usize) % n
    }
}

#[test]
fn ipc_leak_sweep() {
    assert_key_rules();

    let lexicon = Lexicon::empty();
    let thesaurus = ThesaurusIndex::empty();
    let source = RejectingSource;
    let ctx = Ctx {
        lexicon: &lexicon,
        thesaurus: &thesaurus,
        source: &source,
        auto_advance: true,
        scan_attempts: 1,
    };
    let mut report = Report {
        findings: Vec::new(),
        dispatches: 0,
        blank_checks: 0,
    };

    let square = load_puzzle(SQUARE);
    scripted(&square, &ctx, &mut report);
    for seed in 1..=SEEDS {
        play_random(&square, seed, STEPS_PER_SEED, &ctx, &mut report);
    }

    let v8 = load_puzzle(V8);
    for seed in 1..=V8_SEEDS {
        play_random(&v8, 100 + seed, V8_STEPS, &ctx, &mut report);
    }

    for line in &report.findings {
        println!("clue-hit finding (not a failure): {line}");
    }
    println!(
        "ipc_leak_sweep: {} dispatches, {} checks with a blank cell, {} clue-hit findings",
        report.dispatches,
        report.blank_checks,
        report.findings.len()
    );
    assert!(report.dispatches >= 300, "sweep dispatched too little");
    assert!(
        report.blank_checks > 0,
        "check never ran while a cell was blank"
    );
    assert!(
        report.findings.iter().any(|line| line.contains("contains")),
        "a clue that contains its answer was not recorded"
    );
}

fn assert_key_rules() {
    let allowed = json!({
        "thesaurus": {
            "results": {
                "candidates": [{ "word": "GLAD" }]
            }
        }
    });
    assert_eq!(key_violation(&allowed), None);
    assert!(key_violation(&json!({ "word": "GLAD" })).is_some());
    assert!(key_violation(&json!({ "results": { "word": "GLAD" } })).is_some());
    assert!(key_violation(&json!({ "solution": "BAD" })).is_some());
    assert!(key_violation(&json!({ "answer": "BAD" })).is_some());
    assert!(key_violation(&json!({ "cells": [{ "word": "B" }] })).is_some());
}

fn scripted(puzzle: &Puzzle, ctx: &Ctx<'_>, report: &mut Report) {
    let mut session = Session::from_puzzle(puzzle.clone(), 1);
    let mut query = String::new();
    let wrong = [
        Step::CheckLetter,
        Step::CheckWord,
        Step::CheckPuzzle,
        Step::TypeLetter('Z'),
        Step::CheckWord,
        Step::RevealLetter,
        Step::CheckPuzzle,
    ];
    run_all(
        &mut session,
        ctx,
        &wrong,
        &mut query,
        report,
        "wrong-letter",
    );

    let mut session = Session::from_puzzle(puzzle.clone(), 2);
    let mut query = String::new();
    let revealed = [Step::TypeLetter('Z'), Step::RevealPuzzle, Step::CheckPuzzle];
    run_all(
        &mut session,
        ctx,
        &revealed,
        &mut query,
        report,
        "reveal-puzzle",
    );
}

fn play_random(puzzle: &Puzzle, seed: u64, steps: usize, ctx: &Ctx<'_>, report: &mut Report) {
    let mut session = Session::from_puzzle(puzzle.clone(), seed);
    let mut query = String::new();
    let blank = [Step::CheckLetter, Step::CheckWord, Step::CheckPuzzle];
    run_all(
        &mut session,
        ctx,
        &blank,
        &mut query,
        report,
        &format!("seed {seed} blank"),
    );
    let mut rng = Rng::new(seed ^ 0xC0FF_EE);
    for index in 0..steps {
        let step = random_step(&mut rng, puzzle, &session);
        run_step(
            &mut session,
            ctx,
            &step,
            &mut query,
            report,
            &format!("seed {seed} step {index}"),
        );
    }
}

fn run_all(
    session: &mut Session,
    ctx: &Ctx<'_>,
    steps: &[Step],
    query: &mut String,
    report: &mut Report,
    label: &str,
) {
    for (index, step) in steps.iter().enumerate() {
        run_step(
            session,
            ctx,
            step,
            query,
            report,
            &format!("{label} {index}"),
        );
    }
}

fn run_step(
    session: &mut Session,
    ctx: &Ctx<'_>,
    step: &Step,
    query: &mut String,
    report: &mut Report,
    label: &str,
) {
    let before = snap(session);
    if is_check(step) && has_blank(session) {
        report.blank_checks += 1;
    }
    let wire = action_value(step);
    assert_ne!(wire["type"], "newPuzzle", "{label}: newPuzzle is not sent");
    let action: ActionDto = serde_json::from_value(wire).expect("wire action");
    let ui = reduce_dto(session, action, ctx).unwrap_or_else(|err| panic!("{label}: {err}"));
    let after = session.state.letters.clone();
    assert_letter_delta(&session.puzzle, &before, &after, step, label);
    if before.phase == Phase::Playing {
        if let Step::ThesaurusQuery(text) = step {
            *query = text.clone();
        }
    }
    let json = serde_json::to_value(&ui).expect("serialize UiState");
    if let Some(reason) = key_violation(&json) {
        panic!("{label}: {reason}");
    }
    assert_cells(&json, &session.puzzle, &after, step, label);
    let (entry_label, pattern) = active_fields(&session.puzzle, &session.state);
    assert_eq!(
        json["thesaurus"]["entryLabel"].as_str().unwrap_or(""),
        entry_label,
        "{label}: entry label"
    );
    assert_eq!(
        json["thesaurus"]["pattern"].as_str().unwrap_or(""),
        pattern,
        "{label}: pattern shows a letter the user did not type, pick, or reveal"
    );
    assert_eq!(
        json["thesaurus"]["query"].as_str().unwrap_or(""),
        query,
        "{label}: query"
    );
    note_clues(&json, &session.puzzle, &mut report.findings);
    assert_no_stray_answer(&json, &[], &session.puzzle, label);
    report.dispatches += 1;
}

fn snap(session: &Session) -> Snap {
    Snap {
        letters: session.state.letters.clone(),
        phase: session.state.phase,
        cursor: session.state.cursor,
        direction: session.state.direction,
    }
}

fn has_blank(session: &Session) -> bool {
    session
        .state
        .letters
        .iter()
        .zip(session.puzzle.solution.iter())
        .any(|(letter, solution)| solution.is_some() && letter.is_none())
}

fn assert_letter_delta(
    puzzle: &Puzzle,
    before: &Snap,
    after: &[Option<char>],
    step: &Step,
    label: &str,
) {
    assert_eq!(before.letters.len(), after.len(), "{label}: letter length");
    assert_eq!(
        after.len(),
        puzzle.solution.len(),
        "{label}: solution length"
    );
    if before.phase != Phase::Playing {
        assert_eq!(
            before.letters, after,
            "{label}: solved session changed a letter"
        );
        return;
    }
    match step {
        Step::TypeLetter(ch) => assert_typed(puzzle, before, after, *ch, label),
        Step::Backspace | Step::Delete => assert_only_clears(&before.letters, after, label),
        Step::CheckLetter | Step::CheckWord | Step::CheckPuzzle => {
            assert_eq!(before.letters, after, "{label}: check wrote a letter");
        }
        Step::RevealLetter => assert_reveal_indexes(
            puzzle,
            before,
            after,
            &cursor_index(puzzle, before).into_iter().collect::<Vec<_>>(),
            label,
        ),
        Step::RevealWord => {
            let cells = entry_indexes(puzzle, before.direction, before.cursor.0, before.cursor.1)
                .unwrap_or_default();
            assert_reveal_indexes(puzzle, before, after, &cells, label);
        }
        Step::RevealPuzzle => assert_reveal_puzzle(puzzle, after, label),
        Step::ThesaurusPick(word) => assert_pick(puzzle, before, after, word, label),
        _ => assert_eq!(before.letters, after, "{label}: action wrote a letter"),
    }
    for (index, solution) in puzzle.solution.iter().enumerate() {
        if solution.is_none() {
            assert!(after[index].is_none(), "{label}: block gained a letter");
        }
    }
}

fn assert_typed(puzzle: &Puzzle, before: &Snap, after: &[Option<char>], ch: char, label: &str) {
    let ch = ch.to_ascii_uppercase();
    let Some(index) = cursor_index(puzzle, before) else {
        assert_eq!(before.letters, after, "{label}: type off the grid");
        return;
    };
    if puzzle.solution.get(index).copied().flatten().is_none() {
        assert_eq!(before.letters, after, "{label}: type on a block");
        return;
    }
    assert_eq!(
        after[index],
        Some(ch),
        "{label}: typed letter was not stored"
    );
    assert_same_except(&before.letters, after, &[index], label);
}

fn assert_only_clears(before: &[Option<char>], after: &[Option<char>], label: &str) {
    let mut cleared = 0usize;
    for (left, right) in before.iter().zip(after) {
        match (left, right) {
            (Some(_), None) => cleared += 1,
            (left, right) if left == right => {}
            _ => panic!("{label}: delete introduced a letter"),
        }
    }
    assert!(cleared <= 1, "{label}: delete cleared more than one cell");
}

fn assert_reveal_indexes(
    puzzle: &Puzzle,
    before: &Snap,
    after: &[Option<char>],
    cells: &[usize],
    label: &str,
) {
    if cells.is_empty() {
        assert_eq!(before.letters, after, "{label}: reveal wrote a letter");
        return;
    }
    for &index in cells {
        let solution = puzzle.solution[index]
            .expect("entry cell")
            .to_ascii_uppercase();
        assert_eq!(
            after[index],
            Some(solution),
            "{label}: revealed letter missing from the session"
        );
    }
    assert_same_except(&before.letters, after, cells, label);
}

fn assert_reveal_puzzle(puzzle: &Puzzle, after: &[Option<char>], label: &str) {
    for (index, solution) in puzzle.solution.iter().enumerate() {
        match solution {
            Some(ch) => assert_eq!(
                after[index],
                Some(ch.to_ascii_uppercase()),
                "{label}: reveal puzzle"
            ),
            None => assert!(
                after[index].is_none(),
                "{label}: reveal puzzle filled a block"
            ),
        }
    }
}

fn assert_pick(puzzle: &Puzzle, before: &Snap, after: &[Option<char>], word: &str, label: &str) {
    let cells = entry_indexes(puzzle, before.direction, before.cursor.0, before.cursor.1)
        .unwrap_or_default();
    let diffs: Vec<usize> = before
        .letters
        .iter()
        .zip(after)
        .enumerate()
        .filter(|(_, (left, right))| left != right)
        .map(|(index, _)| index)
        .collect();
    if diffs.is_empty() {
        assert_eq!(before.letters, after, "{label}: pick");
        return;
    }
    assert!(
        diffs.iter().all(|index| cells.contains(index)),
        "{label}: pick wrote outside the entry"
    );
    let chars: Vec<char> = word.chars().map(|ch| ch.to_ascii_uppercase()).collect();
    assert_eq!(
        chars.len(),
        cells.len(),
        "{label}: pick wrote a letter the user did not pick"
    );
    for (offset, &index) in cells.iter().enumerate() {
        assert_eq!(
            after[index],
            Some(chars[offset]),
            "{label}: pick wrote a letter the user did not pick"
        );
    }
    assert_same_except(&before.letters, after, &cells, label);
}

fn assert_same_except(
    before: &[Option<char>],
    after: &[Option<char>],
    allowed: &[usize],
    label: &str,
) {
    for (index, (left, right)) in before.iter().zip(after).enumerate() {
        if !allowed.contains(&index) {
            assert_eq!(left, right, "{label}: cell {index} changed");
        }
    }
}

fn assert_cells(json: &Value, puzzle: &Puzzle, letters: &[Option<char>], step: &Step, label: &str) {
    let cells = json["cells"]
        .as_array()
        .unwrap_or_else(|| panic!("{label}: cells"));
    assert_eq!(cells.len(), letters.len(), "{label}: cell count");
    let check = is_check(step);
    for (index, cell) in cells.iter().enumerate() {
        let shown = &cell["letter"];
        assert_eq!(
            cell["block"].as_bool(),
            Some(puzzle.solution[index].is_none()),
            "{label}: block flag"
        );
        match letters[index] {
            None => assert!(
                shown.is_null(),
                "{label}: {}",
                if check {
                    "check sent the expected letter"
                } else {
                    "unrevealed letter the user did not type or pick"
                }
            ),
            Some(ch) => {
                let text = shown.as_str().unwrap_or("");
                if !text.eq_ignore_ascii_case(&ch.to_string()) {
                    panic!(
                        "{label}: {}",
                        if check {
                            "check sent the expected letter"
                        } else {
                            "cell letter is not the typed, picked, or revealed letter"
                        }
                    );
                }
                assert_eq!(
                    text.chars().count(),
                    1,
                    "{label}: cell letter is more than one character"
                );
            }
        }
    }
}

fn key_violation(value: &Value) -> Option<String> {
    fn walk(value: &Value, path: &[String]) -> Option<String> {
        match value {
            Value::Object(map) => {
                for (key, child) in map {
                    if key == "solution" || key == "answer" {
                        return Some(format!("`{key}` key present"));
                    }
                    if key == "word" && !under_thesaurus_results(path) {
                        return Some("`word` key outside thesaurus.results".to_string());
                    }
                    let mut next = path.to_vec();
                    next.push(key.clone());
                    if let Some(found) = walk(child, &next) {
                        return Some(found);
                    }
                }
                None
            }
            Value::Array(items) => {
                for child in items {
                    if let Some(found) = walk(child, path) {
                        return Some(found);
                    }
                }
                None
            }
            _ => None,
        }
    }
    walk(value, &[])
}

fn under_thesaurus_results(path: &[String]) -> bool {
    let mut saw_thesaurus = false;
    for key in path {
        if key == "thesaurus" {
            saw_thesaurus = true;
        }
        if saw_thesaurus && key == "results" {
            return true;
        }
    }
    false
}

fn note_clues(json: &Value, puzzle: &Puzzle, findings: &mut Vec<String>) {
    let Some(clues) = json["clues"].as_array() else {
        return;
    };
    for clue in clues {
        let Some(direction) = clue["direction"].as_str() else {
            continue;
        };
        let Some(number) = clue["number"].as_u64() else {
            continue;
        };
        let Some(text) = clue["text"].as_str() else {
            continue;
        };
        let Some(answer) = clue_answer(puzzle, direction, number as u16) else {
            continue;
        };
        if whole_word(text, &answer) {
            let line = format!("{direction} {number}: {text} contains {answer}");
            if !findings.contains(&line) {
                findings.push(line);
            }
        }
    }
}

fn assert_no_stray_answer(value: &Value, path: &[String], puzzle: &Puzzle, label: &str) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let mut next = path.to_vec();
                next.push(key.clone());
                assert_no_stray_answer(child, &next, puzzle, label);
            }
        }
        Value::Array(items) => {
            for child in items {
                assert_no_stray_answer(child, path, puzzle, label);
            }
        }
        Value::String(text) => {
            if skip_stray(path) {
                return;
            }
            for entry in answers(puzzle) {
                if whole_word(text, &entry.answer) {
                    panic!("{label}: `{text}` contains answer {}", entry.answer);
                }
            }
        }
        _ => {}
    }
}

fn skip_stray(path: &[String]) -> bool {
    let last = path.last().map(String::as_str);
    if matches!(last, Some("pattern" | "query" | "letter")) {
        return true;
    }
    if last == Some("text") && path.iter().any(|key| key == "clues") {
        return true;
    }
    under_thesaurus_results(path)
}

fn answers(puzzle: &Puzzle) -> Vec<NumberedEntry> {
    let mut entries = grid::across_entries(puzzle);
    entries.extend(grid::down_entries(puzzle));
    entries
}

fn clue_answer(puzzle: &Puzzle, direction: &str, number: u16) -> Option<String> {
    let entries = match direction {
        "across" => grid::across_entries(puzzle),
        "down" => grid::down_entries(puzzle),
        _ => return None,
    };
    entries
        .into_iter()
        .find(|entry| entry.number == number)
        .map(|entry| entry.answer)
}

fn whole_word(haystack: &str, word: &str) -> bool {
    let haystack = haystack.as_bytes();
    let word = word.as_bytes();
    if word.is_empty() || haystack.len() < word.len() {
        return false;
    }
    let last = haystack.len() - word.len();
    for start in 0..=last {
        if !eq_ignore_ascii(&haystack[start..start + word.len()], word) {
            continue;
        }
        let before_ok = start == 0 || !haystack[start - 1].is_ascii_alphabetic();
        let after = start + word.len();
        let after_ok = after == haystack.len() || !haystack[after].is_ascii_alphabetic();
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

fn eq_ignore_ascii(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(left, right)| left.eq_ignore_ascii_case(right))
}

fn active_fields(puzzle: &Puzzle, state: &xword_core::play::PlayState) -> (String, String) {
    let (row, col) = state.cursor;
    let entries = match state.direction {
        Dir::Across => grid::across_entries(puzzle),
        Dir::Down => grid::down_entries(puzzle),
    };
    let Some(entry) = entries
        .into_iter()
        .find(|entry| contains_entry(entry, state.direction, row, col))
    else {
        return (String::new(), String::new());
    };
    let label = match state.direction {
        Dir::Across => format!("{} Across", entry.number),
        Dir::Down => format!("{} Down", entry.number),
    };
    let mut pattern = String::with_capacity(entry.len);
    for offset in 0..entry.len {
        let (cell_row, cell_col) = match state.direction {
            Dir::Across => (entry.row, entry.col.saturating_add(offset)),
            Dir::Down => (entry.row.saturating_add(offset), entry.col),
        };
        let letter = cell_row
            .checked_mul(puzzle.cols)
            .and_then(|start| start.checked_add(cell_col))
            .and_then(|index| state.letters.get(index).copied().flatten());
        match letter {
            Some(ch) if ch.is_ascii_alphabetic() => pattern.push(ch.to_ascii_uppercase()),
            Some(ch) => pattern.push(ch),
            None => pattern.push('_'),
        }
    }
    (label, pattern)
}

fn cursor_index(puzzle: &Puzzle, snap: &Snap) -> Option<usize> {
    cell_index(puzzle, snap.cursor.0, snap.cursor.1)
}

fn cell_index(puzzle: &Puzzle, row: usize, col: usize) -> Option<usize> {
    if row >= puzzle.rows || col >= puzzle.cols {
        return None;
    }
    row.checked_mul(puzzle.cols)?.checked_add(col)
}

fn entry_indexes(puzzle: &Puzzle, dir: Dir, row: usize, col: usize) -> Option<Vec<usize>> {
    let entries = match dir {
        Dir::Across => grid::across_entries(puzzle),
        Dir::Down => grid::down_entries(puzzle),
    };
    let entry = entries
        .into_iter()
        .find(|entry| contains_entry(entry, dir, row, col))?;
    let mut indexes = Vec::with_capacity(entry.len);
    for offset in 0..entry.len {
        let (cell_row, cell_col) = match dir {
            Dir::Across => (entry.row, entry.col + offset),
            Dir::Down => (entry.row + offset, entry.col),
        };
        indexes.push(cell_row * puzzle.cols + cell_col);
    }
    Some(indexes)
}

fn contains_entry(entry: &NumberedEntry, dir: Dir, row: usize, col: usize) -> bool {
    match dir {
        Dir::Across => entry.row == row && col >= entry.col && col < entry.col + entry.len,
        Dir::Down => entry.col == col && row >= entry.row && row < entry.row + entry.len,
    }
}

fn is_check(step: &Step) -> bool {
    matches!(
        step,
        Step::CheckLetter | Step::CheckWord | Step::CheckPuzzle
    )
}

fn action_value(step: &Step) -> Value {
    match step {
        Step::Navigate(dir) => json!({"type": "navigate", "dir": dir}),
        Step::NextEntry => json!({"type": "nextEntry"}),
        Step::PrevEntry => json!({"type": "prevEntry"}),
        Step::ToggleDirection => json!({"type": "toggleDirection"}),
        Step::SetCursor { row, col } => json!({"type": "setCursor", "row": row, "col": col}),
        Step::TypeLetter(ch) => json!({"type": "typeLetter", "letter": ch.to_string()}),
        Step::Backspace => json!({"type": "backspace"}),
        Step::Delete => json!({"type": "delete"}),
        Step::CheckLetter => json!({"type": "checkLetter"}),
        Step::CheckWord => json!({"type": "checkWord"}),
        Step::CheckPuzzle => json!({"type": "checkPuzzle"}),
        Step::RevealLetter => json!({"type": "revealLetter"}),
        Step::RevealWord => json!({"type": "revealWord"}),
        Step::RevealPuzzle => json!({"type": "revealPuzzle"}),
        Step::ThesaurusOpen => json!({"type": "thesaurusOpen"}),
        Step::ThesaurusClose => json!({"type": "thesaurusClose"}),
        Step::ThesaurusQuery(query) => json!({"type": "thesaurusQuery", "query": query}),
        Step::ThesaurusPick(word) => json!({"type": "thesaurusPick", "word": word}),
        Step::ThesaurusSetFilter { name, value } => {
            json!({"type": "thesaurusSetFilter", "name": name, "value": value})
        }
    }
}

fn random_step(rng: &mut Rng, puzzle: &Puzzle, session: &Session) -> Step {
    match rng.gen_range(26) {
        0..=4 => Step::TypeLetter(random_letter(rng, puzzle, session)),
        5 => Step::Backspace,
        6 => Step::Delete,
        7 => Step::Navigate(DIRS[0]),
        8 => Step::Navigate(DIRS[1]),
        9 => Step::Navigate(DIRS[2]),
        10 => Step::Navigate(DIRS[3]),
        11 => Step::NextEntry,
        12 => Step::PrevEntry,
        13 => Step::ToggleDirection,
        14 => Step::SetCursor {
            row: rng.gen_range(puzzle.rows.saturating_add(1)),
            col: rng.gen_range(puzzle.cols.saturating_add(1)),
        },
        15 => Step::CheckLetter,
        16 => Step::CheckWord,
        17 => Step::CheckPuzzle,
        18 => Step::RevealLetter,
        19 => Step::RevealWord,
        20 => Step::RevealPuzzle,
        21 => Step::ThesaurusOpen,
        22 => Step::ThesaurusClose,
        23 => Step::ThesaurusQuery(random_query(rng, puzzle)),
        24 => Step::ThesaurusPick(random_pick(rng, puzzle, session)),
        _ => Step::ThesaurusSetFilter {
            name: FILTERS[rng.gen_range(FILTERS.len())],
            value: rng.gen_range(2) == 1,
        },
    }
}

fn random_letter(rng: &mut Rng, puzzle: &Puzzle, session: &Session) -> char {
    if rng.gen_range(2) == 0 {
        if let Some(index) = cell_index(puzzle, session.state.cursor.0, session.state.cursor.1) {
            if let Some(ch) = puzzle.solution.get(index).copied().flatten() {
                return ch;
            }
        }
    }
    (b'a' + rng.gen_range(26) as u8) as char
}

fn random_query(rng: &mut Rng, puzzle: &Puzzle) -> String {
    if rng.gen_range(2) == 0 {
        let entries = grid::across_entries(puzzle);
        if !entries.is_empty() {
            return entries[rng.gen_range(entries.len())]
                .answer
                .to_ascii_lowercase();
        }
    }
    (0..3)
        .map(|_| (b'a' + rng.gen_range(26) as u8) as char)
        .collect()
}

fn random_pick(rng: &mut Rng, puzzle: &Puzzle, session: &Session) -> String {
    if rng.gen_range(3) == 0 {
        if let Some(answer) = entry_answer(
            puzzle,
            session.state.direction,
            session.state.cursor.0,
            session.state.cursor.1,
        ) {
            return answer;
        }
    }
    if rng.gen_range(2) == 0 {
        return "NO".to_string();
    }
    (0..3)
        .map(|_| (b'a' + rng.gen_range(26) as u8) as char)
        .collect()
}

fn entry_answer(puzzle: &Puzzle, dir: Dir, row: usize, col: usize) -> Option<String> {
    let entries = match dir {
        Dir::Across => grid::across_entries(puzzle),
        Dir::Down => grid::down_entries(puzzle),
    };
    entries
        .into_iter()
        .find(|entry| contains_entry(entry, dir, row, col))
        .map(|entry| entry.answer)
}

fn load_puzzle(text: &str) -> Puzzle {
    let file = puzzle_file::from_json_str(text).expect("puzzle json");
    puzzle_file::to_puzzle(&file).unwrap_or_else(|outcome| panic!("puzzle fixture: {outcome:?}"))
}
