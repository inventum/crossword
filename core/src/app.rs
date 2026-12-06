//! Reducer session. `Puzzle` and `PlayState` do not derive serde.

use std::collections::HashSet;
#[cfg(feature = "native-io")]
use std::path::Path;
use std::time::Duration;

use rand::rngs::StdRng;
use rand::SeedableRng;
use sha2::{Digest, Sha256};

use crate::fill::{self, Entry, FillParams, Status};
use crate::lexicon::Lexicon;
use crate::persist::{self, DirectionName, MarkName, PersistError, ProgressFile};
use crate::play::{self, Mark, Phase, PlayState};
use crate::puzzle::{Clue, Puzzle};
use crate::puzzle_file;
use crate::template::{Dir, Template};
use crate::template_gen::{generate_template, GenError, GenParams, Stop};
use crate::thesaurus::{CandidateFilter, Pattern, ThesaurusIndex, ThesaurusPanel};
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
    Navigate(crate::play::Nav),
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

/// Builds a puzzle from the lexicon word list.
///
/// `new` takes the lexicon. The fill list is `lexicon.word_list()`.
pub struct SeedSource<'a> {
    words: &'a WordList,
    lexicon: &'a Lexicon,
}

impl<'a> SeedSource<'a> {
    pub fn new(lexicon: &'a Lexicon) -> Self {
        Self {
            words: lexicon.word_list(),
            lexicon,
        }
    }
}

