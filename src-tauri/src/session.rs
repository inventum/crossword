//! Desktop session. The only game session type is `xword_core::app::Session`.
//!
//! `started_ms` is guarded by the session mutex. It is not a second mutex.

use std::cell::UnsafeCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use xword_core::app::{self, Action, GenStop, PuzzleSource};
use xword_core::lexicon::{self, Lexicon, Pinned};
use xword_core::persist::{self, DirectionName, MarkName, ProgressCursor, ProgressFile};
use xword_core::play::{Mark, Phase};
use xword_core::puzzle::Puzzle;
use xword_core::template::Dir;
use xword_core::thesaurus::ThesaurusIndex;

use crate::dto::{self, ActionDto, PhaseDto, UiState};
use crate::install::{self, InstallError, Prepared};

const INTERNAL: &str = "internal error";
const DOWNLOAD_STATUS: &str = "Downloading word list…";
const BUILDING_STATUS: &str = "Building the puzzle…";
const NO_PUZZLE: &str = "No puzzle. Relaunch to try again.";
const NO_NEXT: &str = "No puzzle for the next seed.";
const PROGRESS_MISMATCH: &str = "saved progress did not match this puzzle";
const DEBOUNCE_MS: u64 = 500;
const PRODUCTION_SCAN: u32 = 50;
const TEST_SCAN: u32 = 1;

pub struct AppState {
    pub session: Mutex<app::Session>,
    pub lexicon: Mutex<Lexicon>,
    pub thesaurus: Mutex<ThesaurusIndex>,
    pub ready: Mutex<bool>,
    pub status: Mutex<String>,
    pub fixture_source: Option<Box<dyn PuzzleSource + Send + Sync>>,
    pub lexicon_dir: PathBuf,
    pub pins: Option<Pinned>,
    /// Read and written only while `session` is locked.
    pub started_ms: UnsafeCell<Option<u64>>,
    pub now_ms: Box<dyn Fn() -> u64 + Send + Sync>,
    save_due_ms: AtomicU64,
}

// SAFETY: every field other than `started_ms` is synchronized on its own, or
// immutable after the value is shared. `started_ms` is read and written only
// while `session` is locked, and that mutex is the happens-before edge.
unsafe impl Sync for AppState {}

/// Stores the installing session. Does not dispatch.
///
/// `app_data_dir` is Tauri's save folder. Lexicon files live in `lexicon/` under it.
pub fn production(app_data_dir: PathBuf) -> AppState {
    AppState {
        session: Mutex::new(app::Session::installing()),
        lexicon: Mutex::new(Lexicon::empty()),
        thesaurus: Mutex::new(ThesaurusIndex::empty()),
        ready: Mutex::new(false),
        status: Mutex::new(DOWNLOAD_STATUS.to_string()),
        fixture_source: None,
        lexicon_dir: app_data_dir.join("lexicon"),
        pins: Some(lexicon::production_pins()),
        started_ms: UnsafeCell::new(None),
        now_ms: Box::new(monotonic_ms),
        save_due_ms: AtomicU64::new(0),
    }
}

pub fn startup(state: &AppState, prepared: Result<Prepared, InstallError>) {
    let prepared = match prepared {
        Ok(prepared) => prepared,
        Err(err) => {
            set_status(state, &err.to_string());
            return;
        }
    };
    if state
        .lexicon
        .lock()
        .map(|mut lexicon| *lexicon = prepared.lexicon)
        .is_err()
    {
        set_status(state, INTERNAL);
        return;
    }
    if state
        .thesaurus
        .lock()
        .map(|mut thesaurus| *thesaurus = prepared.thesaurus)
        .is_err()
    {
        set_status(state, INTERNAL);
        return;
    }
    set_status(state, BUILDING_STATUS);
    let seed = persist::load_current(&progress_dir(state)).unwrap_or(1);
    let opened = match open_saved(state, seed) {
        Ok(opened) => opened,
        Err(()) => {
            set_status(state, INTERNAL);
            return;
        }
    };
    if opened {
        set_ready(state, true);
        schedule_save(state);
    } else {
        set_status(state, NO_PUZZLE);
    }
}

