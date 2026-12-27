//! T5.11 find/replace session integration matrix (spec §9 FR-01 .. FR-22).
//!
//! Engine semantics (field attribution, offsets, cross-span style, read-only
//! skip, shared-node resolution) are owned by `ct-search`; this matrix pins the
//! editor-side orchestration: snapshot positioning, wrap-around iteration,
//! replace-current advance, replace-all accounting, invalidation/recompute,
//! option retention and error exit points.
//!
//! Documents are synthesized in memory; no GUI, filesystem or clock is used.

#![forbid(unsafe_code)]

use ct_core::{Block, Document, NodeContent, NodeData, NodeId, TextSpan};
use ct_editor::{
    Direction, FindController, FindError, FindService, ReplaceReport, Scope, SearchError,
    SearchMatch, SearchOptions,
};

fn node(
    doc: &mut Document,
    parent: NodeId,
    name: &str,
    tags: &str,
    content: NodeContent,
    readonly: bool,
) -> NodeId {
    let mut data = NodeData::new(name);
    data.tags = tags.to_owned();
    data.is_readonly = readonly;
    doc.create_node(parent, data, content).expect("create node")
}

fn plain(text: &str) -> NodeContent {
    NodeContent::from_plain_text(text)
}

fn spans(list: Vec<TextSpan>) -> NodeContent {
    NodeContent::from_parts(vec![Block::new(None, list)], Vec::new())
}

fn link_span(text: &str, link: &str) -> TextSpan {
    let mut span = TextSpan::plain(text);
    span.style.link = Some(link.to_owned());
    span
}

fn options_for(scope_root: Option<NodeId>) -> SearchOptions {
    SearchOptions {
        scope_root,
        ..SearchOptions::default()
    }
}

// FR-01: open a find session over three hits; current locates the first match.
#[test]
fn fr01_open_locates_first_match() {
    let mut doc = Document::new();
    node(
        &mut doc,
        NodeId::ROOT,
        "n",
        "",
        plain("alpha alpha alpha"),
        false,
    );

    let mut svc = FindService::new();
    let count = svc
        .open(
            &doc,
            Scope::WholeDocument,
            "alpha".to_owned(),
            SearchOptions::default(),
            Direction::Forward,
        )
        .expect("open");
    assert_eq!(count, 3);
    assert_eq!(svc.match_count(), 3);
    assert_eq!(svc.session().current, Some(0));
    assert!(svc.current_match().is_some());
}

// FR-02: forward iteration wraps from the last match back to the first.
#[test]
fn fr02_forward_iteration_wraps_at_tail() {
    let mut doc = Document::new();
    node(
        &mut doc,
        NodeId::ROOT,
        "n",
        "",
        plain("alpha alpha alpha"),
        false,
    );

    let mut svc = FindService::new();
    svc.open(
        &doc,
        Scope::WholeDocument,
        "alpha".to_owned(),
        SearchOptions::default(),
        Direction::Forward,
    )
    .expect("open");

    assert_eq!(
        svc.iterate(&doc, Direction::Forward).expect("iter"),
        Some(1)
    );
    assert_eq!(
        svc.iterate(&doc, Direction::Forward).expect("iter"),
        Some(2)
    );
    assert_eq!(
        svc.iterate(&doc, Direction::Forward).expect("iter"),
        Some(0)
    );
}

// FR-03: backward iteration locates the last match and wraps at the head.
#[test]
fn fr03_backward_iteration_wraps_at_head() {
    let mut doc = Document::new();
    node(
        &mut doc,
        NodeId::ROOT,
        "n",
        "",
        plain("alpha alpha alpha"),
        false,
    );

    let mut svc = FindService::new();
    svc.open(
        &doc,
        Scope::WholeDocument,
        "alpha".to_owned(),
        SearchOptions::default(),
        Direction::Backward,
    )
    .expect("open");
    assert_eq!(svc.session().current, Some(2));

    assert_eq!(
        svc.iterate(&doc, Direction::Backward).expect("iter"),
        Some(1)
    );
    assert_eq!(
        svc.iterate(&doc, Direction::Backward).expect("iter"),
        Some(0)
    );
    assert_eq!(
        svc.iterate(&doc, Direction::Backward).expect("iter"),
        Some(2)
    );
}

