//! Fill: backtracking over slots with MRV, forward checking, seeded tie-breaks, and restarts.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::template::{Dir, Template};
use crate::wordlist::WordList;

const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// Outcome of a fill run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Solved,
    /// The time budget ran out.
    Timeout,
    /// The search space was exhausted with no fill.
    Exhausted,
    /// The template did not parse or has no slots.
    NoTemplate,
}

/// Inputs to `fill`.
#[derive(Debug, Clone, Copy)]
pub struct FillParams {
    pub seed: u64,
    pub time_budget: Duration,
    /// Search nodes allowed per attempt before a restart.
    pub node_budget_per_attempt: u64,
}

/// One placed word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub dir: Dir,
    pub row: usize,
    pub col: usize,
    pub answer: String,
    pub score: u32,
}

/// Result of `fill`. On failure, `grid` and `entries` hold the best partial fill.
#[derive(Debug, Clone)]
pub struct FillResult {
    pub status: Status,
    /// Row-major rows; `None` is black, `Some('.')` is open and empty.
    pub grid: Vec<Vec<Option<char>>>,
    pub entries: Vec<Entry>,
    pub attempts: u64,
    pub nodes: u64,
    pub elapsed: Duration,
}

/// Fills a parsed template from a word list.
pub fn fill(template: &Template, wordlist: &WordList, params: &FillParams) -> FillResult {
    let start = Instant::now();
    let deadline = start.checked_add(params.time_budget);
    let mut search = Search::new(template, wordlist, params, deadline);
    let status = if template.slots.is_empty() {
        Status::NoTemplate
    } else {
        search.run()
    };
    search.result(status, start.elapsed())
}

/// Parses `text` as a template, then fills it. Returns `NoTemplate` if it does not parse.
pub fn fill_text(text: &str, wordlist: &WordList, params: &FillParams) -> FillResult {
    match Template::parse(text) {
        Ok(template) => fill(&template, wordlist, params),
        Err(_) => FillResult {
            status: Status::NoTemplate,
            grid: Vec::new(),
            entries: Vec::new(),
            attempts: 0,
            nodes: 0,
            elapsed: Duration::ZERO,
        },
    }
}

enum Step {
    Solved,
    Dead,
    Budget,
    Timeout,
}

struct Search<'a> {
    template: &'a Template,
    wordlist: &'a WordList,
    seed: u64,
    node_budget: u64,
    deadline: Option<Instant>,
    cells: Vec<Option<u8>>,
    placed: Vec<Option<u32>>,
    used: HashSet<&'a str>,
    salt: u64,
    attempts: u64,
    nodes: u64,
    attempt_nodes: u64,
    best_cells: Vec<Option<u8>>,
    best_placed: Vec<Option<u32>>,
    // (filled cells, placed slots) of the saved snapshot.
    best_score: (usize, usize),
}

impl<'a> Search<'a> {
    fn new(
        template: &'a Template,
        wordlist: &'a WordList,
        params: &FillParams,
        deadline: Option<Instant>,
    ) -> Self {
        let n = template.white.len();
        let slots = template.slots.len();
        Search {
            template,
            wordlist,
            seed: params.seed,
            node_budget: params.node_budget_per_attempt,
            deadline,
            cells: vec![None; n],
            placed: vec![None; slots],
            used: HashSet::new(),
            salt: 0,
            attempts: 0,
            nodes: 0,
            attempt_nodes: 0,
            best_cells: vec![None; n],
            best_placed: vec![None; slots],
            best_score: (0, 0),
        }
    }

    fn run(&mut self) -> Status {
        loop {
            if self.out_of_time() {
                return Status::Timeout;
            }
            self.attempts += 1;
            let salt = splitmix64(self.seed.wrapping_add(self.attempts.wrapping_mul(GOLDEN)));
            self.reset(salt);
            match self.dfs() {
                Step::Solved => {
                    self.save_snapshot();
                    return Status::Solved;
                }
                Step::Dead => return Status::Exhausted,
                Step::Timeout => return Status::Timeout,
                Step::Budget => {}
            }
        }
    }

    fn reset(&mut self, salt: u64) {
        self.cells.fill(None);
        self.placed.fill(None);
        self.used.clear();
        self.salt = salt;
        self.attempt_nodes = 0;
    }

    fn out_of_time(&self) -> bool {
        self.deadline.is_some_and(|d| Instant::now() >= d)
    }

    fn dfs(&mut self) -> Step {
        self.nodes += 1;
        self.attempt_nodes += 1;
        if self.attempt_nodes > self.node_budget {
            return Step::Budget;
        }
        if self.out_of_time() {
            return Step::Timeout;
        }

        // MRV: the open slot with the fewest candidates. Any open slot with none is a dead end.
        let mut pick: Option<(usize, usize)> = None;
        for si in 0..self.template.slots.len() {
            if self.placed[si].is_some() {
                continue;
            }
            let n = self.count(si);
            if n == 0 {
                return Step::Dead;
            }
            let better = match pick {
                Some((_, best)) => n < best,
                None => true,
            };
            if better {
                pick = Some((si, n));
            }
        }
        let Some((si, _)) = pick else {
            return Step::Solved;
        };

        let wordlist = self.wordlist;
        let mut candidates = self.candidates(si);
        candidates.sort_by_key(|&id| (Reverse(wordlist.word(id).score), self.tie(id)));
        for id in candidates {
            self.place(si, id);
            let step = if self.crossings_ok(si) {
                self.dfs()
            } else {
                Step::Dead
            };
            match step {
                Step::Dead => self.unplace(si),
                other => return other,
            }
        }
        Step::Dead
    }