/// Calls `reduce` and copies the stored elapsed time. Does not apply the clock.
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
    if !ready_flag(state)? {
        return Ok(installing_view(status_text(state)?));
    }
    let _lexicon = lock_lexicon(state)?;
    let _thesaurus = lock_thesaurus(state)?;
    let session = lock_session(state)?;
    let now = (state.now_ms)();
    Ok(view_of(state, &session, now, None))
}

pub fn dispatch(state: &AppState, action: ActionDto) -> Result<UiState, String> {
    if !ready_flag(state)? {
        return Ok(installing_view(status_text(state)?));
    }
    let is_new = matches!(action, ActionDto::NewPuzzle { .. });
    let action = action.into_actions().map_err(|err| err.to_string())?;
    if is_new && !install::lexicon_ready(&state.lexicon_dir, state.pins.as_ref()) {
        return Err("word list is not ready".to_string());
    }
    let view = play(state, action, is_new)?;
    Ok(view)
}

/// Writes `persist::store` and `store_current` with the live elapsed value.
/// Does not change `elapsed_ms` or `started_ms`.
pub fn flush(state: &AppState) -> Result<(), String> {
    if !ready_flag(state)? {
        return Ok(());
    }
    let due = state.save_due_ms.load(Ordering::Acquire);
    let (file, dir) = {
        let _lexicon = lock_lexicon(state)?;
        let _thesaurus = lock_thesaurus(state)?;
        let session = lock_session(state)?;
        let now = (state.now_ms)();
        let elapsed = live_elapsed(
            session.state.elapsed_ms,
            session.state.phase,
            clock_get(state),
            now,
        );
        (progress_from(&session, elapsed), progress_dir(state))
    };
    std::fs::create_dir_all(&dir).map_err(|_| INTERNAL.to_string())?;
    let path = dir.join(format!("seed-{}.json", file.seed));
    persist::store(&path, &file).map_err(|err| err.to_string())?;
    persist::store_current(&dir, file.seed).map_err(|err| err.to_string())?;
    let _ = state
        .save_due_ms
        .compare_exchange(due, 0, Ordering::AcqRel, Ordering::Acquire);
    Ok(())
}

/// Flushes when the debounce instant has passed.
pub fn flush_if_due(state: &AppState) -> Result<(), String> {
    let due = state.save_due_ms.load(Ordering::Acquire);
    if due == 0 || (state.now_ms)() < due {
        return Ok(());
    }
    flush(state)
}

/// Flushes progress. Used on Quit and when the window closes.
pub fn shutdown(state: &AppState) {
    let _ = flush(state);
}

impl Drop for AppState {
    fn drop(&mut self) {
        let _ = flush(self);
    }
}

fn play(state: &AppState, action: Action, is_new: bool) -> Result<UiState, String> {
    let lexicon = lock_lexicon(state)?;
    let thesaurus = lock_thesaurus(state)?;
    let mut session = lock_session(state)?;
    let held = source_for(state, &lexicon);
    let ctx = make_ctx(state, &lexicon, &thesaurus, &held);
    let phase_before = session.state.phase;
    let started_before = clock_get(state);
    let reduced = app::reduce(&mut session, action, &ctx);
    let now = (state.now_ms)();
    let generate_failed = match reduced {
        Ok(()) => {
            if is_new {
                finish_new_puzzle(state, &mut session, now);
            } else {
                freeze_if_solved(state, &mut session, phase_before, started_before, now);
            }
            false
        }
        Err(_) if is_new => true,
        Err(err) => return Err(err.to_string()),
    };
    let extra = generate_failed.then(|| dto::Notice {
        name: "generate".to_string(),
        text: NO_NEXT.to_string(),
    });
    let view = view_of(state, &session, now, extra);
    drop(session);
    drop(thesaurus);
    drop(lexicon);
    if !generate_failed {
        schedule_save(state);
    }
    Ok(view)
}

