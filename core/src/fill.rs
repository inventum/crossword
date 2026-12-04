//! Fill: backtracking over slots with MRV, forward checking, and restarts.
//!
//! MRV ties go to the slot with more open crossings, then to a salt drawn for that
//! attempt, so a restart can leave the previous variable order. Score order of values
//! is unchanged: a higher score is always tried first.
//!
//! Each length has a bitset per `(position, letter)`. A slot keeps the AND of the
//! masks for letters already placed across it. The live candidate count is maintained,
//! so MRV does not rescan those bitsets.
//!
//! When a domain falls to `SUPPORT_LIMIT` words or fewer, letters it no longer
//! supports are removed from the unplaced slots that cross it. That revision
//! does not continue into those slots.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::template::Template;
use crate::wordlist::{WordList, MAX_LEN};

const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;
/// Recompute letter support only once a domain is this small. Larger domains keep
/// their previous support, which is a superset, so a missed letter is a missed prune.
const SUPPORT_LIMIT: usize = 1024;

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

/// Why one attempt stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptStop {
    Solved,
    Exhausted,
    Budget,
    Timeout,
}

/// Work done by one attempt. `best_filled` is the most slots placed at the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attempt {
    pub nodes: u64,
    pub dead_ends: u64,
    pub best_filled: usize,
    pub max_depth: u32,
    pub stop: AttemptStop,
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
    pub dir: crate::template::Dir,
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
    /// Domain wipeouts plus placements rejected by the crossing check.
    pub dead_ends: u64,
    pub max_depth: u32,
    pub attempts_log: Vec<Attempt>,
    /// Search time only. Bitset construction is `prep`, and it is outside the budget.
    pub elapsed: Duration,
    pub prep: Duration,
}

/// Fills a parsed template from a word list.
pub fn fill(template: &Template, wordlist: &WordList, params: &FillParams) -> FillResult {
    let prep_at = Instant::now();
    let index = Index::build(wordlist);
    let prep = prep_at.elapsed();
    let start = Instant::now();
    let deadline = start.checked_add(params.time_budget);
    let mut search = Search::new(template, wordlist, index, params, deadline);
    let status = if template.slots.is_empty() {
        Status::NoTemplate
    } else {
        search.run()
    };
    let mut result = search.result(status, start.elapsed());
    result.prep = prep;
    result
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
            dead_ends: 0,
            max_depth: 0,
            attempts_log: Vec::new(),
            elapsed: Duration::ZERO,
            prep: Duration::ZERO,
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
    index: Index,
    domains: Vec<Bits>,
    support: Vec<[u32; MAX_LEN]>,
    counts: Vec<usize>,
    used_bits: Vec<Bits>,
    slots_of_len: Vec<Vec<usize>>,
    /// Per slot cell: the crossing slot and this cell's position in that slot.
    cross: Vec<Vec<Option<(usize, usize)>>>,
    trail: Vec<Snap>,
    marks: Vec<usize>,
    spare: Vec<Vec<Vec<u64>>>,
    id_pool: Vec<Vec<u32>>,
    peer_buf: Vec<u32>,
    starts: Vec<(usize, [u32; MAX_LEN])>,
    q: Vec<usize>,
    queued: Vec<u32>,
    old_support: Vec<[u32; MAX_LEN]>,
    epoch: u32,
    seed: u64,
    node_budget: u64,
    deadline: Option<Instant>,
    cells: Vec<Option<u8>>,
    placed: Vec<Option<u32>>,
    placed_n: usize,
    filled: usize,
    salt: u64,
    attempts: u64,
    nodes: u64,
    attempt_nodes: u64,
    dead_ends: u64,
    attempt_dead_ends: u64,
    max_depth: u32,
    attempt_max_depth: u32,
    attempt_best_filled: usize,
    log: Vec<Attempt>,
    best_cells: Vec<Option<u8>>,
    best_placed: Vec<Option<u32>>,
    best_score: (usize, usize),
}

