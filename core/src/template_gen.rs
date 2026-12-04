//! Random symmetric template generation by a propagating backtracker.
//!
//! The grid is a three-state mask (unknown, white, black). Each assignment also sets the
//! 180-degree partner. Propagation enforces these rules as cells are placed: white runs are at
//! least 3 long in both directions (the edge counts as black), no 2x2 block is all black, and
//! the number of completed 3-letter entries stays within the cap. Each black placement also
//! checks that the non-black cells stay connected. A full grid goes through `screen`, which
//! runs the black-window and cap checks again and then the template validator.
//!
//! Each attempt has a backtrack limit and restarts from a seed-derived value. The same seed
//! gives the same template.

use std::fmt;
use std::time::{Duration, Instant};

use crate::template::{render_text, Template, TemplateError};

/// Smallest side the generator accepts. Shorter grids cannot hold a 3-letter entry in both directions.
pub const MIN_SIDE: usize = 3;

const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// Percent chance that the search tries WHITE before BLACK at an open cell.
const WHITE_FIRST_PERCENT: usize = 82;

/// Limits and filters for one generation run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenParams {
    /// Inclusive lower bound on black cells.
    pub black_min: usize,
    /// Inclusive upper bound on black cells.
    pub black_max: usize,
    /// Largest allowed count of across and down entries of length exactly 3.
    pub max_three_letter: usize,
    /// Attempts (restarts) before giving up.
    pub max_attempts: u64,
    /// Failed branches allowed in one attempt before it restarts.
    pub backtrack_limit: u64,
    /// Wall-clock budget before giving up.
    pub time_budget: Duration,
}

impl GenParams {
    /// Default filters for a grid size, with a 10-second budget, 10 million attempts,
    /// and 1000 backtracks per attempt.
    ///
    /// Black windows: 5x5 is 2..=10, which keeps 13 of the 15 valid 5x5 patterns (drops 0 and 16 black).
    /// 7x7 is 6..=20, which keeps 303 of the 397 valid 7x7 patterns (drops the 21 sparsest and 73 densest).
    /// 10x10 is 20..=40 with a 3-letter cap of 10. 15x15 is 36..=40 (agreed design).
    /// Other sizes use 8%..=40% of the cells `[INFERENCE]`.
    /// 3-letter caps: 8 for 5x5 (keeps all 15 valid), 6 for 7x7 (keeps 330 of 397),
    /// 10 for 15x15 and other sizes `[INFERENCE]`, with no enumeration behind it.
    pub fn for_size(rows: usize, cols: usize) -> GenParams {
        let (black_min, black_max, max_three_letter) = match (rows, cols) {
            (5, 5) => (2, 10, 8),
            (7, 7) => (6, 20, 6),
            (15, 15) => (36, 40, 10),
            (10, 10) => (20, 40, 10),
            _ => {
                let cells = rows * cols;
                (cells * 8 / 100, (cells * 40 + 99) / 100, 10)
            }
        };
        GenParams {
            black_min,
            black_max,
            max_three_letter,
            max_attempts: 10_000_000,
            backtrack_limit: 1_000,
            time_budget: Duration::from_secs(10),
        }
    }
}

/// Why a candidate was rejected by `screen`. Filters run in this order, then the validator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reject {
    BlackCount { black: usize },
    TwoByTwo,
    ThreeLetters { count: usize },
    Validator(TemplateError),
}

/// Which limit ended a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Attempts,
    Time,
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stop::Attempts => write!(f, "attempt limit"),
            Stop::Time => write!(f, "time budget"),
        }
    }
}

/// Why generation did not return a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenError {
    TooSmall { rows: usize, cols: usize },
    BadWindow { black_min: usize, black_max: usize, cells: usize },
    Exhausted { stop: Stop, attempts: u64, backtracks: u64, elapsed: Duration },
}

impl fmt::Display for GenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GenError::TooSmall { rows, cols } => {
                write!(f, "grid {rows}x{cols} is too small (sides must be at least {MIN_SIDE})")
            }
            GenError::BadWindow { black_min, black_max, cells } => {
                write!(f, "black window {black_min}..={black_max} is invalid for {cells} cells")
            }
            GenError::Exhausted { stop, attempts, backtracks, elapsed } => write!(
                f,
                "no template accepted: stopped at {stop} after {attempts} attempts and {backtracks} backtracks in {:.3} s",
                elapsed.as_secs_f64()
            ),
        }
    }
}

