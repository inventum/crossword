//! Play state. These types do not derive serde.

use crate::template::Dir;

/// `Playing` or `Solved`. The installing screen is a desktop phase, not a play phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Playing,
    Solved,
}

/// Check and reveal marks. `None` means unchecked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    None,
    Wrong,
    Correct,
    Revealed,
}

/// Keyboard arrows. Slot direction stays `template::Dir`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Left,
    Right,
    Up,
    Down,
}

/// Letters the player has typed or revealed. Same length as `Puzzle::solution`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayState {
    pub puzzle_id: String,
    pub seed: u64,
    pub letters: Vec<Option<char>>,
    pub marks: Vec<Mark>,
    pub cursor: (usize, usize),
    pub direction: Dir,
    pub phase: Phase,
    pub helped: bool,
    pub elapsed_ms: u64,
}