impl<'a> Search<'a> {
    fn new(
        template: &'a Template,
        wordlist: &'a WordList,
        index: Index,
        params: &FillParams,
        deadline: Option<Instant>,
    ) -> Self {
        let n = template.white.len();
        let slots = template.slots.len();
        let domains: Vec<Bits> = template
            .slots
            .iter()
            .map(|slot| {
                let all = &index.lens[slot.len].all;
                Bits {
                    w: all.w.clone(),
                    n: all.n,
                }
            })
            .collect();
        let support = template
            .slots
            .iter()
            .map(|slot| index.lens[slot.len].support)
            .collect();
        let counts = template
            .slots
            .iter()
            .map(|slot| index.lens[slot.len].all.n)
            .collect();
        let used_bits = index
            .lens
            .iter()
            .map(|len| Bits::zeros(len.all.n))
            .collect();
        let mut slots_of_len = vec![Vec::new(); MAX_LEN + 1];
        for (si, slot) in template.slots.iter().enumerate() {
            slots_of_len[slot.len].push(si);
        }
        let cross = build_cross(template);
        Search {
            template,
            wordlist,
            index,
            domains,
            support,
            counts,
            used_bits,
            slots_of_len,
            cross,
            trail: Vec::with_capacity(256),
            marks: Vec::with_capacity(64),
            spare: Vec::new(),
            id_pool: Vec::new(),
            peer_buf: Vec::new(),
            starts: Vec::with_capacity(MAX_LEN),
            q: Vec::with_capacity(64),
            queued: vec![0; slots],
            old_support: vec![[0; MAX_LEN]; slots],
            epoch: 1,
            seed: params.seed,
            node_budget: params.node_budget_per_attempt,
            deadline,
            cells: vec![None; n],
            placed: vec![None; slots],
            placed_n: 0,
            filled: 0,
            salt: 0,
            attempts: 0,
            nodes: 0,
            attempt_nodes: 0,
            dead_ends: 0,
            attempt_dead_ends: 0,
            max_depth: 0,
            attempt_max_depth: 0,
            attempt_best_filled: 0,
            log: Vec::new(),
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
            match self.dfs(0) {
                Step::Solved => {
                    self.save_snapshot();
                    self.record(AttemptStop::Solved);
                    return Status::Solved;
                }
                Step::Dead => {
                    self.record(AttemptStop::Exhausted);
                    return Status::Exhausted;
                }
                Step::Timeout => {
                    self.record(AttemptStop::Timeout);
                    return Status::Timeout;
                }
                Step::Budget => self.record(AttemptStop::Budget),
            }
        }
    }

    fn reset(&mut self, salt: u64) {
        while let Some(snap) = self.trail.pop() {
            self.recycle(snap.words);
        }
        self.marks.clear();
        self.cells.fill(None);
        self.placed.fill(None);
        self.placed_n = 0;
        self.filled = 0;
        self.salt = salt;
        self.attempt_nodes = 0;
        self.attempt_dead_ends = 0;
        self.attempt_max_depth = 0;
        self.attempt_best_filled = 0;
        for bits in &mut self.used_bits {
            bits.clear_all();
        }
        for si in 0..self.domains.len() {
            let len = self.template.slots[si].len;
            let src = &self.index.lens[len].all;
            self.domains[si].w.copy_from_slice(&src.w);
            self.domains[si].n = src.n;
            self.counts[si] = src.n;
            self.support[si] = self.index.lens[len].support;
        }
    }

    fn record(&mut self, stop: AttemptStop) {
        self.log.push(Attempt {
            nodes: self.attempt_nodes,
            dead_ends: self.attempt_dead_ends,
            best_filled: self.attempt_best_filled,
            max_depth: self.attempt_max_depth,
            stop,
        });
    }

    fn note_dead(&mut self) {
        self.dead_ends += 1;
        self.attempt_dead_ends += 1;
    }

    fn out_of_time(&self) -> bool {
        self.deadline.is_some_and(|d| Instant::now() >= d)
    }

    fn dfs(&mut self, depth: u32) -> Step {
        self.nodes += 1;
        self.attempt_nodes += 1;
        if depth > self.max_depth {
            self.max_depth = depth;
        }
        if depth > self.attempt_max_depth {
            self.attempt_max_depth = depth;
        }
        if self.attempt_nodes > self.node_budget {
            return Step::Budget;
        }
        if self.out_of_time() {
            return Step::Timeout;
        }

        // MRV, then more open crossings, then this attempt's salt.
        // Any open slot with no candidate is a dead end.
        let mut pick: Option<Pick> = None;
        for si in 0..self.template.slots.len() {
            if self.placed[si].is_some() {
                continue;
            }
            let n = self.counts[si];
            debug_assert_eq!(n, self.recount(si), "stale candidate count for slot {si}");
            if n == 0 {
                self.note_dead();
                return Step::Dead;
            }
            let replace = match pick {
                None => true,
                Some(best) if n < best.n => true,
                Some(best) if n > best.n => false,
                Some(best) => {
                    let deg = self.open_degree(si);
                    let tie = self.slot_tie(si);
                    deg > best.deg || (deg == best.deg && tie < best.tie)
                }
            };
            if replace {
                pick = Some(Pick {
                    si,
                    n,
                    deg: self.open_degree(si),
                    tie: self.slot_tie(si),
                });
            }
        }
        let Some(Pick { si, .. }) = pick else {
            return Step::Solved;
        };

        let mut candidates = self.take_ids();
        self.collect(si, &mut candidates);
        if candidates.is_empty() {
            self.give_ids(candidates);
            self.note_dead();
            return Step::Dead;
        }
        self.order_candidates(&mut candidates);
        let step = self.try_candidates(si, &candidates, depth);
        self.give_ids(candidates);
        step
    }