    // Seeded tie-break key for a word id in the current attempt.
    fn tie(&self, id: u32) -> u64 {
        splitmix64(self.salt ^ u64::from(id))
    }

    // The shortest posting list matching the slot's fixed letters.
    fn source(&self, si: usize) -> &'a [u32] {
        let (t, wl) = (self.template, self.wordlist);
        let slot = &t.slots[si];
        let mut best = wl.by_length(slot.len);
        for (k, &cell) in slot.cells.iter().enumerate() {
            if let Some(letter) = self.cells[cell] {
                let list = wl.postings(slot.len, k, letter);
                if list.len() < best.len() {
                    best = list;
                }
            }
        }
        best
    }

    fn fits(&self, si: usize, id: u32) -> bool {
        let word = self.wordlist.word(id);
        let letters = word.text.as_bytes();
        let slot = &self.template.slots[si];
        let pattern_ok = slot.cells.iter().enumerate().all(|(k, &cell)| match self.cells[cell] {
            Some(letter) => letter == letters[k],
            None => true,
        });
        pattern_ok && !self.used.contains(word.text.as_str())
    }

    fn count(&self, si: usize) -> usize {
        self.source(si).iter().filter(|&&id| self.fits(si, id)).count()
    }

    fn candidates(&self, si: usize) -> Vec<u32> {
        self.source(si).iter().copied().filter(|&id| self.fits(si, id)).collect()
    }

    fn has_candidate(&self, si: usize) -> bool {
        self.source(si).iter().any(|&id| self.fits(si, id))
    }

    // Forward check: every open slot crossing `si` keeps at least one candidate.
    fn crossings_ok(&self, si: usize) -> bool {
        let t = self.template;
        let slot = &t.slots[si];
        let other = 1 - slot.dir.index();
        slot.cells.iter().all(|&cell| match t.cell_slots[cell][other] {
            Some(c) => self.placed[c].is_some() || self.has_candidate(c),
            None => true,
        })
    }

    fn place(&mut self, si: usize, id: u32) {
        let (t, wl) = (self.template, self.wordlist);
        let word = wl.word(id);
        for (k, &cell) in t.slots[si].cells.iter().enumerate() {
            self.cells[cell] = Some(word.text.as_bytes()[k]);
        }
        self.placed[si] = Some(id);
        self.used.insert(word.text.as_str());
        self.keep_best();
    }

    fn unplace(&mut self, si: usize) {
        let (t, wl) = (self.template, self.wordlist);
        let slot = &t.slots[si];
        if let Some(id) = self.placed[si].take() {
            self.used.remove(wl.word(id).text.as_str());
        }
        let other = 1 - slot.dir.index();
        for &cell in &slot.cells {
            let crossed = t.cell_slots[cell][other].is_some_and(|c| self.placed[c].is_some());
            if !crossed {
                self.cells[cell] = None;
            }
        }
    }

    fn keep_best(&mut self) {
        let filled = self.cells.iter().filter(|c| c.is_some()).count();
        let placed = self.placed.iter().filter(|p| p.is_some()).count();
        if (filled, placed) > self.best_score {
            self.save_snapshot();
        }
    }

    fn save_snapshot(&mut self) {
        let filled = self.cells.iter().filter(|c| c.is_some()).count();
        let placed = self.placed.iter().filter(|p| p.is_some()).count();
        self.best_score = (filled, placed);
        self.best_cells.clone_from(&self.cells);
        self.best_placed.clone_from(&self.placed);
    }

    fn result(&self, status: Status, elapsed: Duration) -> FillResult {
        let t = self.template;
        let grid: Vec<Vec<Option<char>>> = (0..t.rows)
            .map(|r| {
                (0..t.cols)
                    .map(|c| {
                        let i = r * t.cols + c;
                        if t.white[i] {
                            Some(self.best_cells[i].map_or('.', char::from))
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .collect();
        let entries = t
            .slots
            .iter()
            .zip(&self.best_placed)
            .filter_map(|(slot, placed)| {
                let word = self.wordlist.word((*placed)?);
                Some(Entry {
                    dir: slot.dir,
                    row: slot.start.0,
                    col: slot.start.1,
                    answer: word.text.clone(),
                    score: word.score,
                })
            })
            .collect();
        FillResult {
            status,
            grid,
            entries,
            attempts: self.attempts,
            nodes: self.nodes,
            elapsed,
        }
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(GOLDEN);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
