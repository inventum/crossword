//! Grid templates: text parsing, validation, and slot extraction.

use std::fmt;

/// Direction of a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Across,
    Down,
}

impl Dir {
    /// Index into `Template::cell_slots`: 0 for across, 1 for down.
    pub fn index(self) -> usize {
        match self {
            Dir::Across => 0,
            Dir::Down => 1,
        }
    }
}

/// A run of white cells that must hold one word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub dir: Dir,
    /// `(row, col)` of the first cell.
    pub start: (usize, usize),
    pub len: usize,
    /// Row-major cell indices in reading order.
    pub cells: Vec<usize>,
}

/// A validated block pattern.
#[derive(Debug, Clone)]
pub struct Template {
    pub rows: usize,
    pub cols: usize,
    /// Row-major; `true` for a white cell.
    pub white: Vec<bool>,
    pub slots: Vec<Slot>,
    /// Per cell: slot index for `[across, down]`.
    pub cell_slots: Vec<[Option<usize>; 2]>,
}

/// Why a template text is rejected. Row and column indices are zero-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateError {
    Empty,
    Ragged { row: usize, expected: usize, found: usize },
    BadChar { row: usize, col: usize, ch: char },
    Asymmetric { row: usize, col: usize },
    ShortRun { row: usize, col: usize, dir: Dir, len: usize },
    Disconnected,
    /// `parse` was given text with several grids. Use `parse_all`.
    MultipleGrids { count: usize },
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TemplateError::Empty => write!(f, "template has no white cells"),
            TemplateError::Ragged { row, expected, found } => {
                write!(f, "row {row} has {found} cells, expected {expected}")
            }
            TemplateError::BadChar { row, col, ch } => {
                write!(f, "row {row}, col {col}: bad character {ch:?} (use # and .)")
            }
            TemplateError::Asymmetric { row, col } => {
                write!(f, "not 180-degree symmetric at row {row}, col {col}")
            }
            TemplateError::ShortRun { row, col, dir, len } => {
                let name = match dir {
                    Dir::Across => "across",
                    Dir::Down => "down",
                };
                write!(f, "{name} run of length {len} at row {row}, col {col} (need 3 or more)")
            }
            TemplateError::Disconnected => write!(f, "white cells are not all connected"),
            TemplateError::MultipleGrids { count } => {
                write!(f, "text holds {count} grids separated by blank lines (use parse_all)")
            }
        }
    }
}

impl std::error::Error for TemplateError {}

impl Template {
    /// Parses a text that holds exactly one grid: `#` black, `.` white. A blank line
    /// separates grids, so text with more than one grid is an error; use `parse_all`.
    pub fn parse(text: &str) -> Result<Template, TemplateError> {
        let blocks = split_blocks(text);
        match blocks.len() {
            0 => Err(TemplateError::Empty),
            1 => Template::parse_block(&blocks[0]),
            count => Err(TemplateError::MultipleGrids { count }),
        }
    }

    /// Parses and validates each grid in a text. Grids are separated by blank lines.
    /// Results are in file order, one per grid.
    pub fn parse_all(text: &str) -> Vec<Result<Template, TemplateError>> {
        split_blocks(text).iter().map(|block| Template::parse_block(block)).collect()
    }

    // Parses and validates one block of non-blank, trimmed lines.
    fn parse_block(lines: &[&str]) -> Result<Template, TemplateError> {
        let grid: Vec<Vec<char>> = lines.iter().map(|line| line.chars().collect()).collect();
        let rows = grid.len();
        let cols = grid.first().map_or(0, Vec::len);
        for (row, line) in grid.iter().enumerate() {
            if line.len() != cols {
                return Err(TemplateError::Ragged { row, expected: cols, found: line.len() });
            }
            if let Some(col) = line.iter().position(|&ch| ch != '#' && ch != '.') {
                return Err(TemplateError::BadChar { row, col, ch: line[col] });
            }
        }
        let white: Vec<bool> = grid.iter().flatten().map(|&ch| ch == '.').collect();
        if !white.iter().any(|&w| w) {
            return Err(TemplateError::Empty);
        }

        for row in 0..rows {
            for col in 0..cols {
                if white[row * cols + col] != white[(rows - 1 - row) * cols + (cols - 1 - col)] {
                    return Err(TemplateError::Asymmetric { row, col });
                }
            }
        }

        let mut slots = Vec::new();
        let mut cell_slots: Vec<[Option<usize>; 2]> = vec![[None, None]; rows * cols];
        for dir in [Dir::Across, Dir::Down] {
            let (lines, span) = match dir {
                Dir::Across => (rows, cols),
                Dir::Down => (cols, rows),
            };
            let cell = |line: usize, k: usize| match dir {
                Dir::Across => line * cols + k,
                Dir::Down => k * cols + line,
            };
            for line in 0..lines {
                let mut k = 0;
                while k < span {
                    if !white[cell(line, k)] {
                        k += 1;
                        continue;
                    }
                    let start = k;
                    while k < span && white[cell(line, k)] {
                        k += 1;
                    }
                    let first = cell(line, start);
                    let len = k - start;
                    if len < 3 {
                        return Err(TemplateError::ShortRun {
                            row: first / cols,
                            col: first % cols,
                            dir,
                            len,
                        });
                    }
                    let cells: Vec<usize> = (start..k).map(|i| cell(line, i)).collect();
                    for &c in &cells {
                        cell_slots[c][dir.index()] = Some(slots.len());
                    }
                    slots.push(Slot { dir, start: (first / cols, first % cols), len, cells });
                }
            }
        }

        let first_white = white.iter().position(|&w| w).unwrap_or(0);
        let mut seen = vec![false; rows * cols];
        let mut stack = vec![first_white];
        seen[first_white] = true;
        let mut reached = 1;
        while let Some(cell) = stack.pop() {
            let (r, c) = (cell / cols, cell % cols);
            let mut next = Vec::with_capacity(4);
            if r > 0 {
                next.push(cell - cols);
            }
            if r + 1 < rows {
                next.push(cell + cols);
            }
            if c > 0 {
                next.push(cell - 1);
            }
            if c + 1 < cols {
                next.push(cell + 1);
            }
            for n in next {
                if white[n] && !seen[n] {
                    seen[n] = true;
                    reached += 1;
                    stack.push(n);
                }
            }
        }
        if reached != white.iter().filter(|&&w| w).count() {
            return Err(TemplateError::Disconnected);
        }

        Ok(Template { rows, cols, white, slots, cell_slots })
    }
}

// Splits text into blocks of consecutive non-blank lines, each trimmed.
fn split_blocks(text: &str) -> Vec<Vec<&str>> {
    let mut blocks = Vec::new();
    let mut current = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() {
            if !current.is_empty() {
                blocks.push(std::mem::take(&mut current));
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        blocks.push(current);
    }
    blocks
}

/// Renders a white-cell mask as template text: `.` for white, `#` for black, one line per row.
pub fn render_text(rows: usize, cols: usize, white: &[bool]) -> String {
    let mut text = String::with_capacity((cols + 1) * rows);
    for r in 0..rows {
        for c in 0..cols {
            text.push(if white[r * cols + c] { '.' } else { '#' });
        }
        text.push('\n');
    }
    text
}