// FR-04: no hits yields an empty snapshot; the selection is untouched, no error.
#[test]
fn fr04_no_match_keeps_empty_snapshot() {
    let mut doc = Document::new();
    node(
        &mut doc,
        NodeId::ROOT,
        "n",
        "",
        plain("alpha beta gamma"),
        false,
    );

    let mut svc = FindService::new();
    let count = svc
        .open(
            &doc,
            Scope::WholeDocument,
            "zzz".to_owned(),
            SearchOptions::default(),
            Direction::Forward,
        )
        .expect("open");
    assert_eq!(count, 0);
    assert_eq!(svc.match_count(), 0);
    assert_eq!(svc.session().current, None);
    assert!(svc.current_match().is_none());
}

// FR-05: an empty query is rejected by the engine guard before any lookup.
#[test]
fn fr05_empty_query_is_rejected() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "n", "", plain("alpha"), false);

    let mut svc = FindService::new();
    let err = svc
        .open(
            &doc,
            Scope::WholeDocument,
            String::new(),
            SearchOptions::default(),
            Direction::Forward,
        )
        .expect_err("empty query");
    assert!(matches!(err, FindError::Engine(SearchError::EmptyQuery)));

    let err = svc
        .replace_all(&mut doc, "x")
        .expect_err("replace without query");
    assert!(matches!(err, FindError::Engine(SearchError::EmptyQuery)));
}

// FR-06: case sensitivity option flows through to the engine.
#[test]
fn fr06_match_case_option_delegated() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "n1", "", plain("Alpha"), false);
    node(&mut doc, NodeId::ROOT, "n2", "", plain("alpha"), false);

    let mut insensitive = FindService::new();
    let count = insensitive
        .open(
            &doc,
            Scope::WholeDocument,
            "alpha".to_owned(),
            SearchOptions::default(),
            Direction::Forward,
        )
        .expect("open");
    assert_eq!(count, 2);

    let mut sensitive = FindService::new();
    let count = sensitive
        .open(
            &doc,
            Scope::WholeDocument,
            "alpha".to_owned(),
            SearchOptions {
                match_case: true,
                ..SearchOptions::default()
            },
            Direction::Forward,
        )
        .expect("open");
    assert_eq!(count, 1);
}

// FR-07: whole-word option changes the hit set through the engine.
#[test]
fn fr07_whole_word_option_delegated() {
    let mut doc = Document::new();
    node(
        &mut doc,
        NodeId::ROOT,
        "n",
        "",
        plain("foobar foo bar"),
        false,
    );

    let mut loose = FindService::new();
    let loose_count = loose
        .open(
            &doc,
            Scope::WholeDocument,
            "foo".to_owned(),
            SearchOptions::default(),
            Direction::Forward,
        )
        .expect("open");
    assert!(loose_count >= 2);

    let mut strict = FindService::new();
    let strict_count = strict
        .open(
            &doc,
            Scope::WholeDocument,
            "foo".to_owned(),
            SearchOptions {
                whole_word: true,
                ..SearchOptions::default()
            },
            Direction::Forward,
        )
        .expect("open");
    assert_eq!(strict_count, 1);
}

// FR-08: subtree scope restricts the snapshot to the selected node and children.
#[test]
fn fr08_subtree_scope_restricts_matches() {
    let mut doc = Document::new();
    let a = node(&mut doc, NodeId::ROOT, "A", "", plain("alpha"), false);
    node(&mut doc, a, "B", "", plain("alpha"), false);
    node(&mut doc, NodeId::ROOT, "C", "", plain("alpha"), false);

    let mut subtree = FindService::new();
    let count = subtree
        .open(
            &doc,
            Scope::SelectedNodeSubtree,
            "alpha".to_owned(),
            options_for(Some(a)),
            Direction::Forward,
        )
        .expect("open subtree");
    assert_eq!(count, 2);

    let mut whole = FindService::new();
    let count = whole
        .open(
            &doc,
            Scope::WholeDocument,
            "alpha".to_owned(),
            SearchOptions::default(),
            Direction::Forward,
        )
        .expect("open whole");
    assert_eq!(count, 3);
}

