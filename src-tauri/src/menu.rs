//! Native menu stub. Labels only; the menu itself is built later.

/// Reveal Puzzle, About, Quit, in that order.
pub fn item_labels() -> [&'static str; 3] {
    ["Reveal Puzzle", "About", "Quit"]
}

pub fn attach<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let _ = app;
}
