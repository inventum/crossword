use std::collections::HashSet;
use std::path::PathBuf;

use xword_core::thesaurus::{
    CandidateFilter, CandidateSource, Pattern, SearchResult, ThesaurusIndex,
};

fn mini_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/fixtures/thesaurus_mini.json")
}

fn mini() -> ThesaurusIndex {
    ThesaurusIndex::from_path(&mini_path()).expect("mini fixture")
}

fn filter(include_gloss_matches: bool) -> CandidateFilter {
    CandidateFilter {
        length: None,
        pattern: None,
        exclude: HashSet::new(),
        include_gloss_matches,
    }
}

fn words(result: &SearchResult) -> Vec<&str> {
    result
        .candidates
        .iter()
        .map(|candidate| candidate.word.as_str())
        .collect()
}

#[test]
fn pattern_parse_matches_and_rejects() {
    let pattern = Pattern::parse("_A_E").unwrap();
    assert!(pattern.matches("cake"));
    assert!(pattern.matches("CAKE"));
    assert!(pattern.matches("cape"));
    assert!(!pattern.matches("cope"));
    assert!(!pattern.matches("cat"));
    assert!(Pattern::parse(".a.e").unwrap().matches("cake"));
    assert!(Pattern::parse("g...").unwrap().matches("glad"));
    assert!(Pattern::parse("").is_err());
    assert!(Pattern::parse("A1").is_err());
    assert!(Pattern::parse("A B").is_err());

    let cells = Pattern::from_cells(&[Some('c'), Some('a'), None, Some('e')]);
    assert!(cells.matches("cake"));
    assert!(!cells.matches("coke"));
}

#[test]
fn from_json_str_indexes_each_lemma_and_hides_the_query() {
    let json = r#"{"senses":[{"rank":1,"label":"adjective","lemmas":["glad","happy"],"gloss":"enjoying pleasure"}]}"#;
    let index = ThesaurusIndex::from_json_str(json).unwrap();
    let happy = index.search("  Happy ", &filter(false), 50);
    assert_eq!(happy.query_normalized, "happy");
    assert_eq!(words(&happy), ["glad"]);
    assert_eq!(happy.candidates[0].source, CandidateSource::Synonym);
    assert_eq!(
        happy.candidates[0].sense_label.as_deref(),
        Some("adjective")
    );
    assert!(!words(&happy).contains(&"happy"));

    let glad = index.search("glad", &filter(false), 50);
    assert_eq!(words(&glad), ["happy"]);
}

#[test]
fn renumbers_each_headword_from_stored_rank() {
    let json = r#"{"senses":[
        {"rank":5,"label":"adjective","lemmas":["b","a"],"gloss":"one"},
        {"rank":2,"label":"noun","lemmas":["c","a"],"gloss":"two"}
    ]}"#;
    let index = ThesaurusIndex::from_json_str(json).unwrap();
    let result = index.search("a", &filter(false), 50);
    assert_eq!(words(&result), ["c", "b"]);
    assert_eq!(result.candidates[0].sense_label.as_deref(), Some("noun"));
    assert_eq!(
        result.candidates[1].sense_label.as_deref(),
        Some("adjective")
    );
}

#[test]
fn gloss_matches_need_every_token_and_the_flag() {
    let json = r#"{"senses":[{"rank":1,"label":"noun","lemmas":["joy"],"gloss":"a feeling of great pleasure"}]}"#;
    let index = ThesaurusIndex::from_json_str(json).unwrap();
    let on = index.search("great pleasure", &filter(true), 50);
    assert_eq!(words(&on), ["joy"]);
    assert_eq!(on.candidates[0].source, CandidateSource::GlossMatch);
    assert_eq!(on.query_normalized, "great_pleasure");

    let off = index.search("great pleasure", &filter(false), 50);
    assert!(off.candidates.is_empty());
    assert_eq!(off.total_before_limit, 0);

    assert!(index
        .search("great zz", &filter(true), 50)
        .candidates
        .is_empty());
    assert!(index.search("a", &filter(true), 50).candidates.is_empty());
    assert_eq!(
        words(&index.search("a great pleasure", &filter(true), 50)),
        ["joy"]
    );
}

#[test]
fn leading_plural_prefix_is_not_a_gloss_token() {
    let json = r#"{"senses":[{"rank":1,"label":"noun","lemmas":["gam","gams"],"gloss":"a herd of whales"}]}"#;
    let index = ThesaurusIndex::from_json_str(json).unwrap();
    let mut four = filter(true);
    four.length = Some(4);
    assert_eq!(
        words(&index.search("Plural. a herd of whales", &four, 50)),
        ["gams"]
    );
    assert_eq!(words(&index.search("a herd of whales", &four, 50)), ["gams"]);
    let mut three = filter(true);
    three.length = Some(3);
    assert_eq!(
        words(&index.search("Plural. a herd of whales", &three, 50)),
        ["gam"]
    );
    assert!(index
        .search("plural.", &filter(true), 50)
        .candidates
        .is_empty());
}

