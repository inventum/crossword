use xword_core::template::render_text;
use xword_core::template_gen::{screen, Reject, Stop};
use xword_core::{generate_template, GenError, GenParams, Template};

fn fixture(name: &str) -> String {
    let path = format!("{}/../data/fixtures/fill_poc/{}", env!("CARGO_MANIFEST_DIR"), name);
    std::fs::read_to_string(path).unwrap()
}

// White-cell mask with the given black cells (row, col).
fn mask(rows: usize, cols: usize, black: &[(usize, usize)]) -> Vec<bool> {
    let mut white = vec![true; rows * cols];
    for &(r, c) in black {
        white[r * cols + c] = false;
    }
    white
}

fn generate_with(rows: usize, cols: usize, params: &GenParams, seed: u64) -> Template {
    match generate_template(rows, cols, params, seed) {
        Ok(g) => g.template,
        Err(e) => panic!("{rows}x{cols} seed {seed}: {e}"),
    }
}

#[test]
fn generated_templates_pass_validator_and_filters() {
    for (rows, cols) in [(5, 5), (7, 7)] {
        let params = GenParams::for_size(rows, cols);
        for seed in 1..=3 {
            let g = generate_template(rows, cols, &params, seed).unwrap();
            let t = &g.template;
            assert_eq!((t.rows, t.cols), (rows, cols));
            assert!(Template::parse(&render_text(rows, cols, &t.white)).is_ok());
            let black = t.white.iter().filter(|&&w| !w).count();
            assert!((params.black_min..=params.black_max).contains(&black), "black {black}");
            assert!(screen(rows, cols, &t.white, &params).is_ok());
        }
    }
}

#[test]
fn backtracker_output_passes_validator() {
    for (rows, cols) in [(5, 5), (7, 7), (15, 15)] {
        let params = GenParams::for_size(rows, cols);
        for seed in 1..=3 {
            let t = generate_with(rows, cols, &params, seed);
            assert!(Template::parse(&render_text(rows, cols, &t.white)).is_ok(), "{rows}x{cols} seed {seed}");
            assert!(screen(rows, cols, &t.white, &params).is_ok(), "{rows}x{cols} seed {seed}");
        }
    }
}

#[test]
fn same_seed_gives_same_template() {
    for (rows, cols) in [(5, 5), (7, 7), (15, 15)] {
        let params = GenParams::for_size(rows, cols);
        let a = generate_template(rows, cols, &params, 42).unwrap();
        let b = generate_template(rows, cols, &params, 42).unwrap();
        assert_eq!(a.template.white, b.template.white);
        assert_eq!(a.attempts, b.attempts);
        assert_eq!(a.backtracks, b.backtracks);
    }
}

#[test]
fn no_two_by_two_black_block_in_output() {
    for (rows, cols) in [(5, 5), (7, 7), (15, 15)] {
        let params = GenParams::for_size(rows, cols);
        for seed in 1..=3 {
            let t = generate_with(rows, cols, &params, seed);
            for r in 0..rows - 1 {
                for c in 0..cols - 1 {
                    let i = r * cols + c;
                    let all_black = [i, i + 1, i + cols, i + cols + 1].iter().all(|&k| !t.white[k]);
                    assert!(!all_black, "2x2 black block at ({r},{c}) in {rows}x{cols} seed {seed}");
                }
            }
        }
    }
}

#[test]
fn white_runs_are_at_least_three_in_both_directions() {
    for (rows, cols) in [(5, 5), (7, 7), (15, 15)] {
        let params = GenParams::for_size(rows, cols);
        for seed in 1..=3 {
            let t = generate_with(rows, cols, &params, seed);
            assert!(t.slots.iter().all(|s| s.len >= 3), "{rows}x{cols} seed {seed}: short slot");
            for i in (0..rows * cols).filter(|&i| t.white[i]) {
                assert!(
                    t.cell_slots[i][0].is_some() && t.cell_slots[i][1].is_some(),
                    "{rows}x{cols} seed {seed}: white cell {i} misses an across or down entry"
                );
            }
        }
    }
}

#[test]
fn black_count_is_within_window_for_output() {
    for (rows, cols) in [(5, 5), (7, 7), (15, 15)] {
        let params = GenParams::for_size(rows, cols);
        for seed in 1..=3 {
            let t = generate_with(rows, cols, &params, seed);
            let black = t.white.iter().filter(|&&w| !w).count();
            assert!(
                (params.black_min..=params.black_max).contains(&black),
                "{rows}x{cols} seed {seed}: black {black}"
            );
        }
    }
}

#[test]
fn ten_by_ten_seeds_have_exactly_twenty_black_squares() {
    let params = GenParams::for_size(10, 10);
    for seed in 1..=5 {
        let t = generate_with(10, 10, &params, seed);
        let black = t.white.iter().filter(|&&w| !w).count();
        assert_eq!(black, 20, "10x10 seed {seed}");
    }
}

#[test]
fn three_letter_count_is_within_cap_at_15x15() {
    for cap in [10, 16, 20] {
        let params = GenParams { max_three_letter: cap, ..GenParams::for_size(15, 15) };
        for seed in 1..=2 {
            let t = generate_with(15, 15, &params, seed);
            let threes = t.slots.iter().filter(|s| s.len == 3).count();
            assert!(threes <= cap, "cap {cap} seed {seed}: {threes} three-letter entries");
        }
    }
}

