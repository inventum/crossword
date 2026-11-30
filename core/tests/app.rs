//! New-puzzle, assemble, and resume. Play movement is covered in `play.rs`.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use xword_core::app::{
    assemble, puzzle_sha256, reduce, resume, Action, Ctx, GenStop, PuzzleSource, RejectingSource,
    SeedSource, Session,
};
use xword_core::fill::{fill, FillParams, Status};
use xword_core::grid;
use xword_core::lexicon::{load, Lexicon};
use xword_core::persist::{
    store, DirectionName, MarkName, PersistError, ProgressCursor, ProgressFile,
};
use xword_core::play::{Mark, Phase};
use xword_core::puzzle::Puzzle;
use xword_core::puzzle_file::{from_json_str, to_puzzle};
use xword_core::template::Template;
use xword_core::thesaurus::ThesaurusIndex;
use xword_core::wordlist::WordList;
use xword_core::Dir;

static DIR_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> Self {
        let n = DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("xword-wp6-{}-{n}", std::process::id()));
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

struct Script {
    calls: RefCell<Vec<u64>>,
    accept: Option<u64>,
    puzzle: Puzzle,
    err: GenStop,
}

impl PuzzleSource for Script {
    fn puzzle_for_seed(&self, seed: u64) -> Result<Puzzle, GenStop> {
        self.calls.borrow_mut().push(seed);
        if self.accept == Some(seed) {
            Ok(self.puzzle.clone())
        } else {
            Err(self.err)
        }
    }
}

fn load_square() -> Puzzle {
    let path = format!(
        "{}/../data/fixtures/puzzles/3x3.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"));
    to_puzzle(&from_json_str(&text).unwrap()).unwrap()
}

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/../data/fixtures/fill_poc/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"))
}

fn ctx<'a>(
    lexicon: &'a Lexicon,
    thesaurus: &'a ThesaurusIndex,
    source: &'a dyn PuzzleSource,
    scan_attempts: u32,
) -> Ctx<'a> {
    Ctx {
        lexicon,
        thesaurus,
        source,
        auto_advance: true,
        scan_attempts,
    }
}

fn snapshot(
    session: &Session,
) -> (
    Puzzle,
    xword_core::play::PlayState,
    xword_core::thesaurus::ThesaurusPanel,
) {
    (
        session.puzzle.clone(),
        session.state.clone(),
        session.panel.clone(),
    )
}

fn assert_same(
    session: &Session,
    before: &(
        Puzzle,
        xword_core::play::PlayState,
        xword_core::thesaurus::ThesaurusPanel,
    ),
) {
    assert_eq!(session.puzzle, before.0);
    assert_eq!(session.state, before.1);
    assert_eq!(session.panel, before.2);
}

#[test]
fn installing_session_is_a_blank_ten_by_ten() {
    let session = Session::installing();
    assert_eq!(session.puzzle.rows, 10);
    assert_eq!(session.puzzle.cols, 10);
    assert_eq!(session.puzzle.solution, vec![None; 100]);
    assert!(session.puzzle.clues_across.is_empty());
    assert!(session.puzzle.clues_down.is_empty());
    assert_eq!(session.state.seed, 0);
    assert_eq!(session.state.puzzle_id, "seed-0");
    assert_eq!(session.state.elapsed_ms, 0);
    assert!(!session.state.helped);
    assert_eq!(session.state.cursor, (0, 0));
    assert_eq!(session.state.direction, Dir::Across);
    assert!(session.panel.include_gloss);
    assert!(session.panel.match_length);
    assert!(session.panel.match_pattern);
    assert!(session.panel.exclude_filled);
    assert!(!session.panel.open);

    let fresh = Session::from_puzzle(load_square(), 1);
    assert!(fresh.panel.include_gloss);
    assert!(!fresh.state.helped);
    assert_eq!(fresh.state.elapsed_ms, 0);
    assert_eq!(fresh.state.puzzle_id, "seed-1");
}