fn open_saved(state: &AppState, seed: u64) -> Result<bool, ()> {
    let lexicon = lock_lexicon(state).map_err(|_| ())?;
    let thesaurus = lock_thesaurus(state).map_err(|_| ())?;
    let mut session = lock_session(state).map_err(|_| ())?;
    let held = source_for(state, &lexicon);
    let ctx = make_ctx(state, &lexicon, &thesaurus, &held);
    match app::reduce(&mut session, Action::NewPuzzle { seed: Some(seed) }, &ctx) {
        Ok(()) => {
            let now = (state.now_ms)();
            finish_new_puzzle(state, &mut session, now);
            Ok(true)
        }
        Err(_) => Ok(false),
    }
}

fn finish_new_puzzle(state: &AppState, session: &mut app::Session, now: u64) {
    resume_saved(state, session);
    if session.state.phase == Phase::Playing {
        clock_set(state, Some(now));
    } else {
        clock_set(state, None);
    }
}

fn freeze_if_solved(
    state: &AppState,
    session: &mut app::Session,
    phase_before: Phase,
    started_before: Option<u64>,
    now: u64,
) {
    if session.state.phase == Phase::Solved
        && phase_before == Phase::Playing
        && started_before.is_some()
    {
        session.state.elapsed_ms =
            live_elapsed(session.state.elapsed_ms, phase_before, started_before, now);
        clock_set(state, None);
    }
}

fn resume_saved(state: &AppState, session: &mut app::Session) {
    let path = progress_path(state, session.state.seed);
    let _ = app::resume(session, &path);
}

enum Held<'a> {
    Fixture(&'a dyn PuzzleSource),
    Seed(app::SeedSource<'a>),
    Reject(app::RejectingSource),
}

impl PuzzleSource for Held<'_> {
    fn puzzle_for_seed(&self, seed: u64) -> Result<Puzzle, GenStop> {
        match self {
            Held::Fixture(source) => source.puzzle_for_seed(seed),
            Held::Seed(source) => source.puzzle_for_seed(seed),
            Held::Reject(source) => source.puzzle_for_seed(seed),
        }
    }
}

fn source_for<'a>(state: &'a AppState, lexicon: &'a Lexicon) -> Held<'a> {
    if state.pins.is_some() {
        Held::Seed(app::SeedSource::new(lexicon))
    } else if let Some(source) = state.fixture_source.as_deref() {
        Held::Fixture(source)
    } else {
        Held::Reject(app::RejectingSource)
    }
}

fn make_ctx<'a>(
    state: &'a AppState,
    lexicon: &'a Lexicon,
    thesaurus: &'a ThesaurusIndex,
    source: &'a dyn PuzzleSource,
) -> app::Ctx<'a> {
    app::Ctx {
        lexicon,
        thesaurus,
        source,
        auto_advance: true,
        scan_attempts: if state.pins.is_none() {
            TEST_SCAN
        } else {
            PRODUCTION_SCAN
        },
    }
}

fn view_of(
    state: &AppState,
    session: &app::Session,
    now: u64,
    extra: Option<dto::Notice>,
) -> UiState {
    let mut view = dto::ui_state(session);
    view.elapsed_ms = live_elapsed(
        session.state.elapsed_ms,
        session.state.phase,
        clock_get(state),
        now,
    );
    let mut notices = install::notices(&state.lexicon_dir);
    if let Some(notice) = mismatch_notice(state, session) {
        notices.push(notice);
    }
    if let Some(notice) = extra {
        notices.push(notice);
    }
    view.notices = notices;
    view
}

fn mismatch_notice(state: &AppState, session: &app::Session) -> Option<dto::Notice> {
    let path = progress_path(state, session.state.seed);
    match persist::load(&path, &app::puzzle_sha256(&session.puzzle)) {
        Err(persist::PersistError::HashMismatch) => Some(dto::Notice {
            name: "progress".to_string(),
            text: PROGRESS_MISMATCH.to_string(),
        }),
        _ => None,
    }
}

fn live_elapsed(elapsed_ms: u64, phase: Phase, started: Option<u64>, now: u64) -> u64 {
    if phase == Phase::Playing {
        if let Some(started) = started {
            return elapsed_ms.saturating_add(now.saturating_sub(started));
        }
    }
    elapsed_ms
}

