use xword_core::{Dir, Template, TemplateError};

fn fixture(name: &str) -> String {
    let path = format!("{}/../data/fixtures/fill_poc/{}", env!("CARGO_MANIFEST_DIR"), name);
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn accepts_fixture_templates() {
    for name in ["t5.txt", "t7.txt"] {
        assert!(Template::parse(&fixture(name)).is_ok(), "{name} should be valid");
    }
}

#[test]
fn rejects_asymmetric_grid() {
    let text = "#....\n.....\n.....\n.....\n.....\n";
    let err = Template::parse(text).unwrap_err();
    assert!(matches!(err, TemplateError::Asymmetric { .. }), "got {err:?}");
}

#[test]
fn rejects_run_of_two() {
    let text = ".....\n.....\n..#..\n.....\n.....\n";
    let err = Template::parse(text).unwrap_err();
    assert!(
        matches!(err, TemplateError::ShortRun { dir: Dir::Across, len: 2, .. }),
        "got {err:?}"
    );
}

#[test]
fn two_grids_separated_by_blank_line_are_two_grids() {
    let text = format!("{}\n{}", fixture("t5.txt"), fixture("t7.txt"));
    let grids = Template::parse_all(&text);
    assert_eq!(grids.len(), 2);
    let first = grids[0].as_ref().unwrap();
    let second = grids[1].as_ref().unwrap();
    assert_eq!((first.rows, first.cols), (5, 5));
    assert_eq!((second.rows, second.cols), (7, 7));
}

#[test]
fn parse_rejects_text_with_two_grids() {
    let text = format!("{}\n{}", fixture("t5.txt"), fixture("t5.txt"));
    let err = Template::parse(&text).unwrap_err();
    assert_eq!(err, TemplateError::MultipleGrids { count: 2 });
}

#[test]
fn trailing_blank_lines_keep_single_grid() {
    let t = Template::parse(&format!("{}\n\n", fixture("t5.txt"))).unwrap();
    assert_eq!((t.rows, t.cols), (5, 5));
}

#[test]
fn invalid_grid_does_not_stop_later_grids() {
    let text = format!("..\n...\n\n{}", fixture("t5.txt"));
    let grids = Template::parse_all(&text);
    assert_eq!(grids.len(), 2);
    assert!(matches!(grids[0], Err(TemplateError::Ragged { .. })), "got {:?}", grids[0]);
    assert!(grids[1].is_ok());
}
