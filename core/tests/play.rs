//! Play actions on the 3×3 fixture. Generation is not used here.

use xword_core::app::{reduce, Action, Ctx, RejectingSource, Session};
use xword_core::lexicon::Lexicon;
use xword_core::play::{Mark, Nav, Phase};
use xword_core::puzzle::Puzzle;
use xword_core::puzzle_file::{from_json_str, to_puzzle};
use xword_core::thesaurus::{CandidateSource, ThesaurusIndex};
use xword_core::Dir;

const SENSES: &str = r#"{
  "senses": [
    {"rank": 1, "label": "adjective", "lemmas": ["bad", "ill"], "gloss": "not good"},
    {"rank": 1, "label": "noun", "lemmas": ["den", "lair"], "gloss": "animal home"}
  ]
}"#;

struct Bench {
    lexicon: Lexicon,
    thesaurus: ThesaurusIndex,
    source: RejectingSource,
}

impl Bench {
    fn new() -> Self {
        Self {
            lexicon: Lexicon::empty(),
            thesaurus: ThesaurusIndex::empty(),
            source: RejectingSource,
        }
    }

    fn senses() -> Self {
        Self {
            lexicon: Lexicon::empty(),
            thesaurus: ThesaurusIndex::from_json_str(SENSES).expect("senses document"),
            source: RejectingSource,
        }
    }

    fn ctx(&self, auto_advance: bool) -> Ctx<'_> {
        Ctx {
            lexicon: &self.lexicon,
            thesaurus: &self.thesaurus,
            source: &self.source,
            auto_advance,
            scan_attempts: 1,
        }
    }
}

fn load_square() -> Puzzle {
    let path = format!(
        "{}/../data/fixtures/puzzles/3x3.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"));
    let file = from_json_str(&text).unwrap();
    to_puzzle(&file).unwrap()
}

fn fresh() -> Session {
    Session::from_puzzle(load_square(), 1)
}

fn act(session: &mut Session, bench: &Bench, action: Action, auto_advance: bool) {
    reduce(session, action, &bench.ctx(auto_advance)).unwrap();
}

fn letters(session: &Session) -> String {
    session
        .state
        .letters
        .iter()
        .map(|cell| cell.unwrap_or('.'))
        .collect()
}

fn one_direction() -> Puzzle {
    let mut solution = Vec::new();
    for ch in ['A', 'B', 'C', 'D', 'E', 'F'] {
        solution.push(Some(ch));
    }
    solution.extend([None, None, None]);
    Puzzle {
        id: "one-way".to_string(),
        title: String::new(),
        author: String::new(),
        rows: 3,
        cols: 3,
        solution,
        clues_across: Vec::new(),
        clues_down: Vec::new(),
    }
}

#[test]
fn arrow_moves_one_open_cell_and_sets_direction() {
    let bench = Bench::new();
    let mut session = fresh();
    assert!(session.panel.include_gloss);
    assert_eq!(session.state.direction, Dir::Across);

    act(&mut session, &bench, Action::Navigate(Nav::Right), true);
    assert_eq!(session.state.cursor, (0, 1));
    assert_eq!(session.state.direction, Dir::Across);

    act(&mut session, &bench, Action::Navigate(Nav::Right), true);
    assert_eq!(session.state.cursor, (0, 2));
    assert_eq!(session.state.direction, Dir::Across);

    act(&mut session, &bench, Action::Navigate(Nav::Down), true);
    assert_eq!(session.state.cursor, (1, 2));
    assert_eq!(session.state.direction, Dir::Down);

    act(&mut session, &bench, Action::Navigate(Nav::Left), true);
    assert_eq!(session.state.cursor, (1, 1));
    assert_eq!(session.state.direction, Dir::Across);

    let mut session = fresh();
    act(&mut session, &bench, Action::ToggleDirection, true);
    act(&mut session, &bench, Action::Navigate(Nav::Down), true);
    assert_eq!(session.state.cursor, (1, 0));
    assert_eq!(session.state.direction, Dir::Down);
    act(&mut session, &bench, Action::Navigate(Nav::Right), true);
    assert_eq!(session.state.cursor, (1, 1));
    assert_eq!(session.state.direction, Dir::Across);
}