fn schedule_save(state: &AppState) {
    let now = (state.now_ms)();
    let due = now.saturating_add(DEBOUNCE_MS).max(1);
    state.save_due_ms.store(due, Ordering::Release);
}

fn progress_from(session: &app::Session, elapsed_ms: u64) -> ProgressFile {
    let completed_at = if session.state.phase == Phase::Solved {
        Some(rfc3339_now())
    } else {
        None
    };
    ProgressFile {
        schema_version: 1,
        puzzle_id: session.state.puzzle_id.clone(),
        puzzle_sha256: app::puzzle_sha256(&session.puzzle),
        seed: session.state.seed,
        letters: session
            .state
            .letters
            .iter()
            .copied()
            .map(|letter| letter.map(|ch| ch.to_string()))
            .collect(),
        marks: session.state.marks.iter().copied().map(mark_name).collect(),
        cursor: ProgressCursor {
            row: session.state.cursor.0,
            col: session.state.cursor.1,
        },
        direction: direction_name(session.state.direction),
        helped: session.state.helped,
        elapsed_ms,
        completed_at,
    }
}

fn mark_name(mark: Mark) -> MarkName {
    match mark {
        Mark::None => MarkName::None,
        Mark::Wrong => MarkName::Wrong,
        Mark::Correct => MarkName::Correct,
        Mark::Revealed => MarkName::Revealed,
    }
}

fn direction_name(dir: Dir) -> DirectionName {
    match dir {
        Dir::Across => DirectionName::Across,
        Dir::Down => DirectionName::Down,
    }
}

fn progress_dir(state: &AppState) -> PathBuf {
    state
        .lexicon_dir
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join("progress"))
        .unwrap_or_else(|| PathBuf::from("progress"))
}

fn progress_path(state: &AppState, seed: u64) -> PathBuf {
    progress_dir(state).join(format!("seed-{seed}.json"))
}

fn rfc3339_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let tod = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = tod / 3_600;
    let minute = (tod % 3_600) / 60;
    let second = tod % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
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

fn monotonic_ms() -> u64 {
    static ORIGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let origin = ORIGIN.get_or_init(Instant::now);
    u64::try_from(origin.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Caller holds `state.session`.
fn clock_get(state: &AppState) -> Option<u64> {
    // SAFETY: the session mutex is held, so this cell is exclusively accessed.
    unsafe { *state.started_ms.get() }
}

/// Caller holds `state.session`.
fn clock_set(state: &AppState, value: Option<u64>) {
    // SAFETY: the session mutex is held, so this cell is exclusively accessed.
    unsafe { *state.started_ms.get() = value }
}

fn ready_flag(state: &AppState) -> Result<bool, String> {
    let ready = state.ready.lock().map_err(|_| INTERNAL.to_string())?;
    Ok(*ready)
}

fn status_text(state: &AppState) -> Result<String, String> {
    let status = state.status.lock().map_err(|_| INTERNAL.to_string())?;
    Ok(status.clone())
}

fn set_status(state: &AppState, text: &str) {
    if let Ok(mut status) = state.status.lock() {
        *status = text.to_string();
    }
}

fn set_ready(state: &AppState, value: bool) {
    if let Ok(mut ready) = state.ready.lock() {
        *ready = value;
    }
}

fn lock_lexicon(state: &AppState) -> Result<MutexGuard<'_, Lexicon>, String> {
    state.lexicon.lock().map_err(|_| INTERNAL.to_string())
}

fn lock_thesaurus(state: &AppState) -> Result<MutexGuard<'_, ThesaurusIndex>, String> {
    state.thesaurus.lock().map_err(|_| INTERNAL.to_string())
}

fn lock_session(state: &AppState) -> Result<MutexGuard<'_, app::Session>, String> {
    state.session.lock().map_err(|_| INTERNAL.to_string())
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