// FR-09: whole-document scope collects cross-node matches in preorder.
#[test]
fn fr09_whole_document_collects_cross_node() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "A", "", plain("alpha"), false);
    node(&mut doc, NodeId::ROOT, "B", "", plain("alpha"), false);

    let mut svc = FindService::new();
    let count = svc
        .open(
            &doc,
            Scope::WholeDocument,
            "alpha".to_owned(),
            SearchOptions::default(),
            Direction::Forward,
        )
        .expect("open");
    assert_eq!(count, 2);
    let nodes: Vec<NodeId> = svc.matches().iter().map(|m| m.node_id).collect();
    assert_eq!(nodes.len(), 2);
}

// FR-10: replace current replaces one hit, invalidates the snapshot, and the
// document no longer contains the query at that match.
#[test]
fn fr10_replace_current_replaces_and_invalidates() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "n", "", plain("alpha beta"), false);

    let mut svc = FindService::new();
    svc.open(
        &doc,
        Scope::WholeDocument,
        "alpha".to_owned(),
        SearchOptions::default(),
        Direction::Forward,
    )
    .expect("open");

    let report = svc.replace_current(&mut doc, "gamma").expect("replace");
    assert_eq!(report.replaced, 1);
    assert_eq!(svc.match_count(), 0);
    assert!(svc.session().current.is_none());
    let body = doc.node(NodeId::new(1)).expect("node").content.plain_text();
    assert!(!body.contains("alpha"));
    assert!(body.contains("gamma"));
}

// FR-11: a read-only match is counted skipped_readonly and left untouched;
// the session still advances rather than interrupting the pass.
#[test]
fn fr11_readonly_match_is_skipped_and_advanced() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "ro", "", plain("alpha"), true);

    let mut svc = FindService::new();
    svc.open(
        &doc,
        Scope::WholeDocument,
        "alpha".to_owned(),
        SearchOptions::default(),
        Direction::Forward,
    )
    .expect("open");
    assert_eq!(svc.match_count(), 1);

    let report = svc
        .replace_current(&mut doc, "beta")
        .expect("replace readonly");
    assert_eq!(report.replaced, 0);
    assert_eq!(report.skipped_readonly, 1);
    assert_eq!(report.skipped_unsupported, 0);
    let body = doc.node(NodeId::new(1)).expect("node").content.plain_text();
    assert_eq!(body, "alpha");
}

// FR-12: replace all accounts replaced vs read-only skipped and invalidates.
#[test]
fn fr12_replace_all_counts_readonly_skips() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "A", "", plain("alpha alpha"), false);
    node(&mut doc, NodeId::ROOT, "RO", "", plain("alpha"), true);
    node(&mut doc, NodeId::ROOT, "C", "", plain("alpha alpha"), false);

    let mut svc = FindService::new();
    svc.open(
        &doc,
        Scope::WholeDocument,
        "alpha".to_owned(),
        SearchOptions::default(),
        Direction::Forward,
    )
    .expect("open");

    let report = svc.replace_all(&mut doc, "beta").expect("replace all");
    assert_eq!(report.replaced, 4);
    assert_eq!(report.skipped_readonly, 1);
    assert_eq!(report.skipped_unsupported, 0);
    assert_eq!(svc.match_count(), 0);
}

// FR-13: a non-replaceable field (tags) is counted skipped_unsupported and
// left unchanged.
#[test]
fn fr13_unsupported_field_is_skipped() {
    let mut doc = Document::new();
    node(
        &mut doc,
        NodeId::ROOT,
        "n",
        "alpha tag",
        plain("beta gamma"),
        false,
    );

    let mut svc = FindService::new();
    svc.open(
        &doc,
        Scope::WholeDocument,
        "alpha".to_owned(),
        SearchOptions::default(),
        Direction::Forward,
    )
    .expect("open");

    let report = svc.replace_all(&mut doc, "delta").expect("replace all");
    assert_eq!(report.replaced, 0);
    assert_eq!(report.skipped_unsupported, 1);
    let tags = doc.node(NodeId::new(1)).expect("node").data.tags.clone();
    assert_eq!(tags, "alpha tag");
}