#[test]
fn arrow_at_an_edge_or_block_does_not_move() {
    let bench = Bench::new();
    let mut session = fresh();

    act(&mut session, &bench, Action::Navigate(Nav::Left), true);
    assert_eq!(session.state.cursor, (0, 0));
    assert_eq!(session.state.direction, Dir::Across);

    act(&mut session, &bench, Action::Navigate(Nav::Up), true);
    assert_eq!(session.state.cursor, (0, 0));
    assert_eq!(session.state.direction, Dir::Down);

    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 0, col: 2 },
        true,
    );
    act(&mut session, &bench, Action::Navigate(Nav::Right), true);
    assert_eq!(session.state.cursor, (0, 2));
    assert_eq!(session.state.direction, Dir::Across);

    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 2, col: 2 },
        true,
    );
    act(&mut session, &bench, Action::Navigate(Nav::Down), true);
    assert_eq!(session.state.cursor, (2, 2));
    assert_eq!(session.state.direction, Dir::Down);

    let mut puzzle = load_square();
    puzzle.solution[1] = None;
    let mut session = Session::from_puzzle(puzzle, 1);
    act(&mut session, &bench, Action::Navigate(Nav::Right), true);
    assert_eq!(session.state.cursor, (0, 0));
    assert_eq!(session.state.direction, Dir::Across);
    act(&mut session, &bench, Action::Navigate(Nav::Down), true);
    assert_eq!(session.state.cursor, (1, 0));
    assert_eq!(session.state.direction, Dir::Down);
}

#[test]
fn tab_moves_to_the_next_entry_and_wraps() {
    let bench = Bench::new();
    let mut session = fresh();

    act(&mut session, &bench, Action::NextEntry, true);
    assert_eq!(session.state.cursor, (1, 0));
    assert_eq!(session.state.direction, Dir::Across);
    act(&mut session, &bench, Action::NextEntry, true);
    assert_eq!(session.state.cursor, (2, 0));
    act(&mut session, &bench, Action::NextEntry, true);
    assert_eq!(session.state.cursor, (0, 0));

    act(&mut session, &bench, Action::PrevEntry, true);
    assert_eq!(session.state.cursor, (2, 0));
    assert_eq!(session.state.direction, Dir::Across);

    session.state.letters[3] = Some('A');
    session.state.letters[4] = Some('R');
    session.state.cursor = (0, 1);
    act(&mut session, &bench, Action::NextEntry, true);
    assert_eq!(session.state.cursor, (1, 2));

    session.state.cursor = (0, 0);
    session.state.letters[6] = Some('D');
    session.state.letters[7] = Some('E');
    act(&mut session, &bench, Action::PrevEntry, true);
    assert_eq!(session.state.cursor, (2, 2));
}

#[test]
fn space_toggles_only_when_the_cell_is_in_both_entries() {
    let bench = Bench::new();
    let mut session = fresh();
    act(&mut session, &bench, Action::ToggleDirection, true);
    assert_eq!(session.state.direction, Dir::Down);
    act(&mut session, &bench, Action::ToggleDirection, true);
    assert_eq!(session.state.direction, Dir::Across);

    let mut session = Session::from_puzzle(one_direction(), 1);
    act(&mut session, &bench, Action::ToggleDirection, true);
    assert_eq!(session.state.direction, Dir::Across);
    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 1, col: 0 },
        true,
    );
    act(&mut session, &bench, Action::Navigate(Nav::Down), true);
    assert_eq!(session.state.cursor, (1, 0));
    assert_eq!(session.state.direction, Dir::Down);
}