#[cfg(test)]
mod tests {
    use std::panic::AssertUnwindSafe;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    use xword_core::app::{self, GenStop, PuzzleSource};
    use xword_core::lexicon::{self, Lexicon};
    use xword_core::persist::{self, ProgressFile};
    use xword_core::play::{Mark, Phase};
    use xword_core::puzzle::Puzzle;
    use xword_core::puzzle_file;
    use xword_core::thesaurus::ThesaurusIndex;

    use super::*;
    use crate::dto::{ActionDto, NavDto, Notice, PhaseDto};
    use crate::install::{self, Prepared};

    struct SeedFixture;

    impl PuzzleSource for SeedFixture {
        fn puzzle_for_seed(&self, seed: u64) -> Result<Puzzle, GenStop> {
            if seed == 1 {
                Ok(fixture_puzzle())
            } else {
                Err(GenStop::Exhausted)
            }
        }
    }

    struct FailingSource;

    impl PuzzleSource for FailingSource {
        fn puzzle_for_seed(&self, _seed: u64) -> Result<Puzzle, GenStop> {
            Err(GenStop::NoLexicon)
        }
    }

    fn fixture_puzzle() -> Puzzle {
        let file = puzzle_file::from_json_str(include_str!("../../data/fixtures/puzzles/3x3.json"))
            .expect("3x3 fixture parses");
        puzzle_file::to_puzzle(&file).expect("3x3 fixture is a puzzle")
    }

    fn fixture_source() -> Box<dyn PuzzleSource + Send + Sync> {
        Box::new(SeedFixture)
    }

    fn panic_clock() -> Box<dyn Fn() -> u64 + Send + Sync> {
        Box::new(|| panic!("clock read"))
    }

    fn atomic_clock(clock: &Arc<AtomicU64>) -> Box<dyn Fn() -> u64 + Send + Sync> {
        let clock = Arc::clone(clock);
        Box::new(move || clock.load(Ordering::SeqCst))
    }

    fn temp_root() -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("xword-wp9-{}-{nanos}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn test_state(
        ready: bool,
        source: Box<dyn PuzzleSource + Send + Sync>,
        now_ms: Box<dyn Fn() -> u64 + Send + Sync>,
    ) -> AppState {
        let root = temp_root();
        AppState {
            session: Mutex::new(app::Session::installing()),
            lexicon: Mutex::new(Lexicon::empty()),
            thesaurus: Mutex::new(ThesaurusIndex::empty()),
            ready: Mutex::new(ready),
            status: Mutex::new(String::new()),
            fixture_source: Some(source),
            lexicon_dir: root.join("lexicon"),
            pins: None,
            started_ms: UnsafeCell::new(None),
            now_ms,
            save_due_ms: AtomicU64::new(0),
        }
    }

    fn empty_prepared() -> Prepared {
        Prepared {
            lexicon: Lexicon::empty(),
            thesaurus: ThesaurusIndex::empty(),
        }
    }