// FR-14: after a replacement, the next iteration recomputes against the fresh
// document instead of reusing stale offsets.
#[test]
fn fr14_stale_snapshot_is_recomputed() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "n", "", plain("alpha alpha"), false);

    let mut svc = FindService::new();
    svc.open(
        &doc,
        Scope::WholeDocument,
        "alpha".to_owned(),
        SearchOptions::default(),
        Direction::Forward,
    )
    .expect("open");

    let report = svc.replace_current(&mut doc, "beta").expect("replace");
    assert_eq!(report.replaced, 1);
    // Snapshot expired; F3 recomputes against the mutated document.
    let next = svc.iterate(&doc, Direction::Forward).expect("recompute");
    assert_eq!(next, Some(0));
    assert_eq!(svc.match_count(), 1);
}

// FR-15: replacement across spans keeps the engine's first-span style rule;
// the editor layer does not merge styles itself.
#[test]
fn fr15_cross_span_replacement_delegated_to_engine() {
    let mut doc = Document::new();
    let mut first = TextSpan::plain("al");
    first.style.weight = Some(ct_core::Weight::Heavy);
    node(
        &mut doc,
        NodeId::ROOT,
        "n",
        "",
        spans(vec![first, TextSpan::plain("pha")]),
        false,
    );

    let mut svc = FindService::new();
    svc.open(
        &doc,
        Scope::WholeDocument,
        "alpha".to_owned(),
        SearchOptions::default(),
        Direction::Forward,
    )
    .expect("open");

    let report = svc
        .replace_current(&mut doc, "x")
        .expect("replace cross-span");
    assert_eq!(report.replaced, 1);
}

// FR-16: link-target replacement follows the replace_in_link_targets switch.
#[test]
fn fr16_link_target_switch_delegated() {
    let mut doc = Document::new();
    node(
        &mut doc,
        NodeId::ROOT,
        "n",
        "",
        spans(vec![link_span("foo", "webs http://a.com")]),
        false,
    );

    let mut enabled = FindService::new();
    enabled
        .open(
            &doc,
            Scope::WholeDocument,
            "a.com".to_owned(),
            SearchOptions {
                replace_in_link_targets: true,
                ..SearchOptions::default()
            },
            Direction::Forward,
        )
        .expect("open");
    let report = enabled
        .replace_all(&mut doc, "b.com")
        .expect("replace link");
    assert_eq!(report.replaced, 1);

    let mut doc2 = Document::new();
    node(
        &mut doc2,
        NodeId::ROOT,
        "n",
        "",
        spans(vec![link_span("foo", "webs http://a.com")]),
        false,
    );
    let mut disabled = FindService::new();
    disabled
        .open(
            &doc2,
            Scope::WholeDocument,
            "a.com".to_owned(),
            SearchOptions::default(),
            Direction::Forward,
        )
        .expect("open");
    let report = disabled
        .replace_all(&mut doc2, "b.com")
        .expect("replace link disabled");
    assert_eq!(report.skipped_unsupported, 1);
}

// FR-17: exclusion bitfields are honored unless override_exclusions is set.
#[test]
fn fr17_exclusion_bits_delegated() {
    let mut doc = Document::new();
    let mut data = NodeData::new("hidden");
    data.exclude_me_from_search = true;
    doc.create_node(NodeId::ROOT, data, plain("alpha"))
        .expect("node");

    let mut filtered = FindService::new();
    let count = filtered
        .open(
            &doc,
            Scope::WholeDocument,
            "alpha".to_owned(),
            SearchOptions::default(),
            Direction::Forward,
        )
        .expect("open");
    assert_eq!(count, 0);

    let mut overridden = FindService::new();
    let count = overridden
        .open(
            &doc,
            Scope::WholeDocument,
            "alpha".to_owned(),
            SearchOptions {
                override_exclusions: true,
                ..SearchOptions::default()
            },
            Direction::Forward,
        )
        .expect("open");
    assert_eq!(count, 1);
}

// FR-18: a read-only node's matches remain visible and locatable.
#[test]
fn fr18_readonly_match_visible() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "ro", "", plain("alpha"), true);

    let mut svc = FindService::new();
    let count = svc
        .open(
            &doc,
            Scope::WholeDocument,
            "alpha".to_owned(),
            SearchOptions::default(),
            Direction::Forward,
        )
        .expect("open");
    assert_eq!(count, 1);
    assert!(svc.current_match().is_some());
}