#[test]
fn set_cursor_lands_on_an_open_cell() {
    let bench = Bench::new();
    let mut session = fresh();
    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 2, col: 2 },
        true,
    );
    assert_eq!(session.state.cursor, (2, 2));
    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 0, col: 3 },
        true,
    );
    assert_eq!(session.state.cursor, (2, 2));
    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 9, col: 9 },
        true,
    );
    assert_eq!(session.state.cursor, (2, 2));

    let mut puzzle = load_square();
    puzzle.solution[1] = None;
    let mut session = Session::from_puzzle(puzzle, 1);
    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 0, col: 1 },
        true,
    );
    assert_eq!(session.state.cursor, (0, 0));
}

#[test]
fn typing_advances_within_the_entry() {
    let bench = Bench::new();
    let mut session = fresh();
    let before = letters(&session);
    act(&mut session, &bench, Action::TypeLetter('1'), true);
    act(&mut session, &bench, Action::TypeLetter(' '), true);
    assert_eq!(letters(&session), before);
    assert_eq!(session.state.cursor, (0, 0));

    act(&mut session, &bench, Action::TypeLetter('b'), true);
    assert_eq!(letters(&session), "B........");
    assert_eq!(session.state.cursor, (0, 1));
    assert_eq!(session.state.marks[0], Mark::None);
    act(&mut session, &bench, Action::TypeLetter('a'), true);
    assert_eq!(letters(&session), "BA.......");
    assert_eq!(session.state.cursor, (0, 2));
}

#[test]
fn auto_advance_moves_to_the_next_entry_when_the_word_is_full() {
    let bench = Bench::new();
    let mut session = fresh();
    for ch in ['b', 'a', 'x'] {
        act(&mut session, &bench, Action::TypeLetter(ch), true);
    }
    assert_eq!(letters(&session), "BAX......");
    assert_eq!(session.state.cursor, (1, 0));
    assert_eq!(session.state.direction, Dir::Across);
    assert_eq!(session.state.phase, Phase::Playing);

    let mut session = fresh();
    session.state.letters[0] = Some('B');
    session.state.letters[2] = Some('D');
    session.state.cursor = (0, 1);
    act(&mut session, &bench, Action::TypeLetter('a'), true);
    assert_eq!(letters(&session), "BAD......");
    assert_eq!(session.state.cursor, (1, 0));

    let mut session = fresh();
    for ch in ['b', 'a', 'd'] {
        act(&mut session, &bench, Action::TypeLetter(ch), false);
    }
    assert_eq!(letters(&session), "BAD......");
    assert_eq!(session.state.cursor, (0, 2));
    assert_eq!(session.state.phase, Phase::Playing);
}

#[test]
fn backspace_clears_or_steps_back_and_delete_does_not_move() {
    let bench = Bench::new();
    let mut session = fresh();
    act(&mut session, &bench, Action::TypeLetter('b'), true);
    assert_eq!(session.state.cursor, (0, 1));
    act(&mut session, &bench, Action::Backspace, true);
    assert_eq!(session.state.cursor, (0, 0));
    assert_eq!(letters(&session), ".........");

    act(&mut session, &bench, Action::TypeLetter('b'), true);
    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 0, col: 0 },
        true,
    );
    act(&mut session, &bench, Action::Backspace, true);
    assert_eq!(session.state.cursor, (0, 0));
    assert_eq!(letters(&session), ".........");

    act(&mut session, &bench, Action::TypeLetter('b'), true);
    act(&mut session, &bench, Action::Delete, true);
    assert_eq!(session.state.cursor, (0, 1));
    assert_eq!(letters(&session), "B........");
    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 0, col: 0 },
        true,
    );
    act(&mut session, &bench, Action::Delete, true);
    assert_eq!(session.state.cursor, (0, 0));
    assert_eq!(letters(&session), ".........");
    assert_eq!(session.state.marks[0], Mark::None);
}