impl PuzzleSource for SeedSource<'_> {
    fn puzzle_for_seed(&self, seed: u64) -> Result<Puzzle, GenStop> {
        let mut params = GenParams::for_size(10, 10);
        params.time_budget = Duration::from_secs(5);
        let generated = generate_template(10, 10, &params, seed).map_err(gen_stop)?;
        let filled = fill::fill(
            &generated.template,
            self.words,
            &FillParams {
                seed,
                time_budget: Duration::from_secs(5),
                node_budget_per_attempt: 20_000,
            },
        );
        match filled.status {
            Status::Solved => assemble(&generated.template, &filled.entries, self.lexicon, seed),
            Status::Timeout => Err(GenStop::Timeout),
            Status::Exhausted => Err(GenStop::Exhausted),
            Status::NoTemplate => Err(GenStop::NoTemplate),
        }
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

/// Attaches clues from `lexicon` to a filled template.
///
/// A slot with no placed word, or a word with no clue, is `Unclued`.
pub fn assemble(
    template: &Template,
    words: &[Entry],
    lexicon: &Lexicon,
    seed: u64,
) -> Result<Puzzle, GenStop> {
    let cells = template.rows.saturating_mul(template.cols);
    if template.rows == 0
        || template.cols == 0
        || template.slots.is_empty()
        || template.white.len() != cells
    {
        return Err(GenStop::NoTemplate);
    }
    let mut solution = vec![None; cells];
    for slot in &template.slots {
        let Some(word) = words.iter().find(|word| {
            word.dir == slot.dir
                && word.row == slot.start.0
                && word.col == slot.start.1
                && word.answer.chars().count() == slot.len
        }) else {
            return Err(GenStop::Unclued);
        };
        if lexicon.clue(&word.answer).is_none() {
            return Err(GenStop::Unclued);
        }
        if slot.cells.len() != slot.len {
            return Err(GenStop::NoTemplate);
        }
        for (offset, ch) in word.answer.chars().enumerate() {
            if !ch.is_ascii_alphabetic() {
                return Err(GenStop::Unclued);
            }
            let letter = ch.to_ascii_uppercase();
            let index = slot.cells[offset];
            if index >= solution.len() {
                return Err(GenStop::NoTemplate);
            }
            if let Some(existing) = solution[index] {
                if existing != letter {
                    return Err(GenStop::Unclued);
                }
            } else {
                solution[index] = Some(letter);
            }
        }
    }
    for (index, white) in template.white.iter().enumerate() {
        if *white && solution[index].is_none() {
            return Err(GenStop::Unclued);
        }
        if !*white {
            solution[index] = None;
        }
    }
    let mut puzzle = Puzzle {
        id: format!("seed-{seed}"),
        title: String::new(),
        author: String::new(),
        rows: template.rows,
        cols: template.cols,
        solution,
        clues_across: Vec::new(),
        clues_down: Vec::new(),
    };
    puzzle.clues_across = clue_list(&puzzle, Dir::Across, lexicon)?;
    puzzle.clues_down = clue_list(&puzzle, Dir::Down, lexicon)?;
    Ok(puzzle)
}

/// Lowercase hex digest of `puzzle_file::canonical_bytes`. This is `puzzleSha256`.
pub fn puzzle_sha256(puzzle: &Puzzle) -> String {
    let bytes = puzzle_file::canonical_bytes(&puzzle_file::to_file(puzzle));
    hex_encode(Sha256::digest(bytes).as_slice())
}

/// Saved progress for `elapsed_ms`. `completed_at` is stored as given.
///
/// This does not read a clock. The desktop shell passes the live elapsed time
/// and sets `completed_at` only when the phase is solved.
pub fn progress_file(
    session: &Session,
    elapsed_ms: u64,
    completed_at: Option<String>,
) -> ProgressFile {
    ProgressFile {
        schema_version: 1,
        puzzle_id: session.state.puzzle_id.clone(),
        puzzle_sha256: puzzle_sha256(&session.puzzle),
        seed: session.state.seed,
        letters: session
            .state
            .letters
            .iter()
            .copied()
            .map(|letter| letter.map(|ch| ch.to_string()))
            .collect(),
        marks: session.state.marks.iter().copied().map(mark_name).collect(),
        cursor: crate::persist::ProgressCursor {
            row: session.state.cursor.0,
            col: session.state.cursor.1,
        },
        direction: match session.state.direction {
            Dir::Across => DirectionName::Across,
            Dir::Down => DirectionName::Down,
        },
        helped: session.state.helped,
        elapsed_ms,
        completed_at,
    }
}

/// Checks the digest, schema, lengths, and cursor, then copies `file` into the session.
///
/// A mismatch leaves the session unchanged.
pub fn apply_saved(session: &mut Session, file: ProgressFile) -> Result<(), PersistError> {
    let digest = puzzle_sha256(&session.puzzle);
    if file.puzzle_sha256 != digest {
        return Err(PersistError::HashMismatch);
    }
    let file = persist::checked(file)?;
    if file.letters.len() != session.puzzle.solution.len()
        || file.marks.len() != session.puzzle.solution.len()
        || file.cursor.row >= session.puzzle.rows
        || file.cursor.col >= session.puzzle.cols
    {
        return Err(PersistError::NotFound);
    }
    apply_progress(session, &file);
    Ok(())
}

/// Loads `path` with that digest and copies the file into the session only on `Ok`.
///
/// `elapsed_ms` becomes the file's `elapsedMs`. This does not read a clock.
#[cfg(feature = "native-io")]
pub fn resume(session: &mut Session, path: &Path) -> Result<(), PersistError> {
    let digest = puzzle_sha256(&session.puzzle);
    let file = persist::load(path, &digest)?;
    apply_saved(session, file)
}

fn mark_name(mark: Mark) -> MarkName {
    match mark {
        Mark::None => MarkName::None,
        Mark::Wrong => MarkName::Wrong,
        Mark::Correct => MarkName::Correct,
        Mark::Revealed => MarkName::Revealed,
    }
}

/// Only `NewPuzzle` can return `Err`, and then the session is unchanged.
pub fn reduce(session: &mut Session, action: Action, ctx: &Ctx<'_>) -> Result<(), GenStop> {
    if session.state.phase != Phase::Playing && !matches!(action, Action::NewPuzzle { .. }) {
        return Ok(());
    }
    match action {
        Action::NewPuzzle { seed } => new_puzzle(session, seed, ctx),
        Action::Navigate(nav) => {
            play::navigate(&session.puzzle, &mut session.state, nav);
            Ok(())
        }
        Action::NextEntry => {
            play::step_entry(&session.puzzle, &mut session.state, 1);
            Ok(())
        }
        Action::PrevEntry => {
            play::step_entry(&session.puzzle, &mut session.state, -1);
            Ok(())
        }
        Action::ToggleDirection => {
            play::toggle_direction(&session.puzzle, &mut session.state);
            Ok(())
        }
        Action::SetCursor { row, col } => {
            play::set_cursor(&session.puzzle, &mut session.state, row, col);
            Ok(())
        }
        Action::TypeLetter(ch) => {
            play::type_letter(&session.puzzle, &mut session.state, ch, ctx.auto_advance);
            Ok(())
        }
        Action::Backspace => {
            play::backspace(&session.puzzle, &mut session.state);
            Ok(())
        }
        Action::Delete => {
            play::delete_letter(&session.puzzle, &mut session.state);
            Ok(())
        }
        Action::CheckLetter => {
            play::check_letter(&session.puzzle, &mut session.state);
            Ok(())
        }
        Action::CheckWord => {
            play::check_word(&session.puzzle, &mut session.state);
            Ok(())
        }
        Action::CheckPuzzle => {
            play::check_puzzle(&session.puzzle, &mut session.state);
            Ok(())
        }
        Action::RevealLetter => {
            play::reveal_letter(&session.puzzle, &mut session.state);
            Ok(())
        }
        Action::RevealWord => {
            play::reveal_word(&session.puzzle, &mut session.state);
            Ok(())
        }
        Action::RevealPuzzle => {
            play::reveal_puzzle(&session.puzzle, &mut session.state);
            Ok(())
        }
        Action::ThesaurusOpen => {
            session.panel.open = true;
            Ok(())
        }
        Action::ThesaurusClose => {
            session.panel.open = false;
            Ok(())
        }
        Action::ThesaurusQuery(text) => {
            thesaurus_query(session, ctx, text);
            Ok(())
        }
        Action::ThesaurusPick(word) => {
            thesaurus_pick(session, ctx.auto_advance, &word);
            Ok(())
        }
        Action::ThesaurusSetFilter { name, value } => {
            thesaurus_set_filter(session, ctx, &name, value);
            Ok(())
        }
    }
}

const DOES_NOT_FIT: &str = "doesn't fit";

fn new_puzzle(session: &mut Session, seed: Option<u64>, ctx: &Ctx<'_>) -> Result<(), GenStop> {
    let (seed, puzzle) = match seed {
        Some(seed) => (seed, ctx.source.puzzle_for_seed(seed)?),
        None => scan_forward(session.state.seed, ctx)?,
    };
    *session = Session::from_puzzle(puzzle, seed);
    session.state.elapsed_ms = 0;
    session.state.helped = false;
    Ok(())
}

/// `None` walks `seed + 1`, `seed + 2`, … and stops at the first solved puzzle.
/// `scan_attempts` is the number of tries. `Some` does not call this.
fn scan_forward(current: u64, ctx: &Ctx<'_>) -> Result<(u64, Puzzle), GenStop> {
    let mut last = GenStop::Exhausted;
    let mut step = 1u64;
    let limit = u64::from(ctx.scan_attempts);
    while step <= limit {
        let seed = current.saturating_add(step);
        match ctx.source.puzzle_for_seed(seed) {
            Ok(puzzle) => return Ok((seed, puzzle)),
            Err(err) => last = err,
        }
        step = step.saturating_add(1);
    }
    Err(last)
}

fn gen_stop(err: GenError) -> GenStop {
    match err {
        GenError::Exhausted {
            stop: Stop::Time, ..
        } => GenStop::Timeout,
        GenError::Exhausted { .. } | GenError::TooSmall { .. } | GenError::BadWindow { .. } => {
            GenStop::NoTemplate
        }
    }
}

fn clue_list(puzzle: &Puzzle, dir: Dir, lexicon: &Lexicon) -> Result<Vec<Clue>, GenStop> {
    let mut clues = Vec::new();
    for entry in play::entries_in(puzzle, dir) {
        let text = lexicon
            .clue(&entry.answer)
            .ok_or(GenStop::Unclued)?
            .to_string();
        clues.push(Clue {
            number: entry.number,
            text,
        });
    }
    Ok(clues)
}

fn thesaurus_query(session: &mut Session, ctx: &Ctx<'_>, text: String) {
    // The search box is on screen before Enter. A query is what opens the list.
    session.panel.open = true;
    session.panel.query = text;
    session.panel.status = None;
    refresh_thesaurus(session, ctx);
}

fn thesaurus_set_filter(session: &mut Session, ctx: &Ctx<'_>, name: &str, value: bool) {
    let known = match name {
        "length" => {
            session.panel.match_length = value;
            true
        }
        "pattern" => {
            session.panel.match_pattern = value;
            true
        }
        "excludeFilled" => {
            session.panel.exclude_filled = value;
            true
        }
        "gloss" => {
            session.panel.include_gloss = value;
            true
        }
        _ => false,
    };
    if known && (!session.panel.query.is_empty() || session.panel.results.is_some()) {
        refresh_thesaurus(session, ctx);
    }
}

fn thesaurus_pick(session: &mut Session, auto_advance: bool, word: &str) {
    let direction = session.state.direction;
    let (row, col) = session.state.cursor;
    let Some(entry) = play::entry_at(&session.puzzle, direction, row, col) else {
        session.panel.status = Some(DOES_NOT_FIT.to_string());
        return;
    };
    let cells = play::cells_of(&entry, direction);
    let filled: Vec<Option<char>> = cells
        .iter()
        .map(|&(cell_row, cell_col)| {
            play::letter_at(&session.puzzle, &session.state, cell_row, cell_col)
        })
        .collect();
    let pattern = Pattern::from_cells(&filled);
    if word.chars().count() != cells.len() || !pattern.matches(word) {
        session.panel.status = Some(DOES_NOT_FIT.to_string());
        return;
    }
    for (&(cell_row, cell_col), ch) in cells.iter().zip(word.chars()) {
        let Some(index) = play::cell_index(&session.puzzle, cell_row, cell_col) else {
            continue;
        };
        if index < session.state.letters.len() && index < session.state.marks.len() {
            session.state.letters[index] = Some(ch.to_ascii_uppercase());
            session.state.marks[index] = Mark::None;
        }
    }
    session.panel.status = None;
    if auto_advance {
        play::step_entry(&session.puzzle, &mut session.state, 1);
    }
    play::finish_if_solved(&session.puzzle, &mut session.state);
}

fn refresh_thesaurus(session: &mut Session, ctx: &Ctx<'_>) {
    let filter = candidate_filter(session);
    let result = ctx.thesaurus.search(&session.panel.query, &filter, 50);
    session.panel.results = Some(result);
}

fn candidate_filter(session: &Session) -> CandidateFilter {
    let direction = session.state.direction;
    let (row, col) = session.state.cursor;
    let current = play::entry_at(&session.puzzle, direction, row, col);
    let length = if session.panel.match_length {
        current
            .as_ref()
            .and_then(|entry| u8::try_from(entry.len).ok())
    } else {
        None
    };
    let pattern = if session.panel.match_pattern {
        current.as_ref().map(|entry| {
            let letters: Vec<Option<char>> = play::cells_of(entry, direction)
                .into_iter()
                .map(|(cell_row, cell_col)| {
                    play::letter_at(&session.puzzle, &session.state, cell_row, cell_col)
                })
                .collect();
            Pattern::from_cells(&letters)
        })
    } else {
        None
    };
    let mut exclude = HashSet::new();
    if session.panel.exclude_filled {
        for dir in [Dir::Across, Dir::Down] {
            for entry in play::entries_in(&session.puzzle, dir) {
                if let Some(active) = &current {
                    if dir == direction && active.row == entry.row && active.col == entry.col {
                        continue;
                    }
                }
                if let Some(word) = filled_word(session, &entry, dir) {
                    exclude.insert(word);
                }
            }
        }
    }
    CandidateFilter {
        length,
        pattern,
        exclude,
        include_gloss_matches: session.panel.include_gloss,
    }
}

fn filled_word(session: &Session, entry: &crate::grid::NumberedEntry, dir: Dir) -> Option<String> {
    let mut word = String::new();
    for (row, col) in play::cells_of(entry, dir) {
        let ch = play::letter_at(&session.puzzle, &session.state, row, col)?;
        word.push(ch.to_ascii_lowercase());
    }
    if word.is_empty() {
        None
    } else {
        Some(word)
    }
}

fn apply_progress(session: &mut Session, file: &ProgressFile) {
    session.state.puzzle_id = file.puzzle_id.clone();
    session.state.seed = file.seed;
    session.state.letters = file.letters.iter().map(stored_letter).collect();
    session.state.marks = file.marks.iter().copied().map(stored_mark).collect();
    session.state.cursor = (file.cursor.row, file.cursor.col);
    session.state.direction = match file.direction {
        DirectionName::Across => Dir::Across,
        DirectionName::Down => Dir::Down,
    };
    session.state.helped = file.helped;
    session.state.elapsed_ms = file.elapsed_ms;
    session.state.phase =
        if file.completed_at.is_some() || play::is_complete(&session.puzzle, &session.state) {
            Phase::Solved
        } else {
            Phase::Playing
        };
}

fn stored_letter(letter: &Option<String>) -> Option<char> {
    let text = letter.as_ref()?;
    let mut chars = text.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(if ch.is_ascii_alphabetic() {
        ch.to_ascii_uppercase()
    } else {
        ch
    })
}

fn stored_mark(mark: MarkName) -> Mark {
    match mark {
        MarkName::None => Mark::None,
        MarkName::Wrong => Mark::Wrong,
        MarkName::Correct => Mark::Correct,
        MarkName::Revealed => Mark::Revealed,
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}
