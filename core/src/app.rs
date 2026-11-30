//! Reducer session. `Puzzle` and `PlayState` do not derive serde.

use rand::rngs::StdRng;
use rand::SeedableRng;

use crate::fill::Entry;
use crate::lexicon::Lexicon;
use crate::play::{Mark, Nav, Phase, PlayState};
use crate::puzzle::Puzzle;
use crate::template::{Dir, Template};
use crate::thesaurus::{ThesaurusIndex, ThesaurusPanel};
use crate::wordlist::WordList;

/// Why `NewPuzzle` stopped. Other actions do not return this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenStop {
    Timeout,
    Exhausted,
    NoTemplate,
    Unclued,
    NoLexicon,
}

impl std::fmt::Display for GenStop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            GenStop::Timeout => "timed out",
            GenStop::Exhausted => "no fill",
            GenStop::NoTemplate => "no template",
            GenStop::Unclued => "missing clue",
            GenStop::NoLexicon => "no lexicon",
        })
    }
}

impl std::error::Error for GenStop {}

/// One reducer input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    NewPuzzle { seed: Option<u64> },
    Navigate(Nav),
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
    ThesaurusSetFilter { name: String, value: bool },
}

/// Borrowed inputs for `reduce`. The clock is not one of them.
pub struct Ctx<'a> {
    pub lexicon: &'a Lexicon,
    pub thesaurus: &'a ThesaurusIndex,
    pub source: &'a dyn PuzzleSource,
    pub auto_advance: bool,
    pub scan_attempts: u32,
}

/// The only generation entry. `SeedSource` is the production type.
pub trait PuzzleSource {
    fn puzzle_for_seed(&self, seed: u64) -> Result<Puzzle, GenStop>;
}

/// Builds a puzzle from the lexicon word list. The body is a stub.
pub struct SeedSource<'a> {
    words: &'a WordList,
}

impl<'a> SeedSource<'a> {
    pub fn new(words: &'a WordList) -> Self {
        Self { words }
    }
}

impl PuzzleSource for SeedSource<'_> {
    fn puzzle_for_seed(&self, seed: u64) -> Result<Puzzle, GenStop> {
        let _ = (self.words, seed);
        Err(GenStop::NoTemplate)
    }
}

/// Test and failure source. Always `NoLexicon`.
#[derive(Debug, Clone, Copy)]
pub struct RejectingSource;

impl PuzzleSource for RejectingSource {
    fn puzzle_for_seed(&self, _seed: u64) -> Result<Puzzle, GenStop> {
        Err(GenStop::NoLexicon)
    }
}

/// Play session. Desktop stores this behind a mutex and does not define another session.
#[derive(Debug, Clone)]
pub struct Session {
    pub puzzle: Puzzle,
    pub state: PlayState,
    pub rng: StdRng,
    pub panel: ThesaurusPanel,
}

impl Session {
    /// Builds a session from a puzzle without calling the solver. `helped` starts false.
    pub fn from_puzzle(puzzle: Puzzle, seed: u64) -> Self {
        let n = puzzle.solution.len();
        Self {
            puzzle,
            state: PlayState {
                puzzle_id: format!("seed-{seed}"),
                seed,
                letters: vec![None; n],
                marks: vec![Mark::None; n],
                cursor: (0, 0),
                direction: Dir::Across,
                phase: Phase::Playing,
                helped: false,
                elapsed_ms: 0,
            },
            rng: StdRng::seed_from_u64(seed),
            panel: ThesaurusPanel::default(),
        }
    }

    /// A 10×10 of blocks, empty clues, seed 0. Shown only while install is in progress.
    pub fn installing() -> Self {
        let puzzle = Puzzle {
            id: "seed-0".to_string(),
            title: String::new(),
            author: String::new(),
            rows: 10,
            cols: 10,
            solution: vec![None; 100],
            clues_across: Vec::new(),
            clues_down: Vec::new(),
        };
        Self::from_puzzle(puzzle, 0)
    }
}

/// Attaches clues to a filled template. The body is a stub.
pub fn assemble(
    template: &Template,
    words: &[Entry],
    lexicon: &Lexicon,
    seed: u64,
) -> Result<Puzzle, GenStop> {
    let _ = (template, words, lexicon, seed);
    Err(GenStop::Unclued)
}

/// Only `NewPuzzle` can return `Err`, and then the session is unchanged.
/// The stub accepts every action and leaves the session as it was.
pub fn reduce(session: &mut Session, action: Action, ctx: &Ctx<'_>) -> Result<(), GenStop> {
    let _ = (session, action, ctx);
    Ok(())
}