    fn try_candidates(&mut self, si: usize, candidates: &[u32], depth: u32) -> Step {
        for &id in candidates {
            let ok = self.place(si, id);
            let step = if ok && self.crossings_ok(si) {
                self.dfs(depth + 1)
            } else {
                self.note_dead();
                Step::Dead
            };
            match step {
                Step::Dead => self.unplace(si),
                other => return other,
            }
        }
        Step::Dead
    }

    fn open_degree(&self, si: usize) -> usize {
        self.cross[si]
            .iter()
            .filter(|c| c.is_some_and(|(d, _)| self.placed[d].is_none()))
            .count()
    }

    fn slot_tie(&self, si: usize) -> u64 {
        splitmix64(self.salt.wrapping_add((si as u64) << 1 | 1))
    }

    fn order_candidates(&self, cands: &mut [u32]) {
        let salt = self.salt;
        let words = self.wordlist;
        cands.sort_unstable_by(|&a, &b| {
            let sa = words.word(a).score;
            let sb = words.word(b).score;
            sb.cmp(&sa)
                .then_with(|| splitmix64(salt ^ u64::from(a)).cmp(&splitmix64(salt ^ u64::from(b))))
                .then_with(|| a.cmp(&b))
        });
    }

    fn collect(&self, si: usize, out: &mut Vec<u32>) {
        out.clear();
        let len = self.template.slots[si].len;
        let ids = &self.index.lens[len].ids;
        self.domains[si].for_each_except(&self.used_bits[len], |rank| {
            out.push(ids[rank]);
        });
    }

    fn crossings_ok(&self, si: usize) -> bool {
        self.cross[si].iter().all(|c| match c {
            Some((d, _)) => self.placed[*d].is_some() || self.counts[*d] > 0,
            None => true,
        })
    }

    /// Places `id` and propagates. Returns false when a crossing domain is empty.
    fn place(&mut self, si: usize, id: u32) -> bool {
        let wlen = self.template.slots[si].len;
        let mut letters = [0u8; MAX_LEN];
        letters[..wlen].copy_from_slice(self.wordlist.word(id).text.as_bytes());

        self.marks.push(self.trail.len());
        let len = self.load_peers(id);
        let npeers = self.peer_buf.len();
        for i in 0..npeers {
            self.set_used(len, self.peer_buf[i] as usize, true);
        }

        let mut fresh = [false; MAX_LEN];
        let mut fresh_n = 0usize;
        for k in 0..wlen {
            let cell = self.template.slots[si].cells[k];
            if self.cells[cell].is_none() {
                fresh[k] = true;
                fresh_n += 1;
            }
            self.cells[cell] = Some(letters[k]);
        }
        self.placed[si] = Some(id);
        self.placed_n += 1;
        self.filled += fresh_n;

        self.starts.clear();
        let mut ok = true;
        for k in 0..wlen {
            if !fresh[k] {
                continue;
            }
            let Some((other, pos)) = self.cross[si][k] else {
                continue;
            };
            let old = self.and_mask(other, pos, letters[k]);
            if self.counts[other] == 0 {
                ok = false;
                break;
            }
            self.starts.push((other, old));
        }
        if ok {
            ok = self.propagate();
        }
        self.keep_best();
        ok
    }

    fn load_peers(&mut self, id: u32) -> usize {
        let (len, rank) = self.index.rank[id as usize];
        let rank = rank as usize;
        let start = self.index.lens[len].group_start[rank] as usize;
        let end = start + self.index.lens[len].group_len[rank] as usize;
        self.peer_buf.clear();
        self.peer_buf
            .extend_from_slice(&self.index.lens[len].group_ranks[start..end]);
        len
    }