#[test]
fn new_puzzle_rejecting_source_returns_no_lexicon_and_keeps_the_session() {
    let lexicon = Lexicon::empty();
    let thesaurus = ThesaurusIndex::empty();
    let source = RejectingSource;
    let view = ctx(&lexicon, &thesaurus, &source, 1);

    let mut session = Session::from_puzzle(load_square(), 4);
    session.state.elapsed_ms = 80;
    reduce(&mut session, Action::RevealPuzzle, &view).unwrap();
    assert_eq!(session.state.phase, Phase::Solved);
    assert!(session.state.helped);
    let before = snapshot(&session);
    let err = reduce(&mut session, Action::NewPuzzle { seed: Some(1) }, &view).unwrap_err();
    assert_eq!(err, GenStop::NoLexicon);
    assert_same(&session, &before);

    let mut session = Session::from_puzzle(load_square(), 4);
    session.state.letters[0] = Some('Z');
    session.state.elapsed_ms = 12;
    let before = snapshot(&session);
    let err = reduce(&mut session, Action::NewPuzzle { seed: None }, &view).unwrap_err();
    assert_eq!(err, GenStop::NoLexicon);
    assert_same(&session, &before);
}

#[test]
fn new_puzzle_some_uses_the_source_and_clears_the_clock() {
    let lexicon = Lexicon::empty();
    let thesaurus = ThesaurusIndex::empty();
    let source = Script {
        calls: RefCell::new(Vec::new()),
        accept: Some(6),
        puzzle: load_square(),
        err: GenStop::Timeout,
    };
    let view = ctx(&lexicon, &thesaurus, &source, 1);
    let mut session = Session::installing();
    session.state.elapsed_ms = 99;
    session.state.helped = true;
    session.panel.open = true;
    session.panel.include_gloss = false;

    reduce(&mut session, Action::NewPuzzle { seed: Some(6) }, &view).unwrap();
    assert_eq!(source.calls.borrow().as_slice(), &[6]);
    assert_eq!(session.state.seed, 6);
    assert_eq!(session.state.puzzle_id, "seed-6");
    assert_eq!(session.puzzle.title, "Word square (fixture)");
    assert_eq!(session.puzzle.id, "fixture-3x3-001");
    assert_eq!(session.state.elapsed_ms, 0);
    assert!(!session.state.helped);
    assert!(session.state.letters.iter().all(|cell| cell.is_none()));
    assert_eq!(session.state.phase, Phase::Playing);
    assert!(!session.panel.open);
    assert!(session.panel.include_gloss);
    assert_eq!(session.state.direction, Dir::Across);
}

#[test]
fn new_puzzle_none_tries_the_next_seed_once() {
    let lexicon = Lexicon::empty();
    let thesaurus = ThesaurusIndex::empty();
    let source = Script {
        calls: RefCell::new(Vec::new()),
        accept: Some(1),
        puzzle: load_square(),
        err: GenStop::Exhausted,
    };
    let view = ctx(&lexicon, &thesaurus, &source, 1);
    let mut session = Session::installing();
    session.state.elapsed_ms = 15;
    session.state.letters[0] = Some('Z');
    reduce(&mut session, Action::NewPuzzle { seed: None }, &view).unwrap();
    assert_eq!(source.calls.borrow().as_slice(), &[1]);
    assert_eq!(session.state.seed, 1);
    assert_eq!(session.state.elapsed_ms, 0);
    assert_eq!(session.state.letters.len(), 9);
    assert!(session.state.letters.iter().all(|cell| cell.is_none()));
    assert!(!session.state.helped);
}

#[test]
fn failed_scan_leaves_the_session_unchanged() {
    let lexicon = Lexicon::empty();
    let thesaurus = ThesaurusIndex::empty();
    let source = Script {
        calls: RefCell::new(Vec::new()),
        accept: None,
        puzzle: load_square(),
        err: GenStop::Timeout,
    };
    let view = ctx(&lexicon, &thesaurus, &source, 1);
    let mut session = Session::from_puzzle(load_square(), 4);
    session.state.letters[0] = Some('Z');
    session.state.elapsed_ms = 33;
    let before = snapshot(&session);
    let err = reduce(&mut session, Action::NewPuzzle { seed: None }, &view).unwrap_err();
    assert_eq!(err, GenStop::Timeout);
    assert_eq!(source.calls.borrow().as_slice(), &[5]);
    assert_same(&session, &before);
}

#[test]
fn some_seed_does_not_scan() {
    let lexicon = Lexicon::empty();
    let thesaurus = ThesaurusIndex::empty();
    let source = Script {
        calls: RefCell::new(Vec::new()),
        accept: Some(5),
        puzzle: load_square(),
        err: GenStop::Exhausted,
    };
    let view = ctx(&lexicon, &thesaurus, &source, 1);
    let mut session = Session::from_puzzle(load_square(), 4);
    session.state.elapsed_ms = 7;
    let before = snapshot(&session);
    let err = reduce(&mut session, Action::NewPuzzle { seed: Some(4) }, &view).unwrap_err();
    assert_eq!(err, GenStop::Exhausted);
    assert_eq!(source.calls.borrow().as_slice(), &[4]);
    assert_same(&session, &before);
    assert_eq!(session.state.seed, 4);
}