    fn assert_no_leak(text: &str) {
        for token in [
            "Timeout",
            "Exhausted",
            "NoTemplate",
            "Unclued",
            "NoLexicon",
            "http://",
            "https://",
        ] {
            assert!(!text.contains(token), "{token} in {text}");
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Snap {
        seed: u64,
        letters: Vec<Option<char>>,
        marks: Vec<Mark>,
        cursor: (usize, usize),
        phase: Phase,
        elapsed_ms: u64,
        started: Option<u64>,
    }

    fn snap(state: &AppState) -> Snap {
        let session = state.session.lock().unwrap();
        Snap {
            seed: session.state.seed,
            letters: session.state.letters.clone(),
            marks: session.state.marks.clone(),
            cursor: session.state.cursor,
            phase: session.state.phase,
            elapsed_ms: session.state.elapsed_ms,
            started: clock_get(state),
        }
    }

    fn progress_file(state: &AppState) -> ProgressFile {
        let bytes = std::fs::read(progress_path(state, 1)).unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[test]
    fn civil_from_days_matches_unix_epoch() {
        assert_eq!(super::civil_from_days(0), (1970, 1, 1));
        assert_eq!(super::civil_from_days(1), (1970, 1, 2));
    }

    #[test]
    fn production_does_not_dispatch() {
        let root = temp_root();
        let state = production(root);
        assert!(!*state.ready.lock().unwrap());
        assert_eq!(state.status.lock().unwrap().as_str(), DOWNLOAD_STATUS);
        assert_eq!(state.pins, Some(lexicon::production_pins()));
        assert!(state.fixture_source.is_none());
        {
            let session = state.session.lock().unwrap();
            assert_eq!(session.puzzle.rows, 10);
            assert_eq!(session.state.seed, 0);
            assert!(session.puzzle.clues_across.is_empty());
        }
        let view = get_state(&state).unwrap();
        assert_eq!(view.phase, PhaseDto::Installing);
        assert!(view.cells.is_empty());
        assert!(view.clues.is_empty());
        assert_eq!(view.elapsed_ms, 0);
        assert_eq!(
            view.notices,
            vec![Notice {
                name: "install".into(),
                text: DOWNLOAD_STATUS.into(),
            }]
        );
    }

    #[test]
    fn startup_ok_with_fixture_is_ready() {
        let clock = Arc::new(AtomicU64::new(0));
        let state = test_state(false, fixture_source(), atomic_clock(&clock));
        startup(&state, Ok(empty_prepared()));
        assert!(*state.ready.lock().unwrap());
        let view = get_state(&state).unwrap();
        assert_eq!(view.phase, PhaseDto::Playing);
        assert_eq!(view.seed, 1);
        assert_eq!(view.puzzle_id, "seed-1");
        assert_eq!(view.rows, 3);
        assert_eq!(view.cols, 3);
        assert_eq!(view.cells.len(), 9);
        assert!(view.cells.iter().all(|cell| cell.letter.is_none()));
        assert!(view.clues.iter().any(|clue| clue.text == "Not good"));
        assert_eq!(view.elapsed_ms, 0);
    }

    #[test]
    fn startup_err_is_installing_with_the_error_text() {
        let state = test_state(false, Box::new(FailingSource), panic_clock());
        let err = match install::ensure_with(
            Path::new("."),
            &lexicon::production_pins(),
            |_| panic!("download"),
            |_| panic!("status"),
        ) {
            Ok(_) => panic!("install stub"),
            Err(err) => err,
        };
        let text = err.to_string();
        startup(&state, Err(err));
        assert!(!*state.ready.lock().unwrap());
        let view = get_state(&state).unwrap();
        assert_eq!(view.phase, PhaseDto::Installing);
        assert!(view.cells.is_empty());
        assert!(view.clues.is_empty());
        assert_eq!(view.elapsed_ms, 0);
        assert_eq!(view.notices.len(), 1);
        assert_eq!(view.notices[0].name, "install");
        assert_eq!(view.notices[0].text, text);
        assert_no_leak(&view.notices[0].text);
    }

    #[test]
    fn startup_new_puzzle_err_sets_relaunch_status() {
        let state = test_state(false, Box::new(FailingSource), panic_clock());
        startup(&state, Ok(empty_prepared()));
        assert!(!*state.ready.lock().unwrap());
        let status = state.status.lock().unwrap().clone();
        assert_eq!(status, "No puzzle. Relaunch to try again.");
        assert_no_leak(&status);
        let view = get_state(&state).unwrap();
        assert_eq!(view.phase, PhaseDto::Installing);
        assert!(view.cells.is_empty());
        assert_eq!(view.notices[0].text, status);
    }

    #[test]
    fn get_state_while_not_ready_ignores_session_letters() {
        let state = test_state(false, fixture_source(), panic_clock());
        set_status(&state, "Waiting on the word list");
        {
            let mut session = state.session.lock().unwrap();
            *session = app::Session::from_puzzle(fixture_puzzle(), 1);
            session.state.letters[0] = Some('Z');
            clock_set(&state, Some(99));
        }
        let view = get_state(&state).unwrap();
        assert_eq!(view.phase, PhaseDto::Installing);
        assert!(view.cells.is_empty());
        assert!(view.clues.is_empty());
        assert_eq!(view.elapsed_ms, 0);
        assert_eq!(view.notices[0].text, "Waiting on the word list");

        let poisoned = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let _guard = state.session.lock().unwrap();
            panic!("poison the session");
        }));
        assert!(poisoned.is_err());
        let view = get_state(&state).unwrap();
        assert_eq!(view.phase, PhaseDto::Installing);
        assert!(view.cells.is_empty());
        assert_eq!(view.elapsed_ms, 0);
    }