    fn set_used(&mut self, len: usize, rank: usize, on: bool) {
        if self.used_bits[len].get(rank) == on {
            return;
        }
        if on {
            self.used_bits[len].set(rank);
        } else {
            self.used_bits[len].clear(rank);
        }
        let nslots = self.slots_of_len[len].len();
        for i in 0..nslots {
            let si = self.slots_of_len[len][i];
            if self.domains[si].get(rank) {
                if on {
                    debug_assert!(self.counts[si] > 0);
                    self.counts[si] -= 1;
                } else {
                    self.counts[si] += 1;
                }
            }
        }
    }

    /// Saves the current domain once per slot per placement. Later edits are in place.
    fn ensure_snap(&mut self, si: usize) {
        let mark = *self.marks.last().expect("place mark");
        if self.trail[mark..].iter().any(|snap| snap.si == si) {
            return;
        }
        let nwords = self.domains[si].w.len();
        let mut saved = self.take_words(nwords);
        saved.copy_from_slice(&self.domains[si].w);
        self.trail.push(Snap {
            si,
            words: saved,
            support: self.support[si],
            count: self.counts[si],
        });
    }

    /// ANDs the letter mask into `si` and trails the previous domain.
    fn and_mask(&mut self, si: usize, pos: usize, letter: u8) -> [u32; MAX_LEN] {
        let old_support = self.support[si];
        let len = self.template.slots[si].len;
        let li = usize::from(letter - b'A');
        self.ensure_snap(si);
        let nwords = self.domains[si].w.len();
        let mut count = 0usize;
        {
            let mask = &self.index.lens[len].masks[pos][li].w;
            let used = &self.used_bits[len].w;
            let dst = &mut self.domains[si].w;
            for i in 0..nwords {
                let x = dst[i] & mask[i];
                dst[i] = x;
                count += (x & !used[i]).count_ones() as usize;
            }
        }
        self.counts[si] = count;
        debug_assert_eq!(count, self.recount(si));
        old_support
    }

