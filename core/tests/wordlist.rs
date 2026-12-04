use xword_core::WordList;

fn small_list() -> String {
    let path = format!("{}/../data/fixtures/fill_poc/words_small.csv", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn drops_invalid_lines_and_keeps_the_rest() {
    let text = small_list();
    let wl = WordList::parse(&text);
    assert_eq!(wl.dropped(), 6);
    assert_eq!(wl.words().len(), text.lines().count() - 6);
    assert!(wl.words().iter().any(|w| w.text == "CAB" && w.score == 70));
    assert!(wl.words().iter().all(|w| {
        (3..=15).contains(&w.text.len()) && w.text.bytes().all(|b| b.is_ascii_uppercase())
    }));
}

#[test]
fn index_returns_words_of_length_in_score_order() {
    let wl = WordList::parse(&small_list());
    let ids = wl.postings(5, 0, b'C');
    assert!(!ids.is_empty());
    let mut last = u32::MAX;
    for &id in ids {
        let w = wl.word(id);
        assert_eq!(w.text.len(), 5);
        assert_eq!(w.text.as_bytes()[0], b'C');
        assert!(w.score <= last);
        last = w.score;
    }
    let threes = wl.by_length(3);
    assert!(threes.iter().all(|&id| wl.word(id).text.len() == 3));
    assert!(threes.windows(2).all(|p| wl.word(p[0]).score >= wl.word(p[1]).score));
}