    #[test]
    fn rejected_dispatch_leaves_state_unchanged() {
        let clock = Arc::new(AtomicU64::new(10));
        let state = test_state(false, fixture_source(), atomic_clock(&clock));
        startup(&state, Ok(empty_prepared()));
        let _ = dispatch(&state, ActionDto::TypeLetter { letter: "A".into() }).unwrap();
        let before = snap(&state);
        let err = dispatch(&state, ActionDto::TypeLetter { letter: "!".into() }).unwrap_err();
        assert_eq!(err, "invalid letter");
        assert_eq!(snap(&state), before);
        assert_no_leak(&err);
    }

    #[test]
    fn refused_new_puzzle_keeps_letters_when_lexicon_is_not_ready() {
        let clock = Arc::new(AtomicU64::new(0));
        let mut state = test_state(true, fixture_source(), atomic_clock(&clock));
        state.pins = Some(lexicon::production_pins());
        {
            let mut session = state.session.lock().unwrap();
            *session = app::Session::from_puzzle(fixture_puzzle(), 1);
            session.state.letters[0] = Some('Q');
            clock_set(&state, Some(0));
        }
        let before = snap(&state);
        let err = dispatch(&state, ActionDto::NewPuzzle { seed: Some(2) }).unwrap_err();
        assert_eq!(err, "word list is not ready");
        assert_no_leak(&err);
        assert_eq!(snap(&state), before);
        assert_eq!(before.letters[0], Some('Q'));
    }

    #[test]
    fn new_puzzle_err_while_ready_sets_generate_notice() {
        let clock = Arc::new(AtomicU64::new(0));
        let state = test_state(false, fixture_source(), atomic_clock(&clock));
        startup(&state, Ok(empty_prepared()));
        let before = snap(&state);
        let view = dispatch(&state, ActionDto::NewPuzzle { seed: None }).unwrap();
        assert_eq!(snap(&state), before);
        assert!(*state.ready.lock().unwrap());
        assert_eq!(
            view.notices,
            vec![Notice {
                name: "generate".into(),
                text: "No puzzle for the next seed.".into(),
            }]
        );
        assert_no_leak(&view.notices[0].text);
        assert_eq!(view.phase, PhaseDto::Playing);
        assert_eq!(view.seed, 1);
    }

    #[test]
    fn clock_follows_while_playing_and_stops_when_solved() {
        let clock = Arc::new(AtomicU64::new(5_000));
        let state = test_state(false, fixture_source(), atomic_clock(&clock));
        startup(&state, Ok(empty_prepared()));
        assert_eq!(get_state(&state).unwrap().elapsed_ms, 0);

        clock.store(5_250, Ordering::SeqCst);
        let view = dispatch(&state, ActionDto::Navigate { dir: NavDto::Right }).unwrap();
        assert_eq!(view.phase, PhaseDto::Playing);
        assert_eq!(view.elapsed_ms, 250);
        assert_eq!(get_state(&state).unwrap().elapsed_ms, 250);

        clock.store(5_900, Ordering::SeqCst);
        let view = dispatch(&state, ActionDto::RevealPuzzle).unwrap();
        assert_eq!(view.phase, PhaseDto::Solved);
        assert_eq!(view.elapsed_ms, 900);
        {
            let session = state.session.lock().unwrap();
            assert_eq!(session.state.elapsed_ms, 900);
            assert_eq!(session.state.phase, Phase::Solved);
            assert_eq!(clock_get(&state), None);
        }

        clock.store(8_000, Ordering::SeqCst);
        let view = get_state(&state).unwrap();
        assert_eq!(view.phase, PhaseDto::Solved);
        assert_eq!(view.elapsed_ms, 900);
        flush(&state).unwrap();
        let file = progress_file(&state);
        assert_eq!(file.elapsed_ms, 900);
        assert!(file.completed_at.is_some());
        {
            let session = state.session.lock().unwrap();
            assert_eq!(session.state.elapsed_ms, 900);
            assert_eq!(clock_get(&state), None);
        }
    }

