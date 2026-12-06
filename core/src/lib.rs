//! Core crossword logic: grid templates, the fill word list, and the fill solver.

pub mod fill;
pub mod template;
pub mod template_gen;
pub mod wordlist;

pub mod app;
pub mod daily;
pub mod grid;
pub mod lexicon;
pub mod persist;
pub mod play;
pub mod puzzle;
pub mod puzzle_file;
pub mod thesaurus;
pub mod wire;

pub use fill::{fill, fill_text, Attempt, AttemptStop, Entry, FillParams, FillResult, Status};
pub use template::{Dir, Slot, Template, TemplateError};
pub use template_gen::{generate_template, GenError, GenParams, Generated};
pub use wordlist::{Word, WordList};