    fn propagate(&mut self) -> bool {
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.queued.fill(0);
            self.epoch = 1;
        }
        self.q.clear();
        for i in 0..self.starts.len() {
            self.enqueue(self.starts[i].0, self.starts[i].1);
        }
        while let Some(si) = self.q.pop() {
            self.queued[si] = 0;
            if self.placed[si].is_some() {
                continue;
            }
            let n = self.counts[si];
            if n == 0 {
                return false;
            }
            if n > SUPPORT_LIMIT {
                continue;
            }
            let old = self.old_support[si];
            let new = self.letter_support(si);
            self.support[si] = new;
            let len = self.template.slots[si].len;
            let mut edits = [(0usize, 0usize, 0u32); MAX_LEN];
            let mut ne = 0usize;
            for p in 0..len {
                let lost = old[p] & !new[p];
                if lost == 0 {
                    continue;
                }
                let Some((d, pos)) = self.cross[si][p] else {
                    continue;
                };
                if self.placed[d].is_some() {
                    continue;
                }
                edits[ne] = (d, pos, lost);
                ne += 1;
            }
            for i in 0..ne {
                let (d, pos, lost) = edits[i];
                // Superset support can only cause an extra scan. An exact zero skips it.
                if self.support[d][pos] & lost == 0 {
                    continue;
                }
                if !self.drop_letters(d, pos, lost) {
                    return false;
                }
            }
        }
        true
    }

    fn enqueue(&mut self, si: usize, old: [u32; MAX_LEN]) {
        if self.queued[si] == self.epoch {
            return;
        }
        self.queued[si] = self.epoch;
        self.old_support[si] = old;
        self.q.push(si);
    }

    /// Drops every word in `si` that has a `lost` letter at `pos`.
    fn drop_letters(&mut self, si: usize, pos: usize, lost: u32) -> bool {
        if lost == 0 {
            return self.counts[si] > 0;
        }
        let len = self.template.slots[si].len;
        let mut which = [0usize; 26];
        let mut nwhich = 0usize;
        for li in 0..26 {
            if lost & (1u32 << li) != 0 {
                which[nwhich] = li;
                nwhich += 1;
            }
        }
        self.ensure_snap(si);
        let nwords = self.domains[si].w.len();
        for i in 0..nwhich {
            let li = which[i];
            let mask = &self.index.lens[len].masks[pos][li].w;
            let dst = &mut self.domains[si].w;
            for (a, b) in dst.iter_mut().zip(mask) {
                *a &= !*b;
            }
        }
        let mut count = 0usize;
        {
            let used = &self.used_bits[len].w;
            let dst = &self.domains[si].w;
            for i in 0..nwords {
                count += (dst[i] & !used[i]).count_ones() as usize;
            }
        }
        self.counts[si] = count;
        debug_assert_eq!(count, self.recount(si));
        count > 0
    }

    fn letter_support(&self, si: usize) -> [u32; MAX_LEN] {
        let len = self.template.slots[si].len;
        let glyphs = &self.index.lens[len].glyphs;
        let mut support = [0u32; MAX_LEN];
        self.domains[si].for_each_except(&self.used_bits[len], |rank| {
            let row = rank * len;
            for p in 0..len {
                support[p] |= 1u32 << glyphs[row + p];
            }
        });
        support
    }

    fn recount(&self, si: usize) -> usize {
        let len = self.template.slots[si].len;
        self.domains[si].popcount_except(&self.used_bits[len])
    }

    fn unplace(&mut self, si: usize) {
        let mark = self.marks.pop().expect("place mark");
        while self.trail.len() > mark {
            let snap = self.trail.pop().expect("domain trail");
            let discarded = std::mem::replace(&mut self.domains[snap.si].w, snap.words);
            self.recycle(discarded);
            self.support[snap.si] = snap.support;
            self.counts[snap.si] = snap.count;
        }
        if let Some(id) = self.placed[si].take() {
            let len = self.load_peers(id);
            let npeers = self.peer_buf.len();
            for i in 0..npeers {
                self.set_used(len, self.peer_buf[i] as usize, false);
            }
            self.placed_n -= 1;
        }
        let ncells = self.template.slots[si].cells.len();
        for k in 0..ncells {
            let cell = self.template.slots[si].cells[k];
            let other = 1 - self.template.slots[si].dir.index();
            let crossed =
                self.template.cell_slots[cell][other].is_some_and(|c| self.placed[c].is_some());
            if !crossed && self.cells[cell].take().is_some() {
                self.filled -= 1;
            }
        }
    }

    fn keep_best(&mut self) {
        if self.placed_n > self.attempt_best_filled {
            self.attempt_best_filled = self.placed_n;
        }
        if (self.filled, self.placed_n) > self.best_score {
            self.save_snapshot();
        }
    }

    fn save_snapshot(&mut self) {
        self.best_score = (self.filled, self.placed_n);
        self.best_cells.clone_from(&self.cells);
        self.best_placed.clone_from(&self.placed);
    }

    fn take_words(&mut self, nwords: usize) -> Vec<u64> {
        if self.spare.len() <= nwords {
            self.spare.resize(nwords + 1, Vec::new());
        }
        self.spare[nwords].pop().unwrap_or_else(|| vec![0; nwords])
    }

    fn recycle(&mut self, w: Vec<u64>) {
        let n = w.len();
        if self.spare.len() <= n {
            self.spare.resize(n + 1, Vec::new());
        }
        self.spare[n].push(w);
    }

    fn take_ids(&mut self) -> Vec<u32> {
        self.id_pool.pop().unwrap_or_default()
    }

    fn give_ids(&mut self, mut ids: Vec<u32>) {
        ids.clear();
        self.id_pool.push(ids);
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
            dead_ends: self.dead_ends,
            max_depth: self.max_depth,
            attempts_log: self.log.clone(),
            elapsed,
            prep: Duration::ZERO,
        }
    }
}

#[derive(Clone, Copy)]
struct Pick {
    si: usize,
    n: usize,
    deg: usize,
    tie: u64,
}

struct Index {
    lens: Vec<LenData>,
    /// Word id → `(length, rank)` with rank in score order for that length.
    rank: Vec<(usize, u32)>,
}

struct Snap {
    si: usize,
    words: Vec<u64>,
    support: [u32; MAX_LEN],
    count: usize,
}

struct LenData {
    ids: Vec<u32>,
    /// `masks[pos][letter - A]`.
    masks: Vec<Vec<Bits>>,
    all: Bits,
    /// Letters that occur at each position in the full length list.
    support: [u32; MAX_LEN],
    /// `glyphs[rank * len + pos]` is the letter index `0..26`.
    glyphs: Vec<u8>,
    /// Identical strings share one group so placing one blocks the rest.
    group_start: Vec<u32>,
    group_len: Vec<u32>,
    group_ranks: Vec<u32>,
}

