//! Core crossword logic: grid templates, the fill word list, and the fill solver.

pub mod fill;
pub mod template;
pub mod template_gen;
pub mod wordlist;

pub use fill::{fill, fill_text, Attempt, AttemptStop, Entry, FillParams, FillResult, Status};
pub use template::{Dir, Slot, Template, TemplateError};
pub use template_gen::{generate_template, GenError, GenParams, Generated};
pub use wordlist::{Word, WordList};
