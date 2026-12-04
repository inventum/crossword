use xword_core::puzzle::{Clue, Puzzle, ValidateOutcome};
use xword_core::puzzle_file::{canonical_bytes, from_json_str, to_file, to_puzzle, validate};

fn fixture(rel: &str) -> String {
    let path = format!("{}/../data/fixtures/{rel}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"))
}

fn outcome_of(rel: &str) -> ValidateOutcome {
    let file = from_json_str(&fixture(rel)).unwrap_or_else(|err| panic!("parse {rel}: {err}"));
    validate(&file)
}

fn clues(numbers: &[u16], text: &str) -> Vec<Clue> {
    numbers
        .iter()
        .map(|&number| Clue {
            number,
            text: text.to_string(),
        })
        .collect()
}

/// 3×3 with distinct across and down answers and a clue for every entry.
fn valid_square() -> Puzzle {
    let mut solution = Vec::new();
    for row in ["ABC", "DEF", "GHI"] {
        for ch in row.chars() {
            solution.push(Some(ch));
        }
    }
    Puzzle {
        id: "valid-3x3".to_string(),
        title: "Valid".to_string(),
        author: "fixture".to_string(),
        rows: 3,
        cols: 3,
        solution,
        clues_across: clues(&[1, 4, 5], "Fill"),
        clues_down: clues(&[1, 2, 3], "Fill"),
    }
}

#[test]
fn invalid_fixtures_have_the_spec_severity() {
    let cases: &[(&str, &[&str], &[&str])] = &[
        (
            "invalid/v1.json",
            &["V1: grid is not rectangular or its size does not match rows and cols"],
            &[],
        ),
        (
            "invalid/v2.json",
            &[
                "V2: an open cell is not in both an across entry and a down entry",
                "V3: an entry is shorter than 3",
            ],
            &[],
        ),
        (
            "invalid/v3.json",
            &[
                "V2: an open cell is not in both an across entry and a down entry",
                "V3: an entry is shorter than 3",
            ],
            &[],
        ),
        (
            "invalid/v4.json",
            &["V4: the grid is not symmetric under a 180-degree turn"],
            &[],
        ),
        (
            "invalid/v5.json",
            &["V5: open cells are not one connected component"],
            &[],
        ),
        ("invalid/v6.json", &["V6: duplicate answer ABC"], &[]),
        (
            "invalid/v7.json",
            &["V7: across clue numbers do not match the derived numbering"],
            &[],
        ),
        (
            "invalid/v8.json",
            &[],
            &["V8: across clue 1 contains its answer"],
        ),
    ];
    for &(path, errors, warnings) in cases {
        let outcome = outcome_of(path);
        assert_eq!(outcome.errors, owned(errors), "{path}");
        assert_eq!(outcome.warnings, owned(warnings), "{path}");
    }
}

fn owned(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).to_string()).collect()
}

#[test]
fn warning_does_not_reject_the_file() {
    let file = from_json_str(&fixture("invalid/v8.json")).unwrap();
    let puzzle = to_puzzle(&file).expect("a warning still loads");
    let outcome = puzzle.validate();
    assert!(outcome.errors.is_empty(), "{outcome:?}");
    assert_eq!(
        outcome.warnings,
        vec!["V8: across clue 1 contains its answer".to_string()]
    );
}

#[test]
fn word_square_fixture_duplicates_across_and_down() {
    let outcome = outcome_of("puzzles/3x3.json");
    assert_eq!(
        outcome.errors,
        vec![
            "V6: duplicate answer BAD".to_string(),
            "V6: duplicate answer ARE".to_string(),
            "V6: duplicate answer DEN".to_string(),
        ]
    );
    assert!(outcome.warnings.is_empty(), "{outcome:?}");
}

#[test]
fn valid_square_has_no_errors_or_warnings() {
    let outcome = valid_square().validate();
    assert_eq!(
        outcome,
        ValidateOutcome {
            errors: vec![],
            warnings: vec![]
        }
    );
}

#[test]
fn longer_word_does_not_warn() {
    let mut puzzle = valid_square();
    puzzle.clues_across[0].text = "ABCDE".to_string();
    let outcome = puzzle.validate();
    assert!(outcome.errors.is_empty(), "{outcome:?}");
    assert!(outcome.warnings.is_empty(), "{outcome:?}");
}

#[test]
fn lowercase_grid_character_is_v1() {
    let text = r#"{"schemaVersion":1,"id":"x","title":"t","author":"a","rows":3,"cols":3,"grid":["ABC","DEF","GHi"],"rebus":{},"clues":{"across":[],"down":[]}}"#;
    let outcome = validate(&from_json_str(text).unwrap());
    assert_eq!(
        outcome.errors,
        vec!["V1: grid contains a character other than # or A-Z".to_string()]
    );
    assert!(outcome.warnings.is_empty());
}

#[test]
fn solution_length_and_letter_are_v1() {
    let mut puzzle = valid_square();
    puzzle.solution.pop();
    let outcome = puzzle.validate();
    assert_eq!(
        outcome.errors,
        vec!["V1: solution length does not match rows and cols".to_string()]
    );

    let mut puzzle = valid_square();
    puzzle.solution[0] = Some('a');
    let outcome = puzzle.validate();
    assert_eq!(
        outcome.errors,
        vec!["V1: solution contains a character other than A-Z".to_string()]
    );
}

#[test]
fn canonical_bytes_match_the_spec_object() {
    let file = from_json_str(&fixture("puzzles/3x3.json")).unwrap();
    let puzzle = to_puzzle(&file).unwrap();
    let written = to_file(&puzzle);
    let bytes = canonical_bytes(&written);
    let expected = concat!(
        r#"{"schemaVersion":1,"id":"fixture-3x3-001","title":"Word square (fixture)","#,
        r#""author":"fixture","rows":3,"cols":3,"grid":["BAD","ARE","DEN"],"rebus":{},"#,
        r#""clues":{"across":[{"number":1,"text":"Not good"},{"number":4,"text":"Unit of area, in metric"},"#,
        r#"{"number":5,"text":"Animal's lair"}],"down":[{"number":1,"text":"Not nice"},"#,
        r#"{"number":2,"text":"Measure of land"},{"number":3,"text":"Hollow place"}]}}"#
    );
    assert_eq!(std::str::from_utf8(&bytes).unwrap(), expected);
    assert!(!bytes.contains(&b'\n'));
    let again = from_json_str(std::str::from_utf8(&bytes).unwrap()).unwrap();
    assert_eq!(again, written);
}

#[test]
fn to_file_hashes_blocks_and_uppercases_letters() {
    let puzzle = Puzzle {
        id: "id".to_string(),
        title: "title".to_string(),
        author: "author".to_string(),
        rows: 1,
        cols: 3,
        solution: vec![Some('a'), None, Some('B')],
        clues_across: vec![],
        clues_down: vec![],
    };
    let file = to_file(&puzzle);
    assert_eq!(file.schema_version, 1);
    assert!(file.rebus.is_empty());
    assert_eq!(file.grid, vec!["A#B".to_string()]);
    let bytes = canonical_bytes(&file);
    let text = std::str::from_utf8(&bytes).unwrap();
    assert_eq!(
        text,
        r#"{"schemaVersion":1,"id":"id","title":"title","author":"author","rows":1,"cols":3,"grid":["A#B"],"rebus":{},"clues":{"across":[],"down":[]}}"#
    );
}

#[test]
fn puzzle_does_not_derive_serde() {
    let src =
        std::fs::read_to_string(format!("{}/src/puzzle.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(!src.contains("Serialize"));
    assert!(!src.contains("Deserialize"));
}