#[test]
fn check_writes_wrong_or_correct_and_not_the_solution() {
    let bench = Bench::new();
    let mut session = fresh();
    act(&mut session, &bench, Action::TypeLetter('x'), true);
    let typed = session.state.letters.clone();
    act(&mut session, &bench, Action::CheckLetter, true);
    assert_eq!(session.state.letters, typed);
    assert_eq!(session.state.letters[0], Some('X'));
    assert_eq!(session.puzzle.solution[0], Some('B'));
    assert_eq!(session.state.marks[0], Mark::None);
    assert_eq!(session.state.marks[1], Mark::Wrong);
    assert_eq!(session.state.cursor, (0, 1));

    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 0, col: 0 },
        true,
    );
    act(&mut session, &bench, Action::CheckLetter, true);
    assert_eq!(session.state.letters[0], Some('X'));
    assert_eq!(session.state.marks[0], Mark::Wrong);

    act(&mut session, &bench, Action::CheckWord, true);
    assert_eq!(session.state.letters[0], Some('X'));
    assert!(session.state.letters[1].is_none());
    assert!(session.state.letters[2].is_none());
    assert_eq!(
        &session.state.marks[..3],
        &[Mark::Wrong, Mark::Wrong, Mark::Wrong]
    );
    assert!(session.state.marks[3..]
        .iter()
        .all(|mark| *mark == Mark::None));
    assert_eq!(session.state.phase, Phase::Playing);
    assert!(!session.state.helped);

    let mut session = fresh();
    let before = session.state.letters.clone();
    act(&mut session, &bench, Action::CheckPuzzle, true);
    assert_eq!(session.state.letters, before);
    assert!(session.state.letters.iter().all(|cell| cell.is_none()));
    assert!(session.state.marks.iter().all(|mark| *mark == Mark::Wrong));
    assert_eq!(session.state.phase, Phase::Playing);

    let mut session = fresh();
    act(&mut session, &bench, Action::TypeLetter('b'), true);
    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 0, col: 0 },
        true,
    );
    act(&mut session, &bench, Action::CheckLetter, true);
    assert_eq!(session.state.letters[0], Some('B'));
    assert_eq!(session.state.marks[0], Mark::Correct);
    assert!(!session.state.helped);
}

#[test]
fn reveal_writes_the_solution_and_sets_helped() {
    let bench = Bench::new();
    let mut session = fresh();
    act(&mut session, &bench, Action::RevealLetter, true);
    assert_eq!(letters(&session), "B........");
    assert_eq!(session.state.marks[0], Mark::Revealed);
    assert!(session.state.marks[1..]
        .iter()
        .all(|mark| *mark == Mark::None));
    assert!(session.state.helped);
    assert_eq!(session.state.phase, Phase::Playing);

    act(&mut session, &bench, Action::RevealWord, true);
    assert_eq!(letters(&session), "BAD......");
    assert_eq!(
        &session.state.marks[..3],
        &[Mark::Revealed, Mark::Revealed, Mark::Revealed]
    );
    assert!(session.state.helped);

    let mut session = fresh();
    act(&mut session, &bench, Action::RevealPuzzle, true);
    assert_eq!(letters(&session), "BADAREDEN");
    assert!(session
        .state
        .marks
        .iter()
        .all(|mark| *mark == Mark::Revealed));
    assert!(session.state.helped);
    assert_eq!(session.state.phase, Phase::Solved);
}

#[test]
fn helped_is_not_cleared_on_the_same_puzzle() {
    let bench = Bench::new();
    let mut session = fresh();
    act(&mut session, &bench, Action::RevealLetter, true);
    act(&mut session, &bench, Action::Delete, true);
    assert_eq!(letters(&session), ".........");
    assert_eq!(session.state.marks[0], Mark::None);
    assert!(session.state.helped);
    act(&mut session, &bench, Action::TypeLetter('z'), true);
    assert!(session.state.helped);
    assert_eq!(session.state.phase, Phase::Playing);
}

#[test]
fn typing_the_solution_completes_the_puzzle() {
    let bench = Bench::new();
    let mut session = fresh();
    for ch in ['b', 'a', 'd', 'a', 'r', 'e', 'd', 'e', 'n'] {
        act(&mut session, &bench, Action::TypeLetter(ch), true);
    }
    assert_eq!(letters(&session), "BADAREDEN");
    assert_eq!(session.state.phase, Phase::Solved);
    assert!(!session.state.helped);
    assert!(session.state.marks.iter().all(|mark| *mark == Mark::None));
}

