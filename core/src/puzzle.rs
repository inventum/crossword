//! Puzzle model. These types do not derive serde.

/// One clue in an across or down list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clue {
    pub number: u16,
    pub text: String,
}

/// A filled crossword. `None` in `solution` is a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Puzzle {
    pub id: String,
    pub title: String,
    pub author: String,
    pub rows: usize,
    pub cols: usize,
    pub solution: Vec<Option<char>>,
    pub clues_across: Vec<Clue>,
    pub clues_down: Vec<Clue>,
}

/// Validation split. A warning does not reject the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidateOutcome {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}