#[test]
fn seed_source_is_built_from_the_lexicon() {
    let lexicon = Lexicon::empty();
    let source = SeedSource::new(&lexicon);
    let _: &dyn PuzzleSource = &source;
    let _: &dyn PuzzleSource = &RejectingSource;
}

#[test]
fn assemble_on_t5_takes_clues_from_the_tiny_lexicon() {
    let list_text = fixture("words_small.csv");
    let words = WordList::parse(&list_text);
    assert!(
        words.words().len() < 1_000,
        "the fill list stays the small fixture"
    );
    let template = Template::parse(&fixture("t5.txt")).unwrap();
    let filled = fill(
        &template,
        &words,
        &FillParams {
            seed: 1,
            time_budget: Duration::from_secs(10),
            node_budget_per_attempt: 20_000,
        },
    );
    assert_eq!(filled.status, Status::Solved);

    let lexicon = tiny_lexicon(&list_text, &words);
    let missing = assemble(&template, &filled.entries, &Lexicon::empty(), 1).unwrap_err();
    assert_eq!(missing, GenStop::Unclued);
    let bare = assemble(&template, &[], &lexicon, 1).unwrap_err();
    assert_eq!(bare, GenStop::Unclued);

    let puzzle = assemble(&template, &filled.entries, &lexicon, 42).unwrap();
    assert_eq!(puzzle.id, "seed-42");
    assert_eq!(puzzle.rows, template.rows);
    assert_eq!(puzzle.cols, template.cols);
    assert!(
        puzzle.validate().errors.is_empty(),
        "{:?}",
        puzzle.validate()
    );
    for (row_index, row) in filled.grid.iter().enumerate() {
        for (col_index, cell) in row.iter().enumerate() {
            let index = row_index * puzzle.cols + col_index;
            match cell {
                None => assert!(puzzle.solution[index].is_none()),
                Some('.') => panic!("solved fill left an open cell empty"),
                Some(ch) => assert_eq!(puzzle.solution[index], Some(*ch)),
            }
        }
    }
    assert_clues(&puzzle, &lexicon, Dir::Across, &puzzle.clues_across);
    assert_clues(&puzzle, &lexicon, Dir::Down, &puzzle.clues_down);
}

#[test]
fn resume_copies_elapsed_ms_from_the_file() {
    let mut session = Session::from_puzzle(load_square(), 1);
    session.state.elapsed_ms = 3;
    session.state.letters[0] = Some('Z');
    let dir = TempDir::new();
    let path = dir.path().join("seed-1.json");
    store(&path, &progress(&session.puzzle, 724_000, None)).unwrap();
    resume(&mut session, &path).unwrap();

    assert_eq!(session.state.elapsed_ms, 724_000);
    assert_eq!(session.state.puzzle_id, "seed-9");
    assert_eq!(session.state.seed, 9);
    assert_eq!(session.state.cursor, (1, 2));
    assert_eq!(session.state.direction, Dir::Down);
    assert!(session.state.helped);
    assert_eq!(session.state.phase, Phase::Playing);
    assert_eq!(session.state.letters[0], Some('B'));
    assert_eq!(session.state.letters[1], None);
    assert_eq!(session.state.letters[2], Some('D'));
    assert_eq!(
        &session.state.marks[..4],
        &[Mark::Correct, Mark::None, Mark::Wrong, Mark::Revealed]
    );
    assert!(session.state.helped);
    let lexicon = Lexicon::empty();
    let thesaurus = ThesaurusIndex::empty();
    let source = RejectingSource;
    reduce(
        &mut session,
        Action::TypeLetter('a'),
        &ctx(&lexicon, &thesaurus, &source, 1),
    )
    .unwrap();
    assert!(session.state.helped);
    assert_eq!(session.state.elapsed_ms, 724_000);
}

