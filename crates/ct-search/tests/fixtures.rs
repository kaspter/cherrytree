//! Fixture-backed integration tests: real `.ctb` / `.ctd` documents loaded
//! through `ct-storage`, then searched headlessly (spec §6 T-tier evidence).

#![forbid(unsafe_code)]

use std::path::PathBuf;

use ct_search::{MatchField, SearchOptions, count_matches, find_matches};

fn fixtures_dir() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    PathBuf::from(manifest).join("../ct-testkit/fixtures")
}

#[test]
fn search_ctb_fixture_finds_node_name_and_tags() {
    let path = fixtures_dir().join("test_документ.ctb");
    let loaded = ct_storage::ctb::load_ctb(&path).expect("ctb fixture loads");
    let doc = loaded.document;

    let matches = find_matches(&doc, "йцукенгшщз", &SearchOptions::default()).expect("find");
    assert!(!matches.is_empty(), "expected at least one fixture match");
    assert_eq!(
        count_matches(&doc, "йцукенгшщз", &SearchOptions::default()).expect("count"),
        matches.len()
    );
}

#[test]
fn search_ctd_fixture_finds_tag_match() {
    let path = fixtures_dir().join("test_документ.ctd");
    let loaded = ct_storage::ctd::load_ctd(&path).expect("ctd fixture loads");
    let doc = loaded.document;

    let matches = find_matches(&doc, "ciao", &SearchOptions::default()).expect("find");
    assert!(
        matches.iter().any(|m| m.field == MatchField::Tags),
        "expected the ciao tag match: {matches:?}"
    );
}

#[test]
fn fixture_search_on_empty_query_is_rejected() {
    let path = fixtures_dir().join("test_документ.ctd");
    let loaded = ct_storage::ctd::load_ctd(&path).expect("ctd fixture loads");
    assert!(find_matches(&loaded.document, "", &SearchOptions::default()).is_err());
}