impl std::error::Error for GenError {}

/// A template accepted by `generate_template`.
#[derive(Debug, Clone)]
pub struct Generated {
    pub template: Template,
    /// Attempts started, including the successful one.
    pub attempts: u64,
    /// Failed branches summed over all attempts.
    pub backtracks: u64,
    pub elapsed: Duration,
}

/// Runs the filters, then the template validator, on a complete white-cell mask (row-major).
pub fn screen(rows: usize, cols: usize, white: &[bool], params: &GenParams) -> Result<Template, Reject> {
    debug_assert_eq!(white.len(), rows * cols);
    let black = white.iter().filter(|&&w| !w).count();
    if black < params.black_min || black > params.black_max {
        return Err(Reject::BlackCount { black });
    }
    if has_black_2x2(rows, cols, white) {
        return Err(Reject::TwoByTwo);
    }
    let count = three_letter_count(rows, cols, white);
    if count > params.max_three_letter {
        return Err(Reject::ThreeLetters { count });
    }
    Template::parse(&render_text(rows, cols, white)).map_err(Reject::Validator)
}

/// Generates one template. Each attempt runs a search from a seed-derived value, and the first
/// attempt that reaches a valid grid is returned. The same `seed` gives the same template.
pub fn generate_template(
    rows: usize,
    cols: usize,
    params: &GenParams,
    seed: u64,
) -> Result<Generated, GenError> {
    check_size(rows, cols, params)?;
    let start = Instant::now();
    let mut attempts = 0;
    let mut backtracks = 0;
    let stop = loop {
        if attempts >= params.max_attempts {
            break Stop::Attempts;
        }
        if start.elapsed() >= params.time_budget {
            break Stop::Time;
        }
        let mut search = Search::new(rows, cols, *params, attempt_seed(seed, attempts));
        attempts += 1;
        let found = search.run();
        backtracks += search.backtracks;
        if let Some(template) = found {
            return Ok(Generated { template, attempts, backtracks, elapsed: start.elapsed() });
        }
    };
    Err(GenError::Exhausted { stop, attempts, backtracks, elapsed: start.elapsed() })
}

fn check_size(rows: usize, cols: usize, params: &GenParams) -> Result<(), GenError> {
    if rows < MIN_SIDE || cols < MIN_SIDE {
        return Err(GenError::TooSmall { rows, cols });
    }
    let cells = rows * cols;
    if params.black_min > params.black_max || params.black_max > cells {
        return Err(GenError::BadWindow { black_min: params.black_min, black_max: params.black_max, cells });
    }
    Ok(())
}

// Seed for one attempt. Each attempt gets its own stream, so a restart explores a new order.
fn attempt_seed(seed: u64, attempt: u64) -> u64 {
    SplitMix(seed.wrapping_add(attempt.wrapping_mul(GOLDEN))).next_u64()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    Unknown,
    White,
    Black,
}

// One search attempt. Cells are assigned in pairs; `trail` records every assignment so that
// a failed branch can be undone.
struct Search {
    rows: usize,
    cols: usize,
    params: GenParams,
    cells: Vec<Cell>,
    unknown: usize,
    black: usize,
    // Completed 3-letter entries per row and per column, and their total.
    row_threes: Vec<usize>,
    col_threes: Vec<usize>,
    threes: usize,
    trail: Vec<usize>,
    // Cells whose neighbourhood propagation must check.
    queue: Vec<usize>,
    // Scratch space for the connectivity check.
    seen: Vec<bool>,
    stack: Vec<usize>,
    rng: SplitMix,
    backtracks: u64,
    backtrack_limit: u64,
    found: Option<Template>,
}

impl Search {
    fn new(rows: usize, cols: usize, params: GenParams, seed: u64) -> Search {
        let cells = rows * cols;
        Search {
            rows,
            cols,
            params,
            cells: vec![Cell::Unknown; cells],
            unknown: cells,
            black: 0,
            row_threes: vec![0; rows],
            col_threes: vec![0; cols],
            threes: 0,
            trail: Vec::new(),
            queue: Vec::new(),
            seen: Vec::new(),
            stack: Vec::new(),
            rng: SplitMix(seed),
            backtracks: 0,
            backtrack_limit: params.backtrack_limit,
            found: None,
        }
    }

    fn run(&mut self) -> Option<Template> {
        self.solve();
        self.found.take()
    }