    #[test]
    fn flush_writes_live_elapsed_without_stopping_the_clock() {
        let clock = Arc::new(AtomicU64::new(1_000));
        let state = test_state(false, fixture_source(), atomic_clock(&clock));
        startup(&state, Ok(empty_prepared()));
        clock.store(1_300, Ordering::SeqCst);
        dispatch(&state, ActionDto::TypeLetter { letter: "A".into() }).unwrap();
        assert!(!progress_path(&state, 1).exists());
        flush(&state).unwrap();
        let file = progress_file(&state);
        assert_eq!(file.elapsed_ms, 300);
        assert_eq!(file.letters[0].as_deref(), Some("A"));
        assert!(file.letters[1..].iter().all(|letter| letter.is_none()));
        assert!(file.completed_at.is_none());
        let current: persist::CurrentFile = serde_json::from_slice(
            &std::fs::read(progress_dir(&state).join("current.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(current.schema_version, 1);
        assert_eq!(current.seed, 1);
        {
            let session = state.session.lock().unwrap();
            assert_eq!(session.state.elapsed_ms, 0);
            assert_eq!(clock_get(&state), Some(1_000));
        }
        clock.store(1_600, Ordering::SeqCst);
        assert_eq!(get_state(&state).unwrap().elapsed_ms, 600);
        shutdown(&state);
        let file = progress_file(&state);
        assert_eq!(file.elapsed_ms, 600);
        {
            let session = state.session.lock().unwrap();
            assert_eq!(session.state.elapsed_ms, 0);
            assert_eq!(clock_get(&state), Some(1_000));
        }

        let view = dispatch(&state, ActionDto::NewPuzzle { seed: Some(1) }).unwrap();
        assert_eq!(view.cells[0].letter.as_deref(), Some("A"));
        assert!(view.cells[1..].iter().all(|cell| cell.letter.is_none()));
        assert_eq!(view.elapsed_ms, 600);
    }

    #[test]
    fn debounce_waits_500ms_without_sleeping() {
        let clock = Arc::new(AtomicU64::new(0));
        let state = test_state(false, fixture_source(), atomic_clock(&clock));
        startup(&state, Ok(empty_prepared()));
        assert!(!progress_path(&state, 1).exists());
        clock.store(100, Ordering::SeqCst);
        dispatch(&state, ActionDto::TypeLetter { letter: "A".into() }).unwrap();
        clock.store(550, Ordering::SeqCst);
        flush_if_due(&state).unwrap();
        assert!(
            !progress_path(&state, 1).exists(),
            "save stays pending until 500 ms after the last change"
        );
        clock.store(600, Ordering::SeqCst);
        flush_if_due(&state).unwrap();
        let file = progress_file(&state);
        assert_eq!(file.elapsed_ms, 600);
        assert_eq!(file.letters[0].as_deref(), Some("A"));
    }

    #[test]
    fn reduce_dto_returns_the_stored_elapsed_ms() {
        let mut session = app::Session::from_puzzle(fixture_puzzle(), 1);
        session.state.elapsed_ms = 42;
        let lexicon = Lexicon::empty();
        let thesaurus = ThesaurusIndex::empty();
        let source = SeedFixture;
        let ctx = app::Ctx {
            lexicon: &lexicon,
            thesaurus: &thesaurus,
            source: &source,
            auto_advance: true,
            scan_attempts: 1,
        };
        let view = reduce_dto(&mut session, ActionDto::ToggleDirection, &ctx).unwrap();
        assert_eq!(view.elapsed_ms, 42);
        assert_eq!(session.state.elapsed_ms, 42);
        assert!(view.notices.is_empty());
    }
}