#[test]
fn output_is_one_connected_region() {
    for (rows, cols) in [(5, 5), (7, 7), (15, 15)] {
        let params = GenParams::for_size(rows, cols);
        for seed in 1..=3 {
            let t = generate_with(rows, cols, &params, seed);
            let start = t.white.iter().position(|&w| w).unwrap();
            let mut seen = vec![false; rows * cols];
            let mut stack = vec![start];
            seen[start] = true;
            let mut reached = 0;
            while let Some(i) = stack.pop() {
                reached += 1;
                let (r, c) = (i / cols, i % cols);
                let mut next = Vec::new();
                if r > 0 {
                    next.push(i - cols);
                }
                if r + 1 < rows {
                    next.push(i + cols);
                }
                if c > 0 {
                    next.push(i - 1);
                }
                if c + 1 < cols {
                    next.push(i + 1);
                }
                for n in next {
                    if t.white[n] && !seen[n] {
                        seen[n] = true;
                        stack.push(n);
                    }
                }
            }
            let white = t.white.iter().filter(|&&w| w).count();
            assert_eq!(reached, white, "{rows}x{cols} seed {seed}: white cells not connected");
        }
    }
}

#[test]
fn two_by_two_black_block_is_rejected() {
    let params = GenParams::for_size(7, 7);
    // 8 black cells (inside the 7x7 window), with 2x2 blocks at both opposite corners.
    let black = [(0, 0), (0, 1), (1, 0), (1, 1), (6, 6), (6, 5), (5, 6), (5, 5)];
    let white = mask(7, 7, &black);
    assert_eq!(screen(7, 7, &white, &params).unwrap_err(), Reject::TwoByTwo);
}

#[test]
fn black_window_is_enforced() {
    // 5 black cells, symmetric, below the 7x7 window (6..=20).
    let white = mask(7, 7, &[(0, 0), (6, 6), (0, 1), (6, 5), (3, 3)]);
    let params = GenParams::for_size(7, 7);
    assert_eq!(screen(7, 7, &white, &params).unwrap_err(), Reject::BlackCount { black: 5 });
    // Same 5 black cells, above a custom window of 0..=4.
    let narrow = GenParams { black_min: 0, black_max: 4, ..params };
    assert_eq!(screen(7, 7, &white, &narrow).unwrap_err(), Reject::BlackCount { black: 5 });
    // An empty 15x15 grid is below the 36..=40 window.
    let all_white = vec![true; 225];
    let p15 = GenParams::for_size(15, 15);
    assert_eq!(screen(15, 15, &all_white, &p15).unwrap_err(), Reject::BlackCount { black: 0 });
}

#[test]
fn three_letter_cap_is_enforced() {
    // t5 has four 3-letter entries: two across (rows 0 and 4), two down (columns 0 and 4).
    let t5 = Template::parse(&fixture("t5.txt")).unwrap();
    let params = GenParams::for_size(5, 5);
    assert!(screen(5, 5, &t5.white, &params).is_ok());
    let capped = GenParams { max_three_letter: 3, ..params };
    assert_eq!(screen(5, 5, &t5.white, &capped).unwrap_err(), Reject::ThreeLetters { count: 4 });
}

#[test]
fn five_and_seven_generate_within_budget() {
    for (rows, cols) in [(5, 5), (7, 7)] {
        let params = GenParams::for_size(rows, cols);
        if let Err(e) = generate_template(rows, cols, &params, 1) {
            panic!("{rows}x{cols}: {e}");
        }
    }
}

#[test]
fn zero_attempts_stops_at_attempt_limit() {
    let params = GenParams { max_attempts: 0, ..GenParams::for_size(5, 5) };
    match generate_template(5, 5, &params, 1) {
        Err(GenError::Exhausted { stop, attempts, .. }) => {
            assert_eq!(stop, Stop::Attempts);
            assert_eq!(attempts, 0);
        }
        other => panic!("expected Exhausted, got {other:?}"),
    }
}

#[test]
fn zero_time_budget_stops_at_time_limit() {
    let params = GenParams { time_budget: std::time::Duration::ZERO, ..GenParams::for_size(5, 5) };
    match generate_template(5, 5, &params, 1) {
        Err(GenError::Exhausted { stop, attempts, .. }) => {
            assert_eq!(stop, Stop::Time);
            assert_eq!(attempts, 0);
        }
        other => panic!("expected Exhausted, got {other:?}"),
    }
}

#[test]
fn impossible_window_gives_up_after_attempt_limit() {
    // A single black cell can only be the centre of a 5x5, which always leaves a run of 2.
    let params = GenParams {
        black_min: 1,
        black_max: 1,
        max_attempts: 200,
        ..GenParams::for_size(5, 5)
    };
    match generate_template(5, 5, &params, 9) {
        Err(GenError::Exhausted { stop, attempts, backtracks, .. }) => {
            assert_eq!(stop, Stop::Attempts);
            assert_eq!(attempts, 200);
            assert!(backtracks > 0);
        }
        other => panic!("expected Exhausted, got {other:?}"),
    }
}

#[test]
fn bad_size_and_window_are_typed_errors() {
    let params = GenParams::for_size(5, 5);
    assert_eq!(
        generate_template(2, 5, &params, 1).unwrap_err(),
        GenError::TooSmall { rows: 2, cols: 5 }
    );
    let inverted = GenParams { black_min: 5, black_max: 3, ..params };
    assert!(matches!(
        generate_template(5, 5, &inverted, 1),
        Err(GenError::BadWindow { black_min: 5, black_max: 3, cells: 25 })
    ));
}