#[test]
fn solved_actions_other_than_new_puzzle_do_nothing() {
    let bench = Bench::new();
    let mut session = fresh();
    act(&mut session, &bench, Action::RevealPuzzle, true);
    let state = session.state.clone();
    let panel = session.panel.clone();
    let actions = [
        Action::Navigate(Nav::Left),
        Action::NextEntry,
        Action::PrevEntry,
        Action::ToggleDirection,
        Action::SetCursor { row: 1, col: 1 },
        Action::TypeLetter('Z'),
        Action::Backspace,
        Action::Delete,
        Action::CheckLetter,
        Action::CheckWord,
        Action::CheckPuzzle,
        Action::RevealLetter,
        Action::RevealWord,
        Action::RevealPuzzle,
        Action::ThesaurusOpen,
        Action::ThesaurusClose,
        Action::ThesaurusQuery("happy".to_string()),
        Action::ThesaurusPick("BAD".to_string()),
        Action::ThesaurusSetFilter {
            name: "gloss".to_string(),
            value: false,
        },
    ];
    for action in actions {
        assert!(reduce(&mut session, action, &bench.ctx(true)).is_ok());
    }
    assert_eq!(session.state, state);
    assert_eq!(session.panel, panel);
    assert_eq!(session.state.phase, Phase::Solved);
}

#[test]
fn escape_closes_the_thesaurus_and_does_not_quit() {
    let bench = Bench::new();
    let mut session = fresh();
    act(&mut session, &bench, Action::ThesaurusOpen, true);
    assert!(session.panel.open);
    act(
        &mut session,
        &bench,
        Action::ThesaurusQuery("good".to_string()),
        true,
    );
    act(&mut session, &bench, Action::ThesaurusClose, true);
    assert!(!session.panel.open);
    assert_eq!(session.state.phase, Phase::Playing);
    assert_eq!(letters(&session), ".........");
    assert_eq!(session.state.cursor, (0, 0));
}

#[test]
fn gloss_query_returns_the_headword() {
    let bench = Bench::senses();
    let mut session = fresh();
    assert!(session.panel.include_gloss);
    act(&mut session, &bench, Action::ThesaurusOpen, true);
    act(
        &mut session,
        &bench,
        Action::ThesaurusQuery("good".to_string()),
        true,
    );
    let results = session.panel.results.expect("query results");
    assert_eq!(results.query_normalized, "good");
    let bad = results
        .candidates
        .iter()
        .find(|candidate| candidate.word == "bad")
        .expect("gloss query returns the headword");
    assert_eq!(bad.source, CandidateSource::GlossMatch);
    assert!(results
        .candidates
        .iter()
        .any(|candidate| candidate.word == "ill"));
}

#[test]
fn query_opens_the_panel() {
    let bench = Bench::senses();
    let mut session = fresh();
    assert!(!session.panel.open);
    act(
        &mut session,
        &bench,
        Action::ThesaurusQuery("good".to_string()),
        true,
    );
    assert!(session.panel.open);
    let results = session.panel.results.expect("query results");
    assert!(results.candidates.iter().any(|candidate| candidate.word == "bad"));
}