    // Depth-first search over the first unknown cell in row-major order. Returns true when a
    // complete grid passes `screen`. Stops early once the backtrack limit is reached.
    fn solve(&mut self) -> bool {
        let Some(cell) = self.cells.iter().position(|&c| c == Cell::Unknown) else {
            return self.accept_leaf();
        };
        let first = if self.rng.below(100) < WHITE_FIRST_PERCENT { Cell::White } else { Cell::Black };
        let second = if first == Cell::White { Cell::Black } else { Cell::White };
        for value in [first, second] {
            if self.backtracks >= self.backtrack_limit {
                return false;
            }
            let mark = self.trail.len();
            if self.place(cell, value) && self.solve() {
                return true;
            }
            self.undo(mark);
            self.backtracks += 1;
        }
        false
    }

    fn accept_leaf(&mut self) -> bool {
        let white: Vec<bool> = self.cells.iter().map(|&c| c == Cell::White).collect();
        match screen(self.rows, self.cols, &white, &self.params) {
            Ok(template) => {
                self.found = Some(template);
                true
            }
            Err(_) => false,
        }
    }

    // Assigns a value to a cell and its partner, then propagates. A black placement also
    // requires the non-black cells to stay connected.
    fn place(&mut self, cell: usize, value: Cell) -> bool {
        if !self.assign(cell, value) || !self.propagate() {
            return false;
        }
        value == Cell::White || self.non_black_connected()
    }

    fn assign(&mut self, cell: usize, value: Cell) -> bool {
        let partner = self.cells.len() - 1 - cell;
        self.set(cell, value) && self.set(partner, value) && self.within_bounds()
    }

    fn set(&mut self, cell: usize, value: Cell) -> bool {
        let current = self.cells[cell];
        match current {
            _ if current == value => true,
            Cell::Unknown => {
                self.cells[cell] = value;
                self.trail.push(cell);
                self.unknown -= 1;
                if value == Cell::Black {
                    self.black += 1;
                }
                self.queue.push(cell);
                self.refresh_lines(cell);
                true
            }
            _ => false,
        }
    }

    fn within_bounds(&self) -> bool {
        let p = &self.params;
        self.black <= p.black_max
            && self.black + self.unknown >= p.black_min
            && self.threes <= p.max_three_letter
    }

    // Recounts completed 3-letter entries in the row and column of `cell`. Every entry lies
    // inside one line, so only these two lines change when `cell` changes.
    fn refresh_lines(&mut self, cell: usize) {
        let (rows, cols) = (self.rows, self.cols);
        let (r, c) = (cell / cols, cell % cols);
        let row = completed_threes((0..cols).map(|k| self.cells[r * cols + k]));
        self.threes = self.threes + row - self.row_threes[r];
        self.row_threes[r] = row;
        let col = completed_threes((0..rows).map(|k| self.cells[k * cols + c]));
        self.threes = self.threes + col - self.col_threes[c];
        self.col_threes[c] = col;
    }

    fn undo(&mut self, mark: usize) {
        while self.trail.len() > mark {
            if let Some(cell) = self.trail.pop() {
                if self.cells[cell] == Cell::Black {
                    self.black -= 1;
                }
                self.cells[cell] = Cell::Unknown;
                self.unknown += 1;
                self.refresh_lines(cell);
            }
        }
        self.queue.clear();
    }

    // Drains the queue. Returns false on a contradiction.
    fn propagate(&mut self) -> bool {
        let cols = self.cols;
        while let Some(cell) = self.queue.pop() {
            let (r, c) = (cell / cols, cell % cols);
            let value = self.cells[cell];
            match value {
                Cell::White => {
                    // A white cell right after black or the edge starts a run: the next two cells must be white.
                    if (c == 0 || self.cells[cell - 1] == Cell::Black) && !self.force_run(r, c, 0, 1) {
                        return false;
                    }
                    if (r == 0 || self.cells[cell - cols] == Cell::Black) && !self.force_run(r, c, 1, 0) {
                        return false;
                    }
                }
                Cell::Black => {
                    // A white cell right after this black cell starts a run.
                    if c + 1 < cols && self.cells[cell + 1] == Cell::White && !self.force_run(r, c + 1, 0, 1) {
                        return false;
                    }
                    if r + 1 < self.rows
                        && self.cells[cell + cols] == Cell::White
                        && !self.force_run(r + 1, c, 1, 0)
                    {
                        return false;
                    }
                    if !self.check_blocks(r, c) {
                        return false;
                    }
                }
                Cell::Unknown => {}
            }
        }
        true
    }