impl Index {
    fn build(wordlist: &WordList) -> Index {
        let mut rank = vec![(0usize, 0u32); wordlist.words().len()];
        let mut lens = Vec::with_capacity(MAX_LEN + 1);
        for len in 0..=MAX_LEN {
            let ids = wordlist.by_length(len).to_vec();
            let n = ids.len();
            let mut masks: Vec<Vec<Bits>> = Vec::new();
            let mut support = [0u32; MAX_LEN];
            let mut glyphs = Vec::new();
            if n > 0 && len > 0 {
                masks = (0..len)
                    .map(|_| (0..26).map(|_| Bits::zeros(n)).collect())
                    .collect();
                glyphs = vec![0u8; n * len];
                for (r, &id) in ids.iter().enumerate() {
                    rank[id as usize] = (len, r as u32);
                    let bytes = wordlist.word(id).text.as_bytes();
                    for (pos, &letter) in bytes.iter().enumerate() {
                        let li = usize::from(letter - b'A');
                        masks[pos][li].set(r);
                        support[pos] |= 1u32 << li;
                        glyphs[r * len + pos] = li as u8;
                    }
                }
            }
            let (group_start, group_len, group_ranks) = groups(wordlist, &ids);
            lens.push(LenData {
                ids,
                masks,
                all: Bits::ones(n),
                support,
                glyphs,
                group_start,
                group_len,
                group_ranks,
            });
        }
        Index { lens, rank }
    }
}

fn groups(wordlist: &WordList, ids: &[u32]) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
    let n = ids.len();
    let mut start = vec![0u32; n];
    let mut glen = vec![0u32; n];
    let mut ranks = Vec::with_capacity(n);
    if n == 0 {
        return (start, glen, ranks);
    }
    let mut map: HashMap<&str, Vec<u32>> = HashMap::new();
    for (rank, &id) in ids.iter().enumerate() {
        map.entry(wordlist.word(id).text.as_str())
            .or_default()
            .push(rank as u32);
    }
    for group in map.into_values() {
        let at = ranks.len() as u32;
        let len = group.len() as u32;
        for rank in group {
            start[rank as usize] = at;
            glen[rank as usize] = len;
            ranks.push(rank);
        }
    }
    (start, glen, ranks)
}

fn build_cross(template: &Template) -> Vec<Vec<Option<(usize, usize)>>> {
    template
        .slots
        .iter()
        .map(|slot| {
            let other = 1 - slot.dir.index();
            slot.cells
                .iter()
                .map(|&cell| {
                    let d = template.cell_slots[cell][other]?;
                    let pos = template.slots[d].cells.iter().position(|&c| c == cell)?;
                    Some((d, pos))
                })
                .collect()
        })
        .collect()
}

#[derive(Clone)]
struct Bits {
    w: Vec<u64>,
    n: usize,
}

impl Bits {
    fn zeros(n: usize) -> Bits {
        Bits {
            w: vec![0; n.div_ceil(64)],
            n,
        }
    }

    fn ones(n: usize) -> Bits {
        let mut bits = Bits::zeros(n);
        let full = n / 64;
        for word in bits.w.iter_mut().take(full) {
            *word = u64::MAX;
        }
        if n % 64 != 0 {
            bits.w[full] = (1u64 << (n % 64)) - 1;
        }
        bits
    }

    fn get(&self, i: usize) -> bool {
        (self.w[i / 64] & (1u64 << (i % 64))) != 0
    }

    fn set(&mut self, i: usize) {
        self.w[i / 64] |= 1u64 << (i % 64);
    }

    fn clear(&mut self, i: usize) {
        self.w[i / 64] &= !(1u64 << (i % 64));
    }

    fn clear_all(&mut self) {
        for word in &mut self.w {
            *word = 0;
        }
    }

    fn popcount_except(&self, used: &Bits) -> usize {
        self.w
            .iter()
            .zip(&used.w)
            .map(|(&a, &u)| (a & !u).count_ones() as usize)
            .sum()
    }

    fn for_each_except(&self, used: &Bits, mut f: impl FnMut(usize)) {
        for (i, (&a, &u)) in self.w.iter().zip(&used.w).enumerate() {
            let mut x = a & !u;
            while x != 0 {
                let bit = x.trailing_zeros() as usize;
                f(i * 64 + bit);
                x &= x - 1;
            }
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
