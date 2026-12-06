//! Wire types for the desktop shell and the browser host.
//! `Puzzle` and `PlayState` are not serialized.

use serde::{Deserialize, Serialize};

use crate::app::{self, Action};
use crate::grid::{self, NumberedEntry};
use crate::play::{self, Mark, Nav};
use crate::puzzle::{Clue, Puzzle};
use crate::template::Dir;
use crate::thesaurus::{CandidateSource, SearchResult};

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
/// Notices stay empty; the session layer fills them. Cell letters come from
/// `PlayState.letters`, never from the solution.
pub fn ui_state(session: &app::Session) -> UiState {
    let state = &session.state;
    let puzzle = &session.puzzle;
    let phase = match state.phase {
        play::Phase::Playing => PhaseDto::Playing,
        play::Phase::Solved => PhaseDto::Solved,
    };
    let numbers = grid::numbers(puzzle);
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
                    .map(display_letter)
            };
            let mark = state.marks.get(index).copied().unwrap_or(Mark::None);
            CellDto {
                letter,
                mark: mark_dto(mark),
                number: numbers.get(index).copied().flatten(),
                block,
            }
        })
        .collect();
    let mut clues = clue_dtos(DirectionDto::Across, &puzzle.clues_across);
    clues.extend(clue_dtos(DirectionDto::Down, &puzzle.clues_down));
    let results = if session.panel.open {
        session.panel.results.as_ref().map(results_dto)
    } else {
        None
    };
    let (entry_label, length, pattern) = active_entry(puzzle, state);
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
            entry_label,
            length,
            pattern,
            results,
        },
        notices: Vec::new(),
    }
}

/// Calls `reduce` and returns the wire view. Does not apply the clock.
pub fn reduce_dto(
    session: &mut app::Session,
    action: ActionDto,
    ctx: &app::Ctx<'_>,
) -> Result<UiState, String> {
    let action = action.into_actions().map_err(|err| err.to_string())?;
    app::reduce(session, action, ctx).map_err(|err| err.to_string())?;
    Ok(ui_state(session))
}

fn display_letter(ch: char) -> String {
    let shown = if ch.is_ascii_alphabetic() {
        ch.to_ascii_uppercase()
    } else {
        ch
    };
    shown.to_string()
}

fn results_dto(results: &SearchResult) -> ResultsDto {
    ResultsDto {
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
    }
}

/// Active entry label, length, and pattern. The pattern is play letters, with
/// `_` for a blank. The entry answer is not copied onto the wire.
fn active_entry(puzzle: &Puzzle, state: &play::PlayState) -> (String, Option<u32>, String) {
    let (row, col) = state.cursor;
    let entries = match state.direction {
        Dir::Across => grid::across_entries(puzzle),
        Dir::Down => grid::down_entries(puzzle),
    };
    let Some(entry) = entries
        .into_iter()
        .find(|entry| contains(entry, state.direction, row, col))
    else {
        return (String::new(), None, String::new());
    };
    let label = match state.direction {
        Dir::Across => format!("{} Across", entry.number),
        Dir::Down => format!("{} Down", entry.number),
    };
    let pattern = entry_pattern(puzzle, state, &entry);
    let length = u32::try_from(entry.len).ok();
    (label, length, pattern)
}

fn contains(entry: &NumberedEntry, direction: Dir, row: usize, col: usize) -> bool {
    match direction {
        Dir::Across => {
            entry.row == row && col >= entry.col && col < entry.col.saturating_add(entry.len)
        }
        Dir::Down => {
            entry.col == col && row >= entry.row && row < entry.row.saturating_add(entry.len)
        }
    }
}

fn entry_pattern(puzzle: &Puzzle, state: &play::PlayState, entry: &NumberedEntry) -> String {
    let mut pattern = String::with_capacity(entry.len);
    for offset in 0..entry.len {
        let (row, col) = match state.direction {
            Dir::Across => (entry.row, entry.col.saturating_add(offset)),
            Dir::Down => (entry.row.saturating_add(offset), entry.col),
        };
        let letter = row
            .checked_mul(puzzle.cols)
            .and_then(|start| start.checked_add(col))
            .and_then(|index| state.letters.get(index).copied().flatten());
        match letter {
            Some(ch) => pattern.push_str(&display_letter(ch)),
            None => pattern.push('_'),
        }
    }
    pattern
}