#[test]
fn thesaurus_filters_pick_and_keeps_the_answer() {
    let bench = Bench::senses();
    let mut session = fresh();
    act(
        &mut session,
        &bench,
        Action::ThesaurusSetFilter {
            name: "length".to_string(),
            value: false,
        },
        true,
    );
    act(
        &mut session,
        &bench,
        Action::ThesaurusSetFilter {
            name: "pattern".to_string(),
            value: false,
        },
        true,
    );
    act(
        &mut session,
        &bench,
        Action::ThesaurusSetFilter {
            name: "excludeFilled".to_string(),
            value: false,
        },
        true,
    );
    act(
        &mut session,
        &bench,
        Action::ThesaurusSetFilter {
            name: "gloss".to_string(),
            value: false,
        },
        true,
    );
    assert!(!session.panel.match_length);
    assert!(!session.panel.match_pattern);
    assert!(!session.panel.exclude_filled);
    assert!(!session.panel.include_gloss);
    act(
        &mut session,
        &bench,
        Action::ThesaurusSetFilter {
            name: "nope".to_string(),
            value: true,
        },
        true,
    );
    assert!(!session.panel.match_length);

    act(
        &mut session,
        &bench,
        Action::ThesaurusSetFilter {
            name: "length".to_string(),
            value: true,
        },
        true,
    );
    act(
        &mut session,
        &bench,
        Action::ThesaurusSetFilter {
            name: "pattern".to_string(),
            value: true,
        },
        true,
    );
    act(
        &mut session,
        &bench,
        Action::ThesaurusSetFilter {
            name: "excludeFilled".to_string(),
            value: true,
        },
        true,
    );
    act(
        &mut session,
        &bench,
        Action::ThesaurusQuery("ill".to_string()),
        true,
    );
    let results = session.panel.results.as_ref().unwrap();
    let bad = results
        .candidates
        .iter()
        .find(|candidate| candidate.word == "bad")
        .expect("the puzzle answer stays in the results");
    assert_eq!(bad.source, CandidateSource::Synonym);

    act(&mut session, &bench, Action::TypeLetter('b'), true);
    act(
        &mut session,
        &bench,
        Action::SetCursor { row: 0, col: 0 },
        true,
    );
    let before = letters(&session);
    let cursor = session.state.cursor;
    act(
        &mut session,
        &bench,
        Action::ThesaurusPick("NO".to_string()),
        true,
    );
    assert_eq!(session.panel.status.as_deref(), Some("doesn't fit"));
    assert_eq!(letters(&session), before);
    assert_eq!(session.state.cursor, cursor);

    act(
        &mut session,
        &bench,
        Action::ThesaurusPick("CAT".to_string()),
        true,
    );
    assert_eq!(session.panel.status.as_deref(), Some("doesn't fit"));
    assert_eq!(letters(&session), before);

    act(
        &mut session,
        &bench,
        Action::ThesaurusPick("bad".to_string()),
        true,
    );
    assert!(session.panel.status.is_none());
    assert_eq!(letters(&session), "BAD......");
    assert_eq!(
        &session.state.marks[..3],
        &[Mark::None, Mark::None, Mark::None]
    );
    assert!(!session.state.helped);
    assert_eq!(session.state.cursor, (1, 0));
    assert_eq!(session.state.phase, Phase::Playing);

    let mut session = fresh();
    act(
        &mut session,
        &bench,
        Action::ThesaurusPick("bad".to_string()),
        false,
    );
    assert_eq!(letters(&session), "BAD......");
    assert_eq!(session.state.cursor, (0, 0));

    for word in ["bad", "are", "den"] {
        act(
            &mut session,
            &bench,
            Action::ThesaurusPick(word.to_string()),
            true,
        );
    }
    assert_eq!(letters(&session), "BADAREDEN");
    assert_eq!(session.state.phase, Phase::Solved);
    assert!(!session.state.helped);
}

#[test]
fn exclude_filled_drops_another_entry_and_not_by_hiding_answers() {
    let bench = Bench::senses();
    let mut session = fresh();
    session.state.letters[6] = Some('D');
    session.state.letters[7] = Some('E');
    session.state.letters[8] = Some('N');
    act(&mut session, &bench, Action::ThesaurusOpen, true);
    act(
        &mut session,
        &bench,
        Action::ThesaurusQuery("lair".to_string()),
        true,
    );
    let results = session.panel.results.as_ref().unwrap();
    assert!(results
        .candidates
        .iter()
        .all(|candidate| candidate.word != "den"));

    act(
        &mut session,
        &bench,
        Action::ThesaurusSetFilter {
            name: "excludeFilled".to_string(),
            value: false,
        },
        true,
    );
    let results = session.panel.results.as_ref().unwrap();
    assert!(results
        .candidates
        .iter()
        .any(|candidate| candidate.word == "den"));
}