    // Forces the two cells after (r, c) in direction (dr, dc) to white. Fails if one is outside the grid.
    fn force_run(&mut self, r: usize, c: usize, dr: usize, dc: usize) -> bool {
        for k in 1..=2 {
            let (nr, nc) = (r + dr * k, c + dc * k);
            if nr >= self.rows || nc >= self.cols || !self.assign(nr * self.cols + nc, Cell::White) {
                return false;
            }
        }
        true
    }

    // Checks each 2x2 block that contains (r, c). Four black cells fail; three black cells force the fourth white.
    fn check_blocks(&mut self, r: usize, c: usize) -> bool {
        let cols = self.cols;
        for top in r.saturating_sub(1)..=r {
            for left in c.saturating_sub(1)..=c {
                if top + 1 >= self.rows || left + 1 >= cols {
                    continue;
                }
                let quad = [
                    top * cols + left,
                    top * cols + left + 1,
                    (top + 1) * cols + left,
                    (top + 1) * cols + left + 1,
                ];
                let black = quad.iter().filter(|&&i| self.cells[i] == Cell::Black).count();
                if black == 4 {
                    return false;
                }
                if black == 3 {
                    if let Some(&open) = quad.iter().find(|&&i| self.cells[i] == Cell::Unknown) {
                        if !self.assign(open, Cell::White) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }

    // Checks that the non-black cells form one 4-connected region.
    fn non_black_connected(&mut self) -> bool {
        let (rows, cols) = (self.rows, self.cols);
        let total = self.cells.iter().filter(|&&c| c != Cell::Black).count();
        let Some(start) = self.cells.iter().position(|&c| c != Cell::Black) else {
            return true;
        };
        self.seen.clear();
        self.seen.resize(rows * cols, false);
        self.stack.clear();
        self.seen[start] = true;
        self.stack.push(start);
        let mut reached = 1;
        while let Some(i) = self.stack.pop() {
            let (r, c) = (i / cols, i % cols);
            let neighbours = [
                (r > 0).then(|| i - cols),
                (r + 1 < rows).then(|| i + cols),
                (c > 0).then(|| i - 1),
                (c + 1 < cols).then(|| i + 1),
            ];
            for n in neighbours.into_iter().flatten() {
                if self.cells[n] != Cell::Black && !self.seen[n] {
                    self.seen[n] = true;
                    self.stack.push(n);
                    reached += 1;
                }
            }
        }
        reached == total
    }
}

// Counts runs of exactly three white cells bounded on both ends by black or the edge.
// An unknown cell does not bound a run, so such a run is not counted yet.
fn completed_threes(line: impl Iterator<Item = Cell>) -> usize {
    let mut count = 0;
    let mut run = 0;
    let mut bounded = true; // the edge counts as black
    for cell in line {
        match cell {
            Cell::White => run += 1,
            other => {
                if run == 3 && bounded && other == Cell::Black {
                    count += 1;
                }
                bounded = other == Cell::Black;
                run = 0;
            }
        }
    }
    if run == 3 && bounded {
        count += 1;
    }
    count
}

fn has_black_2x2(rows: usize, cols: usize, white: &[bool]) -> bool {
    if rows < 2 || cols < 2 {
        return false;
    }
    (0..rows - 1).any(|r| {
        (0..cols - 1).any(|c| {
            let i = r * cols + c;
            !white[i] && !white[i + 1] && !white[i + cols] && !white[i + cols + 1]
        })
    })
}

// Counts across and down runs of exactly three white cells.
fn three_letter_count(rows: usize, cols: usize, white: &[bool]) -> usize {
    let across: usize = (0..rows)
        .map(|r| runs_of_three((0..cols).map(|c| white[r * cols + c])))
        .sum();
    let down: usize = (0..cols)
        .map(|c| runs_of_three((0..rows).map(|r| white[r * cols + c])))
        .sum();
    across + down
}

fn runs_of_three(cells: impl Iterator<Item = bool>) -> usize {
    let mut count = 0;
    let mut len = 0;
    for white in cells.chain(std::iter::once(false)) {
        if white {
            len += 1;
        } else {
            if len == 3 {
                count += 1;
            }
            len = 0;
        }
    }
    count
}

struct SplitMix(u64);

impl SplitMix {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(GOLDEN);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    // Uniform-ish value in `0..n`; `n` must be at least 1.
    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}