#[test]
fn search_caps_results_at_50() {
    let mut lemmas = vec!["\"anchor\"".to_string()];
    for index in 0..60 {
        let first = (b'a' + (index / 26) as u8) as char;
        let second = (b'a' + (index % 26) as u8) as char;
        lemmas.push(format!("\"{first}{second}\""));
    }
    let json = format!(
        r#"{{"senses":[{{"rank":1,"label":"noun","lemmas":[{}],"gloss":"a marker"}}]}}"#,
        lemmas.join(",")
    );
    let index = ThesaurusIndex::from_json_str(&json).unwrap();
    let result = index.search("anchor", &filter(false), 1000);
    assert_eq!(result.total_before_limit, 60);
    assert_eq!(result.candidates.len(), 50);
    assert_eq!(result.candidates[0].word, "aa");
    assert_eq!(result.candidates[49].word, "bx");
    assert!(result
        .candidates
        .iter()
        .all(|candidate| candidate.word != "anchor"));
}

#[test]
fn empty_index_and_bad_input_fail_closed() {
    let empty = ThesaurusIndex::empty().search("ice  cream", &filter(true), 50);
    assert!(empty.candidates.is_empty());
    assert_eq!(empty.total_before_limit, 0);
    assert_eq!(empty.query_normalized, "ice_cream");

    assert!(ThesaurusIndex::from_json_str("{").is_err());
    assert!(ThesaurusIndex::from_json_str(r#"{"senses":[{}]}"#).is_err());
    assert!(ThesaurusIndex::from_path(std::path::Path::new("/no/such/thesaurus.json")).is_err());
}

#[test]
fn mini_fixture_has_about_thirty_headwords_and_several_happy_senses() {
    let text = std::fs::read_to_string(mini_path()).unwrap();
    let (headwords, happy_senses) = lemma_stats(&text);
    assert!(
        (25..=40).contains(&headwords),
        "headwords {headwords} is not about 30"
    );
    assert!(happy_senses > 1, "happy senses {happy_senses}");
}

#[test]
fn mini_fixture_ranks_synonyms_ahead_of_glosses() {
    let index = mini();
    let off = index.search("happy", &filter(false), 50);
    assert_eq!(words(&off), ["willing", "glad", "joyful", "cheerful"]);
    assert!(off
        .candidates
        .iter()
        .all(|candidate| candidate.source == CandidateSource::Synonym));
    assert!(off
        .candidates
        .iter()
        .all(|candidate| candidate.sense_label.as_deref() == Some("adjective")));
    assert_eq!(off.total_before_limit, 4);
    assert!(!words(&off).contains(&"happy"));

    let on = index.search("happy", &filter(true), 50);
    assert_eq!(
        words(&on),
        ["willing", "glad", "joyful", "cheerful", "pleasure"]
    );
    assert_eq!(on.candidates[4].source, CandidateSource::GlossMatch);
    assert_eq!(on.candidates[4].sense_label.as_deref(), Some("noun"));

    let gloss_on = index.search("very fast", &filter(true), 50);
    assert_eq!(words(&gloss_on), ["swift"]);
    assert_eq!(gloss_on.candidates[0].source, CandidateSource::GlossMatch);
    assert!(index
        .search("very fast", &filter(false), 50)
        .candidates
        .is_empty());

    let fast = index.search("fast", &filter(true), 50);
    assert_eq!(words(&fast), ["quick", "rapid", "swift"]);
    assert_eq!(fast.candidates[0].source, CandidateSource::Synonym);
    assert_eq!(fast.candidates[2].source, CandidateSource::GlossMatch);
}

#[test]
fn mini_fixture_filters_length_pattern_exclude_and_limit() {
    let index = mini();

    let mut by_length = filter(false);
    by_length.length = Some(4);
    assert_eq!(words(&index.search("happy", &by_length, 50)), ["glad"]);

    let mut by_pattern = filter(false);
    by_pattern.pattern = Some(Pattern::parse("G___").unwrap());
    assert_eq!(words(&index.search("happy", &by_pattern, 50)), ["glad"]);
    by_pattern.pattern = Some(Pattern::parse("W______").unwrap());
    assert_eq!(words(&index.search("happy", &by_pattern, 50)), ["willing"]);

    let mut excluded = filter(false);
    excluded.exclude.insert("GLAD".to_string());
    excluded.exclude.insert("joyful".to_string());
    assert_eq!(
        words(&index.search("happy", &excluded, 50)),
        ["willing", "cheerful"]
    );

    let limited = index.search("happy", &filter(false), 2);
    assert_eq!(words(&limited), ["willing", "glad"]);
    assert_eq!(limited.total_before_limit, 4);

    let capped = index.search("happy", &filter(false), 50);
    assert_eq!(capped.candidates.len(), 4);
    assert_eq!(capped.total_before_limit, 4);
}

fn lemma_stats(text: &str) -> (usize, usize) {
    let mut unique = HashSet::new();
    let mut happy_senses = 0usize;
    let mut rest = text;
    while let Some(index) = rest.find("\"lemmas\"") {
        rest = &rest[index + "\"lemmas\"".len()..];
        let start = rest.find('[').expect("lemmas array");
        let end = rest.find(']').expect("lemmas end");
        let mut saw_happy = false;
        for part in rest[start + 1..end].split(',') {
            let word = part.trim().trim_matches('"');
            if word.is_empty() {
                continue;
            }
            if word == "happy" {
                saw_happy = true;
            }
            unique.insert(word.to_string());
        }
        if saw_happy {
            happy_senses += 1;
        }
        rest = &rest[end + 1..];
    }
    (unique.len(), happy_senses)
}
