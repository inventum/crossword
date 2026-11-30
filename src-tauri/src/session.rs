//! Desktop session. The only game session type is `xword_core::app::Session`.

use std::path::PathBuf;
use std::sync::Mutex;

use xword_core::app::{self, PuzzleSource};
use xword_core::lexicon::{self, Lexicon, Pinned};
use xword_core::thesaurus::ThesaurusIndex;

use crate::dto::{self, ActionDto, PhaseDto, UiState};
use crate::install::{self, InstallError, Prepared};

pub struct AppState {
    pub session: Mutex<app::Session>,
    pub lexicon: Mutex<Lexicon>,
    pub thesaurus: Mutex<ThesaurusIndex>,
    pub ready: Mutex<bool>,
    pub status: Mutex<String>,
    pub fixture_source: Option<Box<dyn PuzzleSource + Send + Sync>>,
    pub lexicon_dir: PathBuf,
    pub pins: Option<Pinned>,
    pub started_ms: Option<u64>,
    pub now_ms: Box<dyn Fn() -> u64 + Send + Sync>,
}

/// Stores the installing session. Does not dispatch.
///
/// `app_data_dir` is Tauri's save folder. Lexicon files live in `lexicon/` under it.
pub fn production(app_data_dir: PathBuf) -> AppState {
    AppState {
        session: Mutex::new(app::Session::installing()),
        lexicon: Mutex::new(Lexicon::empty()),
        thesaurus: Mutex::new(ThesaurusIndex::empty()),
        ready: Mutex::new(false),
        status: Mutex::new("Downloading word list…".to_string()),
        fixture_source: None,
        lexicon_dir: app_data_dir.join("lexicon"),
        pins: Some(lexicon::production_pins()),
        started_ms: None,
        now_ms: Box::new(|| 0),
    }
}

pub fn startup(state: &AppState, prepared: Result<Prepared, InstallError>) {
    match prepared {
        Ok(prepared) => {
            if let Ok(mut lexicon) = state.lexicon.lock() {
                *lexicon = prepared.lexicon;
            }
            if let Ok(mut thesaurus) = state.thesaurus.lock() {
                *thesaurus = prepared.thesaurus;
            }
            if let Ok(mut status) = state.status.lock() {
                *status = "Building the puzzle…".to_string();
            }
        }
        Err(err) => {
            if let Ok(mut status) = state.status.lock() {
                *status = err.to_string();
            }
        }
    }
}

pub fn reduce_dto(
    session: &mut app::Session,
    action: ActionDto,
    ctx: &app::Ctx<'_>,
) -> Result<UiState, String> {
    let action = action.into_actions().map_err(|err| err.to_string())?;
    app::reduce(session, action, ctx).map_err(|err| err.to_string())?;
    Ok(dto::ui_state(session))
}

pub fn get_state(state: &AppState) -> Result<UiState, String> {
    if !ready(state)? {
        return Ok(installing_view(status_text(state)?));
    }
    ready_view(state)
}

pub fn dispatch(state: &AppState, action: ActionDto) -> Result<UiState, String> {
    let _ = action;
    get_state(state)
}

fn ready(state: &AppState) -> Result<bool, String> {
    let ready = state.ready.lock().map_err(|_| "internal error".to_string())?;
    Ok(*ready)
}

fn status_text(state: &AppState) -> Result<String, String> {
    let status = state.status.lock().map_err(|_| "internal error".to_string())?;
    Ok(status.clone())
}

fn installing_view(text: String) -> UiState {
    UiState {
        phase: PhaseDto::Installing,
        seed: 0,
        puzzle_id: String::new(),
        rows: 0,
        cols: 0,
        cursor: dto::CursorDto { row: 0, col: 0 },
        direction: dto::DirectionDto::Across,
        helped: false,
        auto_advance: true,
        elapsed_ms: 0,
        cells: Vec::new(),
        clues: Vec::new(),
        thesaurus: dto::blank_thesaurus(),
        notices: vec![dto::Notice {
            name: "install".to_string(),
            text,
        }],
    }
}

fn ready_view(state: &AppState) -> Result<UiState, String> {
    let session = state
        .session
        .lock()
        .map_err(|_| "internal error".to_string())?;
    let mut view = dto::ui_state(&session);
    if view.phase == PhaseDto::Playing {
        if let Some(started) = state.started_ms {
            let now = (state.now_ms)();
            view.elapsed_ms = view.elapsed_ms.saturating_add(now.saturating_sub(started));
        }
    }
    drop(session);
    view.notices = install::notices(&state.lexicon_dir);
    Ok(view)
}