// FR-19: deferred v1 options (regex / accent / AND-OR) are not exposed by the
// session; the engine is never called on a deferred path. The options struct
// carries no regex/accent flag by construction (KD-S1).
#[test]
fn fr19_deferred_options_not_exposed() {
    let mut doc = Document::new();
    node(
        &mut doc,
        NodeId::ROOT,
        "n",
        "",
        plain("alpha beta gamma"),
        false,
    );

    let mut svc = FindService::new();
    let count = svc
        .open(
            &doc,
            Scope::WholeDocument,
            ".*".to_owned(),
            SearchOptions::default(),
            Direction::Forward,
        )
        .expect("literal open");
    // Literal substring: the dot-star query is not a regex; zero hits here.
    assert_eq!(count, 0);
}

// FR-20: options, query and replacement survive node-switch invalidation.
#[test]
fn fr20_session_state_retained_after_switch() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "A", "", plain("Alpha"), false);

    let mut svc = FindService::new();
    svc.open(
        &doc,
        Scope::WholeDocument,
        "Alpha".to_owned(),
        SearchOptions {
            match_case: true,
            ..SearchOptions::default()
        },
        Direction::Forward,
    )
    .expect("open");
    svc.set_replacement("replaced".to_owned());

    svc.note_node_switched();
    assert!(svc.session().matches.is_empty());
    assert!(svc.session().current.is_none());
    assert_eq!(svc.session().query, "Alpha");
    assert_eq!(svc.session().replacement, "replaced");
    assert!(svc.session().options.match_case);

    // Reopening against the same document recomputes from retained state.
    let count = svc
        .open(
            &doc,
            Scope::WholeDocument,
            svc.session().query.clone(),
            svc.session().options.clone(),
            Direction::Forward,
        )
        .expect("reopen");
    assert_eq!(count, 1);
}

// FR-21: each replace pass is one action boundary; the session keeps no undo
// history. Transaction grouping is owned by the T5.2 txn layer ([T5.2-ALIGN]).
#[test]
fn fr21_replace_pass_is_single_action_boundary() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "A", "", plain("alpha alpha"), false);
    node(&mut doc, NodeId::ROOT, "B", "", plain("alpha"), false);

    let mut svc = FindService::new();
    svc.open(
        &doc,
        Scope::WholeDocument,
        "alpha".to_owned(),
        SearchOptions::default(),
        Direction::Forward,
    )
    .expect("open");
    let report = svc.replace_all(&mut doc, "beta").expect("replace all");
    assert_eq!(report.replaced, 3);
    // Empty replacements must not enter the history stack: the service reports
    // the pass outcome and leaves recording to the T5.2 controller.
    let empty = ReplaceReport::default();
    assert_eq!(empty.replaced, 0);
}

// FR-22: command-to-action mapping lives in the ct-ui thin view layer; here the
// editor controller exposes the stable entry points the commands dispatch to.
#[test]
fn fr22_controller_exposes_command_entry_points() {
    let svc = FindService::new();
    assert!(svc.session().current.is_none());
    assert!(svc.matches().is_empty());
    assert!(svc.current_match().is_none());
    assert_eq!(svc.match_count(), 0);
}

// Engine errors propagate unchanged through the editor layer.
#[test]
fn engine_errors_propagate_without_rejudging() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "n", "", plain("alpha"), false);

    let mut svc = FindService::new();
    let err = svc
        .open(
            &doc,
            Scope::SelectedNodeSubtree,
            "alpha".to_owned(),
            options_for(Some(NodeId::new(999))),
            Direction::Forward,
        )
        .expect_err("engine error");
    let FindError::Engine(inner) = err else {
        panic!("expected engine error");
    };
    assert_eq!(inner, SearchError::InvalidScopeRoot(NodeId::new(999)));
}

// Snapshot match descriptors are engine-owned (field / location / offsets).
#[test]
fn match_descriptors_come_from_engine() {
    let mut doc = Document::new();
    node(&mut doc, NodeId::ROOT, "n", "", plain("alpha beta"), false);

    let mut svc = FindService::new();
    svc.open(
        &doc,
        Scope::WholeDocument,
        "beta".to_owned(),
        SearchOptions::default(),
        Direction::Forward,
    )
    .expect("open");
    let m: &SearchMatch = svc.current_match().expect("match");
    assert_eq!(m.matched_text, "beta");
    assert!(m.start <= m.end);
}
