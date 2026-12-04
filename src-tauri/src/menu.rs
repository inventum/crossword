//! Native menu: Reveal Puzzle, About, and Quit.

use std::time::Duration;

use tauri::menu::{Menu, MenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Runtime};

const REVEAL_ID: &str = "reveal-puzzle";
const ABOUT_ID: &str = "about";
const QUIT_ID: &str = "quit";

/// Reveal Puzzle, About, Quit, in that order.
pub fn item_labels() -> [&'static str; 3] {
    ["Reveal Puzzle", "About", "Quit"]
}

pub fn attach<R: Runtime>(app: &AppHandle<R>) {
    let _ = install_menu(app);
    app.on_menu_event(|app, event| on_menu(app, event.id().as_ref()));
    watch_close(app);
    if app.try_state::<crate::session::AppState>().is_some() {
        spawn_saver(app.clone());
    }
}

fn install_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let [reveal, about, quit] = item_labels();
    let reveal = MenuItem::with_id(app, REVEAL_ID, reveal, true, None::<&str>)?;
    let about = MenuItem::with_id(app, ABOUT_ID, about, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT_ID, quit, true, Some("CmdOrCtrl+Q"))?;
    let submenu = Submenu::with_items(app, "Crossword", true, &[&reveal, &about, &quit])?;
    let menu = Menu::with_items(app, &[&submenu])?;
    app.set_menu(menu)?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuEffect {
    Emit(&'static str),
    Quit,
}

fn menu_effect(id: &str) -> Option<MenuEffect> {
    match id {
        REVEAL_ID => Some(MenuEffect::Emit("menu-reveal-puzzle")),
        ABOUT_ID => Some(MenuEffect::Emit("menu-about")),
        QUIT_ID => Some(MenuEffect::Quit),
        _ => None,
    }
}

fn on_menu<R: Runtime>(app: &AppHandle<R>, id: &str) {
    match menu_effect(id) {
        Some(MenuEffect::Emit(name)) => {
            let _ = app.emit(name, ());
        }
        Some(MenuEffect::Quit) => {
            if let Some(state) = app.try_state::<crate::session::AppState>() {
                crate::session::shutdown(&state);
            }
            app.exit(0);
        }
        None => {}
    }
}

fn watch_close<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let handle = app.clone();
    window.on_window_event(move |event| {
        if matches!(
            event,
            tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
        ) {
            if let Some(state) = handle.try_state::<crate::session::AppState>() {
                crate::session::shutdown(&state);
            }
        }
    });
}

fn spawn_saver<R: Runtime + 'static>(app: AppHandle<R>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(100));
        let Some(state) = app.try_state::<crate::session::AppState>() else {
            break;
        };
        let _ = crate::session::flush_if_due(&state);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_labels_are_reveal_about_quit() {
        assert_eq!(item_labels(), ["Reveal Puzzle", "About", "Quit"]);
        for banned in ["Check", "Reveal letter", "Reveal word", "New puzzle"] {
            assert!(
                !item_labels().iter().any(|label| *label == banned),
                "{banned} is not a native menu item"
            );
        }
    }

    /// `attach` is `fn(&AppHandle<R>)` and wires these ids. The body is not
    /// called: the native menu needs the main thread, and D-21 says tests do not call it.
    #[test]
    fn attach_emits_reveal_and_about_and_quit_exits() {
        let attach_fn: fn(&tauri::AppHandle<tauri::Wry>) = attach::<tauri::Wry>;
        let _ = attach_fn;
        assert_eq!(
            menu_effect(REVEAL_ID),
            Some(MenuEffect::Emit("menu-reveal-puzzle"))
        );
        assert_eq!(menu_effect(ABOUT_ID), Some(MenuEffect::Emit("menu-about")));
        assert_eq!(menu_effect(QUIT_ID), Some(MenuEffect::Quit));
        assert!(menu_effect("check").is_none());
        assert!(menu_effect("reveal-letter").is_none());
        assert!(menu_effect("reveal-word").is_none());
        assert!(menu_effect("new-puzzle").is_none());
    }
}
