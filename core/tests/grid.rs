use xword_core::grid::{self, NumberedEntry};
use xword_core::puzzle::Puzzle;
use xword_core::puzzle_file::{from_json_str, to_puzzle};
use xword_core::template::{render_text, Dir, Template};
use xword_core::{generate_template, GenParams};

fn fixture(rel: &str) -> String {
    let path = format!("{}/../data/fixtures/{rel}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"))
}

fn load_puzzle(rel: &str) -> Puzzle {
    let file = from_json_str(&fixture(rel)).unwrap_or_else(|err| panic!("parse {rel}: {err}"));
    to_puzzle(&file).unwrap_or_else(|outcome| panic!("load {rel}: {outcome:?}"))
}

fn entry_view(entries: &[NumberedEntry]) -> Vec<(u16, usize, usize, usize, &str)> {
    entries
        .iter()
        .map(|entry| {
            (
                entry.number,
                entry.row,
                entry.col,
                entry.len,
                entry.answer.as_str(),
            )
        })
        .collect()
}

fn starts(entries: &[NumberedEntry], row: usize, col: usize) -> bool {
    entries
        .iter()
        .any(|entry| entry.row == row && entry.col == col)
}

#[test]
fn three_by_three_numbering_matches_the_spec() {
    let puzzle = load_puzzle("puzzles/3x3.json");
    assert_eq!(
        grid::numbers(&puzzle),
        vec![
            Some(1),
            Some(2),
            Some(3),
            Some(4),
            None,
            None,
            Some(5),
            None,
            None,
        ]
    );
    let across = grid::across_entries(&puzzle);
    let down = grid::down_entries(&puzzle);
    assert_eq!(
        entry_view(&across),
        vec![
            (1, 0, 0, 3, "BAD"),
            (4, 1, 0, 3, "ARE"),
            (5, 2, 0, 3, "DEN"),
        ]
    );
    assert_eq!(
        entry_view(&down),
        vec![
            (1, 0, 0, 3, "BAD"),
            (2, 0, 1, 3, "ARE"),
            (3, 0, 2, 3, "DEN"),
        ]
    );
    assert!(starts(&across, 0, 0) && starts(&down, 0, 0));
    assert!(!starts(&across, 0, 1) && starts(&down, 0, 1));
    assert!(!starts(&across, 0, 2) && starts(&down, 0, 2));
    assert!(starts(&across, 1, 0) && !starts(&down, 1, 0));
    assert!(starts(&across, 2, 0) && !starts(&down, 2, 0));
    let numbered = grid::numbers(&puzzle)
        .iter()
        .filter(|cell| cell.is_some())
        .count();
    assert_eq!(numbered, 5);
}

/// Patterns from `generate_template` with seed 1 and `GenParams::for_size`.
const PATTERN_SEED: u64 = 1;

const NUMBERS_5: &str = "\
1 2 3 4 .
5 . . . 6
7 . . . .
8 . . . .
. 9 . . .
";

const NUMBERS_7: &str = "\
1 2 3 4 5 6 .
7 . . . . . .
8 . . . . . .
. 9 . . . . .
. 10 . . . . 11
. 12 . . . . .
. 13 . . . . .
";

const NUMBERS_15: &str = "\
1 2 3 4 5 6 7 8 9 10 11 12 . . .
13 . . . . . . . . . . . 14 15 .
16 . . . . . . . . . . . . . 17
18 . . . . 19 . . . . . 20 . . .
21 . . . 22 . . . 23 24 25 . . . .
26 . . . . . 27 . 28 . . . . . .
. 29 . . . . 30 31 . . . . . . .
. 32 . . . . 33 . . . 34 35 36 37 .
. . . . 38 39 . . . . 40 . . . .
41 42 43 44 . . . . 45 46 . . . . 47
48 . . . . . . . . 49 . . . . .
50 . . . . . 51 52 53 . . 54 . . .
55 . . . 56 57 . . . . 58 . . . .
. 59 . . . . . . . . . . . . .
. . . 60 . . . . . . . . . . .
";

