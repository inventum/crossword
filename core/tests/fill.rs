use std::collections::HashSet;
use std::time::Duration;

use xword_core::{
    fill, fill_text, AttemptStop, Dir, FillParams, FillResult, Status, Template, WordList,
};

fn fixture(name: &str) -> String {
    let path = format!("{}/../data/fixtures/fill_poc/{}", env!("CARGO_MANIFEST_DIR"), name);
    std::fs::read_to_string(path).unwrap()
}

fn params(seed: u64, time_budget: Duration) -> FillParams {
    FillParams { seed, time_budget, node_budget_per_attempt: 20_000 }
}

// Checks that every entry's letters appear in the grid at its cells.
fn entries_match_grid(result: &FillResult) {
    for e in &result.entries {
        for (k, ch) in e.answer.chars().enumerate() {
            let (r, c) = match e.dir {
                Dir::Across => (e.row, e.col + k),
                Dir::Down => (e.row + k, e.col),
            };
            assert_eq!(result.grid[r][c], Some(ch), "entry {} at ({r},{c})", e.answer);
        }
    }
}

#[test]
fn t5_solves_from_small_list() {
    let wl = WordList::parse(&fixture("words_small.csv"));
    let tpl = Template::parse(&fixture("t5.txt")).unwrap();
    let r = fill(&tpl, &wl, &params(1, Duration::from_secs(10)));
    assert_eq!(r.status, Status::Solved);
    assert_eq!(r.entries.len(), tpl.slots.len());
    for e in &r.entries {
        assert!(wl.words().iter().any(|w| w.text == e.answer), "{} not in list", e.answer);
    }
    let answers: HashSet<&str> = r.entries.iter().map(|e| e.answer.as_str()).collect();
    assert_eq!(answers.len(), r.entries.len(), "duplicate answers");
    assert!(r.grid.iter().flatten().all(|c| c != &Some('.')), "open cell left empty");
    entries_match_grid(&r);
}

#[test]
fn same_seed_gives_same_grid() {
    let wl = WordList::parse(&fixture("words_small.csv"));
    let tpl = Template::parse(&fixture("t7.txt")).unwrap();
    let a = fill(&tpl, &wl, &params(3, Duration::from_secs(10)));
    let b = fill(&tpl, &wl, &params(3, Duration::from_secs(10)));
    assert_eq!(a.status, Status::Solved);
    assert_eq!(a.grid, b.grid);
    assert_eq!(a.entries, b.entries);
}

#[test]
fn no_candidates_for_a_slot_is_exhausted_not_a_panic() {
    let wl = WordList::parse("CRANE;50\nSLATE;40\nTRACE;30\n");
    let tpl = Template::parse(&fixture("t5.txt")).unwrap();
    let r = fill(&tpl, &wl, &params(1, Duration::from_secs(10)));
    assert_eq!(r.status, Status::Exhausted);
    assert_eq!(r.grid.len(), tpl.rows);
    assert!(r.dead_ends > 0, "a slot with no candidate is a dead end");
    assert_eq!(r.attempts_log.len(), 1);
    assert_eq!(r.attempts_log[0].stop, AttemptStop::Exhausted);
}

#[test]
fn zero_time_budget_times_out_with_grid_shape() {
    let wl = WordList::parse(&fixture("words_small.csv"));
    let tpl = Template::parse(&fixture("t5.txt")).unwrap();
    let r = fill(&tpl, &wl, &params(1, Duration::ZERO));
    assert_eq!(r.status, Status::Timeout);
    assert_eq!(r.grid.len(), tpl.rows);
    assert!(r.grid.iter().all(|row| row.len() == tpl.cols));
    assert_eq!(r.grid[0][0], None, "corner is black");
    assert_eq!(r.grid[0][1], Some('.'), "open cell is empty");
}

#[test]
fn invalid_template_text_is_no_template() {
    let wl = WordList::parse(&fixture("words_small.csv"));
    let r = fill_text("..\n...\n", &wl, &params(1, Duration::from_secs(1)));
    assert_eq!(r.status, Status::NoTemplate);
}
