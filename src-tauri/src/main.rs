//! Tauri builder: dialog plugin, two commands, and the install task.

use tauri::{App, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use xword_desktop::dto::{ActionDto, UiState};
use xword_desktop::session::{self, AppState};
use xword_desktop::{install, menu};

fn fatal(app: &App, message: &str) -> ! {
    app.dialog()
        .message(message)
        .title("Crossword")
        .kind(MessageDialogKind::Error)
        .blocking_show();
    std::process::exit(1);
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![get_state, dispatch])
        .setup(|app| {
            let app_data_dir = match app.path().app_data_dir() {
                Ok(dir) => dir,
                Err(_) => fatal(app, "Could not open the save folder."),
            };
            app.manage(session::production(app_data_dir));
            menu::attach(app.handle());
            let handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let state = handle.state::<AppState>();
                let dir = state.lexicon_dir.clone();
                let prepared = install::ensure_production(&dir, |text| {
                    if let Ok(mut status) = state.status.lock() {
                        *status = text.to_string();
                    }
                });
                session::startup(&state, prepared);
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("tauri run");
}

#[tauri::command]
fn get_state(state: tauri::State<'_, AppState>) -> Result<UiState, String> {
    session::get_state(&state)
}

#[tauri::command]
fn dispatch(state: tauri::State<'_, AppState>, action: ActionDto) -> Result<UiState, String> {
    session::dispatch(&state, action)
}