#[test]
fn generated_patterns_keep_seed_1_numbering() {
    let cases = [
        (5, "puzzles/5x5.txt", NUMBERS_5),
        (7, "puzzles/7x7.txt", NUMBERS_7),
        (15, "puzzles/15x15.txt", NUMBERS_15),
    ];
    for (size, path, golden) in cases {
        let pattern = fixture(path);
        let params = GenParams::for_size(size, size);
        let generated = generate_template(size, size, &params, PATTERN_SEED)
            .unwrap_or_else(|err| panic!("{path}: {err}"));
        assert_eq!(
            pattern,
            render_text(size, size, &generated.template.white),
            "{path}"
        );
        let puzzle = puzzle_from_pattern(&pattern);
        for line in golden.trim_end().lines() {
            assert_eq!(line.split_whitespace().count(), size, "{path}: {line}");
        }
        assert_eq!(format_numbers(&puzzle), golden, "{path}");
        assert_entries_follow_slots(&pattern, &puzzle);
    }
}

#[test]
fn five_by_five_entry_list_is_hand_checked() {
    let puzzle = puzzle_from_pattern(&fixture("puzzles/5x5.txt"));
    let across: Vec<_> = grid::across_entries(&puzzle)
        .iter()
        .map(|entry| (entry.number, entry.row, entry.col, entry.len))
        .collect();
    let down: Vec<_> = grid::down_entries(&puzzle)
        .iter()
        .map(|entry| (entry.number, entry.row, entry.col, entry.len))
        .collect();
    assert_eq!(
        across,
        vec![
            (1, 0, 0, 4),
            (5, 1, 0, 5),
            (7, 2, 0, 5),
            (8, 3, 0, 5),
            (9, 4, 1, 4)
        ]
    );
    assert_eq!(
        down,
        vec![
            (1, 0, 0, 4),
            (2, 0, 1, 5),
            (3, 0, 2, 5),
            (4, 0, 3, 5),
            (6, 1, 4, 4)
        ]
    );
}

fn puzzle_from_pattern(text: &str) -> Puzzle {
    let lines: Vec<&str> = text.lines().collect();
    let rows = lines.len();
    let cols = lines.first().map(|line| line.len()).unwrap_or(0);
    let mut solution = Vec::new();
    for line in &lines {
        assert_eq!(line.chars().count(), cols);
        for ch in line.chars() {
            assert!(ch == '.' || ch == '#', "pattern cell {ch:?}");
            solution.push(if ch == '#' { None } else { Some('A') });
        }
    }
    Puzzle {
        id: "generated".to_string(),
        title: String::new(),
        author: String::new(),
        rows,
        cols,
        solution,
        clues_across: vec![],
        clues_down: vec![],
    }
}

fn format_numbers(puzzle: &Puzzle) -> String {
    let nums = grid::numbers(puzzle);
    let mut out = String::new();
    for row in 0..puzzle.rows {
        for col in 0..puzzle.cols {
            if col > 0 {
                out.push(' ');
            }
            match nums[row * puzzle.cols + col] {
                Some(number) => out.push_str(&number.to_string()),
                None => out.push('.'),
            }
        }
        out.push('\n');
    }
    out
}

#[test]
fn grid_module_is_not_a_second_store() {
    let src =
        std::fs::read_to_string(format!("{}/src/grid.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(!src.contains("struct Grid"));
}

fn assert_entries_follow_slots(pattern: &str, puzzle: &Puzzle) {
    let template = Template::parse(pattern).unwrap_or_else(|err| panic!("pattern: {err}"));
    let nums = grid::numbers(puzzle);
    let across = grid::across_entries(puzzle);
    let down = grid::down_entries(puzzle);
    let mut starts = vec![false; template.rows * template.cols];
    for slot in &template.slots {
        let index = slot.start.0 * template.cols + slot.start.1;
        starts[index] = true;
        let entries = match slot.dir {
            Dir::Across => &across,
            Dir::Down => &down,
        };
        let entry = entries
            .iter()
            .find(|entry| entry.row == slot.start.0 && entry.col == slot.start.1)
            .unwrap_or_else(|| panic!("missing {:?} entry at {:?}", slot.dir, slot.start));
        assert_eq!(entry.len, slot.len);
        assert_eq!(entry.number, nums[index].expect("start cell is numbered"));
        assert_eq!(entry.answer, "A".repeat(slot.len));
    }
    for (index, number) in nums.iter().enumerate() {
        assert_eq!(number.is_some(), starts[index], "cell {index}");
    }
    assert!(across
        .windows(2)
        .all(|pair| pair[0].number < pair[1].number));
    assert!(down.windows(2).all(|pair| pair[0].number < pair[1].number));
}