pub fn blank_thesaurus() -> ThesaurusDto {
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::app::{self, Action};
    use crate::lexicon::Lexicon;
    use crate::play::{Mark, Phase};
    use crate::puzzle::{Clue, Puzzle};
    use crate::template::Dir;
    use crate::thesaurus::{Candidate, CandidateSource, SearchResult, ThesaurusIndex};

    use super::*;

    const SOLUTION_WORDS: [&str; 6] = ["QZJ", "XVK", "WPM", "QXW", "ZVP", "JKM"];

    fn hidden_session() -> app::Session {
        let solution = ["QZJ", "XVK", "WPM"]
            .into_iter()
            .flat_map(|row| row.chars().map(Some))
            .collect();
        let puzzle = Puzzle {
            id: "QZJ".to_string(),
            title: "XVK".to_string(),
            author: "WPM".to_string(),
            rows: 3,
            cols: 3,
            solution,
            clues_across: vec![
                Clue {
                    number: 1,
                    text: "top row".into(),
                },
                Clue {
                    number: 4,
                    text: "middle row".into(),
                },
                Clue {
                    number: 5,
                    text: "bottom row".into(),
                },
            ],
            clues_down: vec![
                Clue {
                    number: 1,
                    text: "left column".into(),
                },
                Clue {
                    number: 2,
                    text: "center column".into(),
                },
                Clue {
                    number: 3,
                    text: "right column".into(),
                },
            ],
        };
        let mut session = app::Session::from_puzzle(puzzle, 41);
        session.state.elapsed_ms = 724_000;
        session
    }

    fn ctx<'a>(
        lexicon: &'a Lexicon,
        thesaurus: &'a ThesaurusIndex,
        source: &'a app::RejectingSource,
    ) -> app::Ctx<'a> {
        app::Ctx {
            lexicon,
            thesaurus,
            source,
            auto_advance: true,
            scan_attempts: 1,
        }
    }

    fn assert_no_solution(ui: &UiState) {
        let json = serde_json::to_string(ui).unwrap();
        let folded = json.to_ascii_lowercase();
        for word in SOLUTION_WORDS {
            assert!(
                !folded.contains(&word.to_ascii_lowercase()),
                "{word} leaked into {json}"
            );
        }
        assert!(!json.contains("\"solution\""));
        assert!(!json.contains("\"answer\""));
    }

    fn mapped(action: ActionDto) -> Action {
        action.into_actions().expect("valid action")
    }

    #[test]
    fn action_tags_round_trip() {
        let samples = [
            (
                r#"{"type":"newPuzzle"}"#,
                ActionDto::NewPuzzle { seed: None },
                "newPuzzle",
            ),
            (
                r#"{"type":"newPuzzle","seed":null}"#,
                ActionDto::NewPuzzle { seed: None },
                "newPuzzle",
            ),
            (
                r#"{"type":"newPuzzle","seed":41}"#,
                ActionDto::NewPuzzle { seed: Some(41) },
                "newPuzzle",
            ),
            (
                r#"{"type":"navigate","dir":"left"}"#,
                ActionDto::Navigate { dir: NavDto::Left },
                "navigate",
            ),
            (
                r#"{"type":"navigate","dir":"right"}"#,
                ActionDto::Navigate { dir: NavDto::Right },
                "navigate",
            ),
            (
                r#"{"type":"navigate","dir":"up"}"#,
                ActionDto::Navigate { dir: NavDto::Up },
                "navigate",
            ),
            (
                r#"{"type":"navigate","dir":"down"}"#,
                ActionDto::Navigate { dir: NavDto::Down },
                "navigate",
            ),
            (r#"{"type":"nextEntry"}"#, ActionDto::NextEntry, "nextEntry"),
            (r#"{"type":"prevEntry"}"#, ActionDto::PrevEntry, "prevEntry"),
            (
                r#"{"type":"toggleDirection"}"#,
                ActionDto::ToggleDirection,
                "toggleDirection",
            ),
            (
                r#"{"type":"setCursor","row":1,"col":2}"#,
                ActionDto::SetCursor { row: 1, col: 2 },
                "setCursor",
            ),
            (
                r#"{"type":"typeLetter","letter":"a"}"#,
                ActionDto::TypeLetter { letter: "a".into() },
                "typeLetter",
            ),
            (r#"{"type":"backspace"}"#, ActionDto::Backspace, "backspace"),
            (r#"{"type":"delete"}"#, ActionDto::Delete, "delete"),
            (
                r#"{"type":"checkLetter"}"#,
                ActionDto::CheckLetter,
                "checkLetter",
            ),
            (r#"{"type":"checkWord"}"#, ActionDto::CheckWord, "checkWord"),
            (
                r#"{"type":"checkPuzzle"}"#,
                ActionDto::CheckPuzzle,
                "checkPuzzle",
            ),
            (
                r#"{"type":"revealLetter"}"#,
                ActionDto::RevealLetter,
                "revealLetter",
            ),
            (
                r#"{"type":"revealWord"}"#,
                ActionDto::RevealWord,
                "revealWord",
            ),
            (
                r#"{"type":"revealPuzzle"}"#,
                ActionDto::RevealPuzzle,
                "revealPuzzle",
            ),
            (
                r#"{"type":"thesaurusOpen"}"#,
                ActionDto::ThesaurusOpen,
                "thesaurusOpen",
            ),
            (
                r#"{"type":"thesaurusClose"}"#,
                ActionDto::ThesaurusClose,
                "thesaurusClose",
            ),
            (
                r#"{"type":"thesaurusQuery","query":"happy"}"#,
                ActionDto::ThesaurusQuery {
                    query: "happy".into(),
                },
                "thesaurusQuery",
            ),
            (
                r#"{"type":"thesaurusPick","word":"glad"}"#,
                ActionDto::ThesaurusPick {
                    word: "glad".into(),
                },
                "thesaurusPick",
            ),
            (
                r#"{"type":"thesaurusSetFilter","name":"excludeFilled","value":false}"#,
                ActionDto::ThesaurusSetFilter {
                    name: "excludeFilled".into(),
                    value: false,
                },
                "thesaurusSetFilter",
            ),
        ];
        let mut seen = BTreeSet::new();
        for (json, expected, tag) in samples {
            let parsed: ActionDto = serde_json::from_str(json).unwrap();
            assert_eq!(parsed, expected, "{tag}");
            let encoded = serde_json::to_string(&parsed).unwrap();
            let again: ActionDto = serde_json::from_str(&encoded).unwrap();
            assert_eq!(again, expected, "{tag}");
            let value: serde_json::Value = serde_json::from_str(&encoded).unwrap();
            assert_eq!(value["type"], tag);
            seen.insert(tag);
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            [
                "backspace",
                "checkLetter",
                "checkPuzzle",
                "checkWord",
                "delete",
                "navigate",
                "newPuzzle",
                "nextEntry",
                "prevEntry",
                "revealLetter",
                "revealPuzzle",
                "revealWord",
                "setCursor",
                "thesaurusClose",
                "thesaurusOpen",
                "thesaurusPick",
                "thesaurusQuery",
                "thesaurusSetFilter",
                "toggleDirection",
                "typeLetter",
            ]
        );
    }

    #[test]
    fn actions_map_one_to_one() {
        assert_eq!(
            mapped(ActionDto::NewPuzzle { seed: None }),
            Action::NewPuzzle { seed: None }
        );
        assert_eq!(
            mapped(ActionDto::NewPuzzle { seed: Some(41) }),
            Action::NewPuzzle { seed: Some(41) }
        );
        assert_eq!(
            mapped(ActionDto::Navigate { dir: NavDto::Left }),
            Action::Navigate(Nav::Left)
        );
        assert_eq!(
            mapped(ActionDto::Navigate { dir: NavDto::Right }),
            Action::Navigate(Nav::Right)
        );
        assert_eq!(
            mapped(ActionDto::Navigate { dir: NavDto::Up }),
            Action::Navigate(Nav::Up)
        );
        assert_eq!(
            mapped(ActionDto::Navigate { dir: NavDto::Down }),
            Action::Navigate(Nav::Down)
        );
        assert_eq!(mapped(ActionDto::NextEntry), Action::NextEntry);
        assert_eq!(mapped(ActionDto::PrevEntry), Action::PrevEntry);
        assert_eq!(mapped(ActionDto::ToggleDirection), Action::ToggleDirection);
        assert_eq!(
            mapped(ActionDto::SetCursor { row: 1, col: 2 }),
            Action::SetCursor { row: 1, col: 2 }
        );
        assert_eq!(
            mapped(ActionDto::TypeLetter { letter: "q".into() }),
            Action::TypeLetter('Q')
        );
        assert_eq!(
            mapped(ActionDto::TypeLetter { letter: "Z".into() }),
            Action::TypeLetter('Z')
        );
        assert_eq!(mapped(ActionDto::Backspace), Action::Backspace);
        assert_eq!(mapped(ActionDto::Delete), Action::Delete);
        assert_eq!(mapped(ActionDto::CheckLetter), Action::CheckLetter);
        assert_eq!(mapped(ActionDto::CheckWord), Action::CheckWord);
        assert_eq!(mapped(ActionDto::CheckPuzzle), Action::CheckPuzzle);
        assert_eq!(mapped(ActionDto::RevealLetter), Action::RevealLetter);
        assert_eq!(mapped(ActionDto::RevealWord), Action::RevealWord);
        assert_eq!(mapped(ActionDto::RevealPuzzle), Action::RevealPuzzle);
        assert_eq!(mapped(ActionDto::ThesaurusOpen), Action::ThesaurusOpen);
        assert_eq!(mapped(ActionDto::ThesaurusClose), Action::ThesaurusClose);
        assert_eq!(
            mapped(ActionDto::ThesaurusQuery {
                query: "Happy".into()
            }),
            Action::ThesaurusQuery("Happy".into())
        );
        assert_eq!(
            mapped(ActionDto::ThesaurusPick {
                word: "glad".into()
            }),
            Action::ThesaurusPick("glad".into())
        );
        for name in ["length", "pattern", "excludeFilled", "gloss"] {
            assert_eq!(
                mapped(ActionDto::ThesaurusSetFilter {
                    name: name.into(),
                    value: true
                }),
                Action::ThesaurusSetFilter {
                    name: name.into(),
                    value: true
                }
            );
        }
    }

    #[test]
    fn rejects_non_letter_and_unknown_filter() {
        let mut session = hidden_session();
        let lexicon = Lexicon::empty();
        let thesaurus = ThesaurusIndex::empty();
        let source = app::RejectingSource;
        let ctx = ctx(&lexicon, &thesaurus, &source);
        let state = session.state.clone();
        let panel = session.panel.clone();
        for letter in ["", " ", "AB", "1", "é", "_", "a ", "\t"] {
            let err = super::reduce_dto(
                &mut session,
                ActionDto::TypeLetter {
                    letter: letter.into(),
                },
                &ctx,
            )
            .unwrap_err();
            assert_eq!(err, "invalid letter");
        }
        for name in ["", "Length", "exclude", "glosses", "pattern "] {
            let err = super::reduce_dto(
                &mut session,
                ActionDto::ThesaurusSetFilter {
                    name: name.into(),
                    value: true,
                },
                &ctx,
            )
            .unwrap_err();
            assert_eq!(err, "invalid filter");
        }
        assert_eq!(session.state, state);
        assert_eq!(session.panel, panel);
        assert!(serde_json::from_str::<ActionDto>(r#"{"type":"navigate","dir":"Left"}"#).is_err());
    }

    #[test]
    fn playing_json_omits_solution() {
        let mut session = hidden_session();
        let ui = ui_state(&session);
        assert_eq!(ui.phase, PhaseDto::Playing);
        assert_eq!(ui.seed, 41);
        assert_eq!(ui.puzzle_id, "seed-41");
        assert_eq!(ui.rows, 3);
        assert_eq!(ui.cols, 3);
        assert_eq!(ui.cursor, CursorDto { row: 0, col: 0 });
        assert_eq!(ui.direction, DirectionDto::Across);
        assert!(!ui.helped);
        assert!(ui.auto_advance);
        assert_eq!(ui.elapsed_ms, 724_000);
        assert!(ui.notices.is_empty());
        assert_eq!(
            ui.cells.iter().map(|cell| cell.number).collect::<Vec<_>>(),
            vec![
                Some(1),
                Some(2),
                Some(3),
                Some(4),
                None,
                None,
                Some(5),
                None,
                None,
            ]
        );
        assert!(ui.cells.iter().all(|cell| cell.letter.is_none()));
        assert!(ui.cells.iter().all(|cell| !cell.block));
        assert!(ui.cells.iter().all(|cell| cell.mark == MarkDto::None));
        assert_eq!(ui.clues.len(), 6);
        assert_eq!(ui.clues[0].direction, DirectionDto::Across);
        assert_eq!(ui.clues[0].number, 1);
        assert_eq!(ui.clues[0].text, "top row");
        assert_eq!(ui.clues[3].direction, DirectionDto::Down);
        assert_eq!(ui.clues[3].text, "left column");
        assert!(!ui.thesaurus.open);
        assert_eq!(ui.thesaurus.entry_label, "1 Across");
        assert_eq!(ui.thesaurus.length, Some(3));
        assert_eq!(ui.thesaurus.pattern, "___");
        assert!(ui.thesaurus.results.is_none());
        let value = serde_json::to_value(&ui).unwrap();
        assert_eq!(value["phase"], "playing");
        assert_eq!(value["elapsedMs"], 724_000);
        assert_eq!(value["autoAdvance"], true);
        assert_eq!(value["notices"], serde_json::json!([]));
        assert_eq!(value["thesaurus"]["pattern"], "___");
        let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "autoAdvance",
                "cells",
                "clues",
                "cols",
                "cursor",
                "direction",
                "elapsedMs",
                "helped",
                "notices",
                "phase",
                "puzzleId",
                "rows",
                "seed",
                "thesaurus",
            ]
        );
        assert_no_solution(&ui);

        session.state.phase = Phase::Solved;
        session.state.helped = true;
        let solved = ui_state(&session);
        assert_eq!(solved.phase, PhaseDto::Solved);
        assert!(solved.helped);
        assert_eq!(solved.elapsed_ms, 724_000);
        assert!(solved.notices.is_empty());
        assert_no_solution(&solved);
        assert_eq!(serde_json::to_value(&solved).unwrap()["phase"], "solved");

        session.state.phase = Phase::Playing;
        session.state.direction = Dir::Down;
        session.state.cursor = (0, 1);
        let down = ui_state(&session);
        assert_eq!(down.thesaurus.entry_label, "2 Down");
        assert_eq!(down.thesaurus.length, Some(3));
        assert_eq!(down.thesaurus.pattern, "___");
        assert_no_solution(&down);

        session.state.cursor = (9, 9);
        let outside = ui_state(&session);
        assert_eq!(outside.thesaurus.entry_label, "");
        assert_eq!(outside.thesaurus.length, None);
        assert_eq!(outside.thesaurus.pattern, "");
        assert_no_solution(&outside);
    }

    #[test]
    fn check_does_not_add_expected_letter() {
        let mut session = hidden_session();
        let lexicon = Lexicon::empty();
        let thesaurus = ThesaurusIndex::empty();
        let source = app::RejectingSource;
        let ctx = ctx(&lexicon, &thesaurus, &source);
        for action in [
            ActionDto::CheckLetter,
            ActionDto::CheckWord,
            ActionDto::CheckPuzzle,
        ] {
            let ui = super::reduce_dto(&mut session, action, &ctx).unwrap();
            assert!(ui.cells.iter().all(|cell| cell.letter.is_none()));
            assert_eq!(ui.elapsed_ms, 724_000);
            assert!(ui.notices.is_empty());
            assert_no_solution(&ui);
        }
        assert!(session.state.letters.iter().all(|letter| letter.is_none()));

        session.state.letters[0] = Some('a');
        session.state.marks[0] = Mark::Wrong;
        session.state.marks[1] = Mark::Correct;
        session.state.marks[2] = Mark::Revealed;
        session.state.cursor = (0, 1);
        let ui = ui_state(&session);
        assert_eq!(ui.cells[0].letter.as_deref(), Some("A"));
        assert_eq!(ui.cells[0].mark, MarkDto::Wrong);
        assert!(ui.cells[1].letter.is_none());
        assert_eq!(ui.cells[1].mark, MarkDto::Correct);
        assert!(ui.cells[2].letter.is_none());
        assert_eq!(ui.cells[2].mark, MarkDto::Revealed);
        assert_eq!(ui.thesaurus.entry_label, "1 Across");
        assert_eq!(ui.thesaurus.pattern, "A__");
        let value = serde_json::to_value(&ui).unwrap();
        assert_eq!(value["cells"][0]["letter"], "A");
        assert_eq!(value["cells"][1]["letter"], serde_json::Value::Null);
        assert_eq!(value["cells"][2]["letter"], serde_json::Value::Null);
        assert_eq!(value["cells"][0]["mark"], "wrong");
        assert_eq!(value["cells"][1]["mark"], "correct");
        assert_eq!(value["cells"][2]["mark"], "revealed");
        assert_no_solution(&ui);
    }

    #[test]
    fn candidate_word_only_while_panel_is_open() {
        let mut session = hidden_session();
        session.panel.query = "happy".into();
        session.panel.status = Some("listed".into());
        session.panel.results = Some(SearchResult {
            candidates: vec![
                Candidate {
                    word: "QZJ".into(),
                    sense_label: Some("noun".into()),
                    source: CandidateSource::Synonym,
                },
                Candidate {
                    word: "GLAD".into(),
                    sense_label: None,
                    source: CandidateSource::GlossMatch,
                },
            ],
            total_before_limit: 3,
            query_normalized: "QUERYNORM".into(),
        });
        session.panel.open = false;
        let closed = ui_state(&session);
        assert!(closed.thesaurus.results.is_none());
        let closed_json = serde_json::to_string(&closed).unwrap();
        assert!(!closed_json.contains("\"word\""));
        assert!(!closed_json.contains("QUERYNORM"));
        assert!(!closed_json.contains("GLAD"));
        assert_no_solution(&closed);

        session.panel.open = true;
        let open = ui_state(&session);
        let results = open.thesaurus.results.as_ref().unwrap();
        assert!(results.truncated);
        assert_eq!(results.total_before_limit, 3);
        assert_eq!(results.candidates[0].word, "QZJ");
        assert_eq!(results.candidates[0].sense_label.as_deref(), Some("noun"));
        assert_eq!(results.candidates[0].source, SourceDto::Synonym);
        assert_eq!(results.candidates[1].word, "GLAD");
        assert_eq!(results.candidates[1].sense_label, None);
        assert_eq!(results.candidates[1].source, SourceDto::Gloss);
        assert_eq!(open.thesaurus.query, "happy");
        assert_eq!(open.thesaurus.status.as_deref(), Some("listed"));
        assert!(open.cells.iter().all(|cell| cell.letter.is_none()));
        assert_eq!(open.thesaurus.pattern, "___");
        let json = serde_json::to_string(&open).unwrap();
        assert!(json.contains("QZJ"));
        assert!(!json.contains("QUERYNORM"));
        for word in ["XVK", "WPM", "QXW", "ZVP", "JKM"] {
            assert!(!json.contains(word), "{word} in {json}");
        }
        let value = serde_json::to_value(&open).unwrap();
        assert_eq!(
            value["thesaurus"]["results"]["candidates"][0]["word"],
            "QZJ"
        );
        assert_eq!(
            value["thesaurus"]["results"]["candidates"][1]["source"],
            "gloss"
        );
        assert!(value["thesaurus"]["results"]["truncated"]
            .as_bool()
            .unwrap());
    }

    #[test]
    fn ui_state_does_not_return_installing() {
        let session = app::Session::installing();
        let ui = ui_state(&session);
        assert_eq!(ui.phase, PhaseDto::Playing);
        assert_ne!(ui.phase, PhaseDto::Installing);
        assert_eq!(ui.elapsed_ms, 0);
        assert!(ui.notices.is_empty());
        assert_eq!(serde_json::to_value(&ui).unwrap()["phase"], "playing");
        assert_eq!(
            serde_json::to_value(PhaseDto::Installing).unwrap(),
            "installing"
        );
        assert_eq!(serde_json::to_value(PhaseDto::Playing).unwrap(), "playing");
        assert_eq!(serde_json::to_value(PhaseDto::Solved).unwrap(), "solved");
    }
}
