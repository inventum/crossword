//! Desktop wire types. Core `Puzzle` and `PlayState` are not serialized.

use serde::{Deserialize, Serialize};
use xword_core::app::{self, Action};
use xword_core::play::{self, Mark, Nav};
use xword_core::puzzle::Clue;
use xword_core::template::Dir;
use xword_core::thesaurus::CandidateSource;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DtoError {
    InvalidLetter,
    InvalidFilter,
}

impl std::fmt::Display for DtoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            DtoError::InvalidLetter => "invalid letter",
            DtoError::InvalidFilter => "invalid filter",
        })
    }
}

impl std::error::Error for DtoError {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ActionDto {
    NewPuzzle {
        #[serde(default)]
        seed: Option<u64>,
    },
    Navigate {
        dir: NavDto,
    },
    NextEntry,
    PrevEntry,
    ToggleDirection,
    SetCursor {
        row: usize,
        col: usize,
    },
    TypeLetter {
        letter: String,
    },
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
    ThesaurusQuery {
        query: String,
    },
    ThesaurusPick {
        word: String,
    },
    ThesaurusSetFilter {
        name: String,
        value: bool,
    },
}

impl ActionDto {
    pub fn into_actions(self) -> Result<Action, DtoError> {
        Ok(match self {
            ActionDto::NewPuzzle { seed } => Action::NewPuzzle { seed },
            ActionDto::Navigate { dir } => Action::Navigate(dir.into()),
            ActionDto::NextEntry => Action::NextEntry,
            ActionDto::PrevEntry => Action::PrevEntry,
            ActionDto::ToggleDirection => Action::ToggleDirection,
            ActionDto::SetCursor { row, col } => Action::SetCursor { row, col },
            ActionDto::TypeLetter { letter } => Action::TypeLetter(parse_letter(&letter)?),
            ActionDto::Backspace => Action::Backspace,
            ActionDto::Delete => Action::Delete,
            ActionDto::CheckLetter => Action::CheckLetter,
            ActionDto::CheckWord => Action::CheckWord,
            ActionDto::CheckPuzzle => Action::CheckPuzzle,
            ActionDto::RevealLetter => Action::RevealLetter,
            ActionDto::RevealWord => Action::RevealWord,
            ActionDto::RevealPuzzle => Action::RevealPuzzle,
            ActionDto::ThesaurusOpen => Action::ThesaurusOpen,
            ActionDto::ThesaurusClose => Action::ThesaurusClose,
            ActionDto::ThesaurusQuery { query } => Action::ThesaurusQuery(query),
            ActionDto::ThesaurusPick { word } => Action::ThesaurusPick(word),
            ActionDto::ThesaurusSetFilter { name, value } => {
                if !matches!(
                    name.as_str(),
                    "length" | "pattern" | "excludeFilled" | "gloss"
                ) {
                    return Err(DtoError::InvalidFilter);
                }
                Action::ThesaurusSetFilter { name, value }
            }
        })
    }
}

fn parse_letter(letter: &str) -> Result<char, DtoError> {
    let mut chars = letter.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) if ch.is_ascii_alphabetic() => Ok(ch.to_ascii_uppercase()),
        _ => Err(DtoError::InvalidLetter),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NavDto {
    Left,
    Right,
    Up,
    Down,
}

impl From<NavDto> for Nav {
    fn from(dir: NavDto) -> Self {
        match dir {
            NavDto::Left => Nav::Left,
            NavDto::Right => Nav::Right,
            NavDto::Up => Nav::Up,
            NavDto::Down => Nav::Down,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiState {
    pub phase: PhaseDto,
    pub seed: u64,
    pub puzzle_id: String,
    pub rows: usize,
    pub cols: usize,
    pub cursor: CursorDto,
    pub direction: DirectionDto,
    pub helped: bool,
    pub auto_advance: bool,
    pub elapsed_ms: u64,
    pub cells: Vec<CellDto>,
    pub clues: Vec<ClueDto>,
    pub thesaurus: ThesaurusDto,
    pub notices: Vec<Notice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PhaseDto {
    Installing,
    Playing,
    Solved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorDto {
    pub row: usize,
    pub col: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DirectionDto {
    Across,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellDto {
    pub letter: Option<String>,
    pub mark: MarkDto,
    pub number: Option<u16>,
    pub block: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkDto {
    None,
    Wrong,
    Correct,
    Revealed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClueDto {
    pub direction: DirectionDto,
    pub number: u16,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThesaurusDto {
    pub open: bool,
    pub query: String,
    pub status: Option<String>,
    pub entry_label: String,
    pub length: Option<u32>,
    pub pattern: String,
    pub results: Option<ResultsDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultsDto {
    pub candidates: Vec<CandidateDto>,
    pub truncated: bool,
    pub total_before_limit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateDto {
    pub word: String,
    pub sense_label: Option<String>,
    pub source: SourceDto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceDto {
    Synonym,
    Gloss,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub name: String,
    pub text: String,
}

/// Copies play state into the wire allow-list. Does not set phase `installing`.
/// Notices stay empty; the session layer fills them.
pub fn ui_state(session: &app::Session) -> UiState {
    let state = &session.state;
    let puzzle = &session.puzzle;
    let phase = match state.phase {
        play::Phase::Playing => PhaseDto::Playing,
        play::Phase::Solved => PhaseDto::Solved,
    };
    let cells = puzzle
        .solution
        .iter()
        .enumerate()
        .map(|(index, cell)| {
            let block = cell.is_none();
            let letter = if block {
                None
            } else {
                state
                    .letters
                    .get(index)
                    .copied()
                    .flatten()
                    .map(|ch| ch.to_string())
            };
            let mark = state.marks.get(index).copied().unwrap_or(Mark::None);
            CellDto {
                letter,
                mark: mark_dto(mark),
                number: None,
                block,
            }
        })
        .collect();
    let mut clues = clue_dtos(DirectionDto::Across, &puzzle.clues_across);
    clues.extend(clue_dtos(DirectionDto::Down, &puzzle.clues_down));
    let results = if session.panel.open {
        session.panel.results.as_ref().map(|results| ResultsDto {
            truncated: results.candidates.len() < results.total_before_limit,
            total_before_limit: results.total_before_limit,
            candidates: results
                .candidates
                .iter()
                .map(|candidate| CandidateDto {
                    word: candidate.word.clone(),
                    sense_label: candidate.sense_label.clone(),
                    source: match candidate.source {
                        CandidateSource::Synonym => SourceDto::Synonym,
                        CandidateSource::GlossMatch => SourceDto::Gloss,
                    },
                })
                .collect(),
        })
    } else {
        None
    };
    UiState {
        phase,
        seed: state.seed,
        puzzle_id: state.puzzle_id.clone(),
        rows: puzzle.rows,
        cols: puzzle.cols,
        cursor: CursorDto {
            row: state.cursor.0,
            col: state.cursor.1,
        },
        direction: match state.direction {
            Dir::Across => DirectionDto::Across,
            Dir::Down => DirectionDto::Down,
        },
        helped: state.helped,
        auto_advance: true,
        elapsed_ms: state.elapsed_ms,
        cells,
        clues,
        thesaurus: ThesaurusDto {
            open: session.panel.open,
            query: session.panel.query.clone(),
            status: session.panel.status.clone(),
            entry_label: String::new(),
            length: None,
            pattern: String::new(),
            results,
        },
        notices: Vec::new(),
    }
}

pub(crate) fn blank_thesaurus() -> ThesaurusDto {
    ThesaurusDto {
        open: false,
        query: String::new(),
        status: None,
        entry_label: String::new(),
        length: None,
        pattern: String::new(),
        results: None,
    }
}

fn mark_dto(mark: Mark) -> MarkDto {
    match mark {
        Mark::None => MarkDto::None,
        Mark::Wrong => MarkDto::Wrong,
        Mark::Correct => MarkDto::Correct,
        Mark::Revealed => MarkDto::Revealed,
    }
}

fn clue_dtos(direction: DirectionDto, clues: &[Clue]) -> Vec<ClueDto> {
    clues
        .iter()
        .map(|clue| ClueDto {
            direction,
            number: clue.number,
            text: clue.text.clone(),
        })
        .collect()
}