#[test]
fn resume_applies_the_file_only_on_ok() {
    let mut session = Session::from_puzzle(load_square(), 1);
    session.state.letters[0] = Some('Z');
    session.state.elapsed_ms = 3;
    let before = snapshot(&session);
    let missing = dir_file("missing.json");
    let err = resume(&mut session, &missing.1).unwrap_err();
    assert_eq!(err, PersistError::NotFound);
    assert_same(&session, &before);

    let dir = TempDir::new();
    let path = dir.path().join("seed-1.json");
    let mut file = progress(&session.puzzle, 99, None);
    file.puzzle_sha256 = "ab".repeat(32);
    store(&path, &file).unwrap();
    let err = resume(&mut session, &path).unwrap_err();
    assert_eq!(err, PersistError::HashMismatch);
    assert_same(&session, &before);
    assert_eq!(session.state.elapsed_ms, 3);
    assert_eq!(session.state.letters[0], Some('Z'));

    file.puzzle_sha256 = puzzle_sha256(&session.puzzle);
    file.letters.pop();
    file.marks.pop();
    store(&path, &file).unwrap();
    let err = resume(&mut session, &path).unwrap_err();
    assert_eq!(err, PersistError::NotFound);
    assert_same(&session, &before);

    let mut solved = Session::from_puzzle(load_square(), 1);
    let mut file = progress(&solved.puzzle, 50, Some("2026-11-30T18:00:00Z"));
    file.letters = solved
        .puzzle
        .solution
        .iter()
        .map(|cell| cell.map(|ch| ch.to_string()))
        .collect();
    store(&dir.path().join("done.json"), &file).unwrap();
    resume(&mut solved, &dir.path().join("done.json")).unwrap();
    assert_eq!(solved.state.phase, Phase::Solved);
    assert_eq!(solved.state.elapsed_ms, 50);
    let letters = solved.state.letters.clone();
    let lexicon = Lexicon::empty();
    let thesaurus = ThesaurusIndex::empty();
    let source = RejectingSource;
    reduce(
        &mut solved,
        Action::TypeLetter('q'),
        &ctx(&lexicon, &thesaurus, &source, 1),
    )
    .unwrap();
    assert_eq!(solved.state.letters, letters);
    assert_eq!(solved.state.elapsed_ms, 50);
}

fn dir_file(name: &str) -> (TempDir, PathBuf) {
    let dir = TempDir::new();
    let path = dir.path().join(name);
    (dir, path)
}

fn progress(puzzle: &Puzzle, elapsed_ms: u64, completed_at: Option<&str>) -> ProgressFile {
    let mut letters = vec![None; puzzle.solution.len()];
    letters[0] = Some("b".to_string());
    letters[2] = Some("D".to_string());
    let mut marks = vec![MarkName::None; puzzle.solution.len()];
    marks[0] = MarkName::Correct;
    marks[2] = MarkName::Wrong;
    marks[3] = MarkName::Revealed;
    ProgressFile {
        schema_version: 1,
        puzzle_id: "seed-9".to_string(),
        puzzle_sha256: puzzle_sha256(puzzle),
        seed: 9,
        letters,
        marks,
        cursor: ProgressCursor { row: 1, col: 2 },
        direction: DirectionName::Down,
        helped: true,
        elapsed_ms,
        completed_at: completed_at.map(str::to_string),
    }
}

fn assert_clues(puzzle: &Puzzle, lexicon: &Lexicon, dir: Dir, clues: &[xword_core::puzzle::Clue]) {
    let entries = match dir {
        Dir::Across => grid::across_entries(puzzle),
        Dir::Down => grid::down_entries(puzzle),
    };
    assert!(!entries.is_empty());
    assert_eq!(clues.len(), entries.len());
    for (clue, entry) in clues.iter().zip(&entries) {
        assert_eq!(clue.number, entry.number);
        let from_lexicon = lexicon.clue(&entry.answer).expect("clue");
        assert_eq!(clue.text, from_lexicon);
        assert!(clue.text.contains(&entry.answer));
    }
}

fn tiny_lexicon(list_text: &str, words: &WordList) -> Lexicon {
    let mut dict = String::new();
    for word in words.words() {
        dict.push_str(&format!(
            "{{\"word\":\"{}\",\"pos\":\"noun\",\"definition\":\"clue:{}\",\"source\":\"oewn\",\"synset_id\":\"{}-n\"}}\n",
            word.text, word.text, word.text
        ));
    }
    let dir = TempDir::new();
    std::fs::write(dir.path().join("xwordlist.dict"), list_text).unwrap();
    std::fs::write(
        dir.path().join("dictionary.jsonl.gz"),
        gzip_bytes(dict.as_bytes()),
    )
    .unwrap();
    load(dir.path()).unwrap_or_else(|err| panic!("load tiny lexicon: {err}"))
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
