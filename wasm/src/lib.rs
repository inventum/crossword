//! Browser host. The session stays in Rust memory. The page owns the clock.

use std::cell::RefCell;

use wasm_bindgen::prelude::*;
use xword_core::app::{self, apply_saved, progress_file, PuzzleSource};
use xword_core::daily::DailyFile;
use xword_core::lexicon::Lexicon;
use xword_core::persist::ProgressFile;
use xword_core::puzzle::Puzzle;
use xword_core::puzzle_file;
use xword_core::thesaurus::ThesaurusIndex;
use xword_core::wire::{self, ActionDto};

struct Fixed {
    puzzle: Puzzle,
    seed: u64,
}

impl PuzzleSource for Fixed {
    fn puzzle_for_seed(&self, seed: u64) -> Result<Puzzle, app::GenStop> {
        if seed == self.seed {
            Ok(self.puzzle.clone())
        } else {
            Err(app::GenStop::NoLexicon)
        }
    }
}

struct Host {
    session: app::Session,
    lexicon: Lexicon,
    thesaurus: ThesaurusIndex,
    source: Fixed,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

#[wasm_bindgen]
pub fn load_daily(daily_json: &str, progress_json: Option<String>) -> Result<String, JsValue> {
    let bundle: DailyFile = serde_json::from_str(daily_json).map_err(|_| js("invalid daily file"))?;
    let puzzle = puzzle_file::to_puzzle(&bundle.puzzle).map_err(|_| js("invalid daily file"))?;
    let mut session = app::Session::from_puzzle(puzzle.clone(), bundle.seed);
    if let Some(progress) = progress_json {
        let file: ProgressFile = serde_json::from_str(&progress).map_err(|_| js("progress: saved progress is missing"))?;
        apply_saved(&mut session, file).map_err(|err| js(format!("progress: {err}")))?;
    }
    let thesaurus_json = serde_json::to_string(&bundle.thesaurus).map_err(|_| js("invalid daily file"))?;
    let thesaurus = ThesaurusIndex::from_json_str(&thesaurus_json).map_err(|_| js("invalid daily file"))?;
    let host = Host {
        session,
        lexicon: Lexicon::empty(),
        thesaurus,
        source: Fixed { puzzle, seed: bundle.seed },
    };
    let view = wire::ui_state(&host.session);
    HOST.with(|slot| *slot.borrow_mut() = Some(host));
    serde_json::to_string(&view).map_err(|_| js("could not encode state"))
}

#[wasm_bindgen]
pub fn dispatch_action(action_json: &str) -> Result<String, JsValue> {
    HOST.with(|slot| {
        let mut borrowed = slot.borrow_mut();
        let host = borrowed.as_mut().ok_or_else(|| js("no puzzle is loaded"))?;
        let action: ActionDto = serde_json::from_str(action_json).map_err(|_| js("invalid action"))?;
        let action = action.into_actions().map_err(|err| js(err.to_string()))?;
        let ctx = app::Ctx {
            lexicon: &host.lexicon,
            thesaurus: &host.thesaurus,
            source: &host.source,
            auto_advance: true,
            scan_attempts: 1,
        };
        app::reduce(&mut host.session, action, &ctx).map_err(|err| js(err.to_string()))?;
        let view = wire::ui_state(&host.session);
        serde_json::to_string(&view).map_err(|_| js("could not encode state"))
    })
}

#[wasm_bindgen]
pub fn save_progress(elapsed_ms: u64, completed_at: Option<String>) -> Result<String, JsValue> {
    HOST.with(|slot| {
        let borrowed = slot.borrow();
        let host = borrowed.as_ref().ok_or_else(|| js("no puzzle is loaded"))?;
        let file = progress_file(&host.session, elapsed_ms, completed_at);
        serde_json::to_string(&file).map_err(|_| js("could not encode progress"))
    })
}

fn js(message: impl Into<String>) -> JsValue {
    JsValue::from_str(&message.into())
}
