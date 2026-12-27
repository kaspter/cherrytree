//! Unit vectors for the T3.1 search / replace spec (spec §6, S-01 ~ S-50).

#![cfg(test)]

use ct_core::{
    AnchoredObject, Block, CodeBox, Document, EmbeddedFile, ImageAnchor, ImageLatex, ImagePng,
    Justification, NodeContent, NodeData, NodeId, SpanStyle, Table, TextSpan, Weight,
};

use crate::{
    MatchField, MatchLocation, SearchError, SearchOptions, count_matches, find_matches,
    replace_all, replace_one,
};

// ---------- helpers ----------

fn add_node(doc: &mut Document, name: &str, tags: &str, content: NodeContent) -> NodeId {
    let mut data = NodeData::new(name);
    data.tags = tags.to_owned();
    doc.create_node(NodeId::ROOT, data, content)
        .expect("create node")
}

fn add_child(doc: &mut Document, parent: NodeId, name: &str, content: NodeContent) -> NodeId {
    let data = NodeData::new(name);
    doc.create_node(parent, data, content)
        .expect("create child")
}

fn plain(text: &str) -> NodeContent {
    NodeContent::from_plain_text(text)
}

fn spans(spans: Vec<TextSpan>) -> NodeContent {
    NodeContent::from_parts(vec![Block::new(None, spans)], Vec::new())
}

fn plain_span(text: &str) -> TextSpan {
    TextSpan::plain(text)
}

fn bold() -> SpanStyle {
    let mut s = SpanStyle::plain();
    s.weight = Some(Weight::Heavy);
    s
}

fn codebox(offset: usize, text: &str) -> AnchoredObject {
    AnchoredObject::CodeBox(CodeBox {
        char_offset: offset,
        justification: Justification::Left,
        text: text.to_owned(),
        syntax: "plain-text".to_owned(),
        width: 200,
        height: 100,
        width_in_pixels: true,
        highlight_brackets: false,
        show_line_numbers: false,
    })
}

fn table(offset: usize, text: &str) -> AnchoredObject {
    AnchoredObject::TableHeavy(Table {
        char_offset: offset,
        justification: Justification::Left,
        text: text.to_owned(),
        col_min: 40,
        col_max: 105,
    })
}

fn image_png(offset: usize, link: &str) -> AnchoredObject {
    AnchoredObject::ImagePng(ImagePng {
        char_offset: offset,
        justification: Justification::Left,
        png: vec![1, 2, 3],
        link: link.to_owned(),
    })
}

fn embedded_file(offset: usize, file_name: &str) -> AnchoredObject {
    AnchoredObject::ImageEmbFile(EmbeddedFile {
        char_offset: offset,
        justification: Justification::Left,
        file_name: file_name.to_owned(),
        blob: b"data".to_vec(),
        time: 0,
    })
}

fn image_anchor(offset: usize, anchor_name: &str) -> AnchoredObject {
    AnchoredObject::ImageAnchor(ImageAnchor {
        char_offset: offset,
        justification: Justification::Left,
        anchor_name: anchor_name.to_owned(),
        state: ct_core::AnchorExpandedState::None,
    })
}

fn latex(offset: usize, latex: &str) -> AnchoredObject {
    AnchoredObject::ImageLatex(ImageLatex {
        char_offset: offset,
        justification: Justification::Left,
        latex: latex.to_owned(),
    })
}

fn fields(matches: &[crate::SearchMatch]) -> Vec<MatchField> {
    matches.iter().map(|m| m.field).collect()
}

// ---------- 6.1 field hits and toggles ----------

#[test]
fn s01_name_tags_content_all_hit_case_insensitive() {
    let mut doc = Document::new();
    add_node(&mut doc, "Alpha", "alpha", plain("Alpha"));
    let matches = find_matches(&doc, "Alpha", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 3);
    assert_eq!(
        fields(&matches),
        vec![MatchField::Content, MatchField::NodeName, MatchField::Tags]
    );
}

#[test]
fn s02_name_toggle_off_yields_no_match() {
    let mut doc = Document::new();
    add_node(&mut doc, "Alpha", "", plain("hello"));
    let opts = SearchOptions {
        match_name: false,
        ..Default::default()
    };
    assert!(find_matches(&doc, "Alpha", &opts).expect("find").is_empty());
}

#[test]
fn s03_tags_only_match() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "urgent, todo", plain("unrelated"));
    let opts = SearchOptions {
        match_name: false,
        match_content: false,
        ..Default::default()
    };
    let matches = find_matches(&doc, "urgent", &opts).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].field, MatchField::Tags);
    assert_eq!(matches[0].location, MatchLocation::Metadata);
    assert_eq!(matches[0].matched_text, "urgent");
}

#[test]
fn s04_content_toggle_off_yields_no_match() {
    let mut doc = Document::new();
    add_node(
        &mut doc,
        "n",
        "",
        spans(vec![plain_span("foo"), plain_span("bar")]),
    );
    let opts = SearchOptions {
        match_content: false,
        ..Default::default()
    };
    assert!(find_matches(&doc, "foo", &opts).expect("find").is_empty());
}

#[test]
fn s05_tag_field_is_independent() {
    let mut doc = Document::new();
    add_node(&mut doc, "Alpha", "bravo", plain("charlie"));
    let matches = find_matches(&doc, "bravo", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].field, MatchField::Tags);
}

#[test]
fn s06_preorder_selects_only_hitting_node() {
    let mut doc = Document::new();
    let a = add_node(&mut doc, "A", "", plain("needle"));
    add_node(&mut doc, "B", "", plain("no hit"));
    let matches = find_matches(&doc, "needle", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].node_id, a);
}

// ---------- 6.2 case and boundaries ----------

#[test]
fn s07_case_insensitive_prefix_hit() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("CherryTree"));
    let matches = find_matches(&doc, "cherry", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    // "cherry" is 6 scalars; spec §6.1 row S-07 prints [0,5) as a length typo.
    assert_eq!((matches[0].start, matches[0].end), (0, 6));
}

#[test]
fn s08_case_sensitive_yields_none() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("CherryTree"));
    let opts = SearchOptions {
        match_case: true,
        ..Default::default()
    };
    assert!(
        find_matches(&doc, "cherry", &opts)
            .expect("find")
            .is_empty()
    );
}

#[test]
fn s09_cyrillic_case_insensitive() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("Привет"));
    let matches = find_matches(&doc, "ПРИВЕТ", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
}

#[test]
fn s10_whole_word_hit_on_space_boundary() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("foo bar"));
    let opts = SearchOptions {
        whole_word: true,
        ..Default::default()
    };
    let matches = find_matches(&doc, "foo", &opts).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!((matches[0].start, matches[0].end), (0, 3));
}

#[test]
fn s11_whole_word_rejects_alnum_right() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("foobar"));
    let opts = SearchOptions {
        whole_word: true,
        ..Default::default()
    };
    assert!(find_matches(&doc, "foo", &opts).expect("find").is_empty());
}

#[test]
fn s12_whole_word_hyphen_boundary() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("foo-bar"));
    let opts = SearchOptions {
        whole_word: true,
        ..Default::default()
    };
    let matches = find_matches(&doc, "foo", &opts).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!((matches[0].start, matches[0].end), (0, 3));
}

#[test]
fn s13_whole_word_after_cjk_space() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("中文 foo"));
    let opts = SearchOptions {
        whole_word: true,
        ..Default::default()
    };
    let matches = find_matches(&doc, "foo", &opts).expect("find");
    assert_eq!(matches.len(), 1);
}

#[test]
fn s14_start_word_emoji_left_boundary() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("emoji✅foo"));
    let opts = SearchOptions {
        start_word: true,
        ..Default::default()
    };
    let matches = find_matches(&doc, "foo", &opts).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!((matches[0].start, matches[0].end), (6, 9));
}

#[test]
fn s15_start_word_space_left() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("foo bar"));
    let opts = SearchOptions {
        start_word: true,
        ..Default::default()
    };
    let matches = find_matches(&doc, "bar", &opts).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!((matches[0].start, matches[0].end), (4, 7));
}

// ---------- 6.3 empty query / specials / no hit ----------

#[test]
fn s16_empty_query_is_error() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("x"));
    assert!(find_matches(&doc, "", &SearchOptions::default()).is_err());
    assert!(count_matches(&doc, "", &SearchOptions::default()).is_err());
}

#[test]
fn s17_dot_is_literal() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("a.b*c"));
    let matches = find_matches(&doc, ".", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].matched_text, ".");
}

#[test]
fn s18_star_is_literal() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("a*b"));
    let matches = find_matches(&doc, "*", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].matched_text, "*");
}

#[test]
fn s19_no_hit_count_is_zero() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("hello"));
    let matches = find_matches(&doc, "xyz", &SearchOptions::default()).expect("find");
    assert!(matches.is_empty());
    assert_eq!(
        count_matches(&doc, "xyz", &SearchOptions::default()).expect("count"),
        0
    );
}

#[test]
fn s20_empty_content_only_name_hits() {
    let mut doc = Document::new();
    add_node(&mut doc, "x", "", NodeContent::default());
    let matches = find_matches(&doc, "x", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].field, MatchField::NodeName);
}

// ---------- 6.4 rich text, spans, multibyte ----------

#[test]
fn s21_cross_span_content_match() {
    let mut doc = Document::new();
    add_node(
        &mut doc,
        "n",
        "",
        spans(vec![TextSpan::new("ab", bold()), plain_span("cd")]),
    );
    let matches = find_matches(&doc, "bc", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].field, MatchField::Content);
    assert_eq!((matches[0].start, matches[0].end), (1, 3));
    assert_eq!(
        matches[0].location,
        MatchLocation::Content {
            block: 0,
            span: 0,
            span_start: 1
        }
    );
}

#[test]
fn s22_cross_span_replace_keeps_first_style() {
    let mut doc = Document::new();
    let node = add_node(
        &mut doc,
        "n",
        "",
        spans(vec![TextSpan::new("ab", bold()), plain_span("cd")]),
    );
    let matches = find_matches(&doc, "bc", &SearchOptions::default()).expect("find");
    let report = replace_all(&mut doc, "bc", "X", &SearchOptions::default()).expect("replace");
    assert_eq!(report.replaced, 1);
    let content = &doc.node(node).expect("node").content;
    assert_eq!(content.plain_text(), "aXd");
    assert_eq!(content.blocks[0].spans.len(), 2);
    assert_eq!(content.blocks[0].spans[0].text, "aX");
    assert!(content.blocks[0].spans[0].style.weight.is_some());
    assert_eq!(content.blocks[0].spans[1].text, "d");
    let _ = matches;
}

#[test]
fn s23_single_span_replace_keeps_style() {
    let mut doc = Document::new();
    let node = add_node(
        &mut doc,
        "n",
        "",
        spans(vec![TextSpan::new("abcde", bold())]),
    );
    replace_all(&mut doc, "bc", "XY", &SearchOptions::default()).expect("replace");
    let span = &doc.node(node).expect("node").content.blocks[0].spans[0];
    assert_eq!(span.text, "aXYde");
    assert!(span.style.weight.is_some());
}

#[test]
fn s24_multibyte_scalar_offsets() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", spans(vec![plain_span("中文ABC")]));
    let matches = find_matches(&doc, "ABC", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!((matches[0].start, matches[0].end), (2, 5));
    assert_eq!(matches[0].matched_text, "ABC");
}

#[test]
fn s25_non_overlapping_scan() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("aaa"));
    let matches = find_matches(&doc, "aa", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!((matches[0].start, matches[0].end), (0, 2));
}

#[test]
fn s26_repeated_non_overlapping_matches() {
    let mut doc = Document::new();
    add_node(&mut doc, "n", "", plain("ababab"));
    let matches = find_matches(&doc, "ab", &SearchOptions::default()).expect("find");
    assert_eq!(
        matches.iter().map(|m| (m.start, m.end)).collect::<Vec<_>>(),
        vec![(0, 2), (2, 4), (4, 6)]
    );
}

#[test]
fn s27_span_link_target_matches_separately() {
    let mut doc = Document::new();
    let mut link_span = plain_span("foo");
    link_span.style.link = Some("webs http://a.com".to_owned());
    add_node(&mut doc, "n", "", spans(vec![link_span, plain_span("bar")]));
    let matches = find_matches(&doc, "a.com", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].field, MatchField::LinkTarget);
}

// ---------- 6.5 anchored objects ----------

#[test]
fn s28_codebox_text_match() {
    let mut doc = Document::new();
    let content = NodeContent::from_parts(Vec::new(), vec![codebox(0, "fn main()")]);
    add_node(&mut doc, "n", "", content);
    let matches = find_matches(&doc, "main", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].field, MatchField::CodeBoxText);
    assert_eq!(
        matches[0].location,
        MatchLocation::Anchor {
            anchor_index: 0,
            cell_idx: None
        }
    );
}

#[test]
fn s29_table_raw_text_match() {
    let mut doc = Document::new();
    let content = NodeContent::from_parts(
        Vec::new(),
        vec![table(0, "<table><tr><td>alpha</td></tr></table>")],
    );
    add_node(&mut doc, "n", "", content);
    let matches = find_matches(&doc, "alpha", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].field, MatchField::TableRawText);
}

#[test]
fn s30_embedded_file_name_match() {
    let mut doc = Document::new();
    let content = NodeContent::from_parts(Vec::new(), vec![embedded_file(0, "report.pdf")]);
    add_node(&mut doc, "n", "", content);
    let matches = find_matches(&doc, "report", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].field, MatchField::EmbeddedFileName);
}

#[test]
fn s31_image_anchor_name_match() {
    let mut doc = Document::new();
    let content = NodeContent::from_parts(Vec::new(), vec![image_anchor(0, "h1-1")]);
    add_node(&mut doc, "n", "", content);
    let matches = find_matches(&doc, "h1", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].field, MatchField::ImageAnchorName);
}

#[test]
fn s32_latex_is_not_searched() {
    let mut doc = Document::new();
    let content = NodeContent::from_parts(Vec::new(), vec![latex(0, "x^2")]);
    add_node(&mut doc, "n", "", content);
    assert!(
        find_matches(&doc, "x", &SearchOptions::default())
            .expect("find")
            .is_empty()
    );
}

#[test]
fn s33_image_png_link_target_match() {
    let mut doc = Document::new();
    let content = NodeContent::from_parts(Vec::new(), vec![image_png(0, "webs http://x.com/q")]);
    add_node(&mut doc, "n", "", content);
    let matches = find_matches(&doc, "x.com", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].field, MatchField::ImagePngLinkTarget);
}

#[test]
fn s34_codebox_replace_keeps_anchor_offset() {
    let mut doc = Document::new();
    let content = NodeContent::from_parts(Vec::new(), vec![codebox(0, "alpha beta")]);
    let node = add_node(&mut doc, "n", "", content);
    let report =
        replace_all(&mut doc, "alpha", "omega", &SearchOptions::default()).expect("replace");
    assert_eq!(report.replaced, 1);
    let anchor = &doc.node(node).expect("node").content.anchors[0];
    match anchor {
        ct_core::AnchoredObject::CodeBox(codebox) => assert_eq!(codebox.text, "omega beta"),
        _ => panic!("codebox expected"),
    }
    assert_eq!(anchor.char_offset(), 0);
}

// ---------- 6.6 scope / exclusions / readonly / shared ----------

#[test]
fn s35_scope_root_covers_subtree() {
    let mut doc = Document::new();
    let a = add_node(&mut doc, "A", "", plain("hit"));
    add_child(&mut doc, a, "B", plain("hit"));
    add_node(&mut doc, "C", "", plain("hit"));
    let opts = SearchOptions {
        scope_root: Some(a),
        ..Default::default()
    };
    let matches = find_matches(&doc, "hit", &opts).expect("find");
    assert_eq!(matches.len(), 2);
}

#[test]
fn s36_exclude_me_skips_node() {
    let mut doc = Document::new();
    let mut data = NodeData::new("A");
    data.exclude_me_from_search = true;
    doc.create_node(NodeId::ROOT, data, plain("hit"))
        .expect("node");
    assert!(
        find_matches(&doc, "hit", &SearchOptions::default())
            .expect("find")
            .is_empty()
    );
}

#[test]
fn s37_exclude_children_skips_descendants_only() {
    let mut doc = Document::new();
    let mut data = NodeData::new("A");
    data.exclude_children_from_search = true;
    let a = doc
        .create_node(NodeId::ROOT, data, plain("hit"))
        .expect("node");
    add_child(&mut doc, a, "B", plain("hit"));
    let matches = find_matches(&doc, "hit", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].node_id, a);
}

#[test]
fn s38_override_exclusions_recovers_descendants() {
    let mut doc = Document::new();
    let mut data = NodeData::new("A");
    data.exclude_children_from_search = true;
    let a = doc
        .create_node(NodeId::ROOT, data, plain("hit"))
        .expect("node");
    add_child(&mut doc, a, "B", plain("hit"));
    let opts = SearchOptions {
        override_exclusions: true,
        ..Default::default()
    };
    let matches = find_matches(&doc, "hit", &opts).expect("find");
    assert_eq!(matches.len(), 2);
}

#[test]
fn s39_readonly_node_find_hits_but_replace_skips() {
    let mut doc = Document::new();
    let mut data = NodeData::new("ro");
    data.is_readonly = true;
    let node = doc
        .create_node(NodeId::ROOT, data, plain("hit"))
        .expect("node");
    let matches = find_matches(&doc, "hit", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
    let report = replace_all(&mut doc, "hit", "miss", &SearchOptions::default()).expect("replace");
    assert_eq!(report.skipped_readonly, 1);
    assert_eq!(report.replaced, 0);
    assert_eq!(doc.node(node).expect("node").content.plain_text(), "hit");
}

#[test]
fn s40_shared_node_resolves_to_master_text() {
    let mut doc = Document::new();
    let master = add_node(&mut doc, "Master", "", plain("master body"));
    let copy = add_node(&mut doc, "Copy", "", NodeContent::default());
    doc.node_mut(copy).expect("copy").shared_master_id = Some(master);

    let name_hits = find_matches(&doc, "Master", &SearchOptions::default()).expect("find");
    assert!(
        name_hits
            .iter()
            .any(|m| m.node_id == copy && m.field == MatchField::NodeName)
    );

    let body_hits = find_matches(&doc, "master body", &SearchOptions::default()).expect("find");
    assert!(
        body_hits
            .iter()
            .any(|m| m.node_id == copy && m.field == MatchField::Content)
    );
}

#[test]
fn s41_invalid_scope_root_is_error() {
    let mut doc = Document::new();
    add_node(&mut doc, "A", "", plain("hit"));
    let opts = SearchOptions {
        scope_root: Some(NodeId::new(99)),
        ..Default::default()
    };
    assert!(find_matches(&doc, "hit", &opts).is_err());
}

// ---------- 6.7 replacement outcomes ----------

#[test]
fn s42_node_name_multiple_replacements() {
    let mut doc = Document::new();
    let node = add_node(&mut doc, "alpha-alpha", "", NodeContent::default());
    let report =
        replace_all(&mut doc, "alpha", "omega", &SearchOptions::default()).expect("replace");
    assert_eq!(report.replaced, 2);
    assert_eq!(doc.node(node).expect("node").data.name, "omega-omega");
}

#[test]
fn s43_growing_replace_shifts_anchors_after_end() {
    let mut doc = Document::new();
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![plain_span("abc")])],
        vec![image_anchor(3, "h")],
    );
    let node = add_node(&mut doc, "n", "", content);
    replace_all(&mut doc, "ab", "xyz", &SearchOptions::default()).expect("replace");
    let entry = doc.node(node).expect("node");
    assert_eq!(entry.content.plain_text(), "xyzc");
    assert_eq!(entry.content.anchors[0].char_offset(), 4);
}

#[test]
fn s44_shrinking_replace_clamps_anchor_offset() {
    let mut doc = Document::new();
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![plain_span("abc")])],
        vec![image_anchor(2, "h")],
    );
    let node = add_node(&mut doc, "n", "", content);
    replace_all(&mut doc, "abc", "x", &SearchOptions::default()).expect("replace");
    let entry = doc.node(node).expect("node");
    assert_eq!(entry.content.plain_text(), "x");
    assert_eq!(entry.content.anchors[0].char_offset(), 1);
}

#[test]
fn s45_empty_replace_deletes_and_prunes() {
    let mut doc = Document::new();
    let node = add_node(&mut doc, "n", "", plain("abc"));
    replace_all(&mut doc, "b", "", &SearchOptions::default()).expect("replace");
    let content = &doc.node(node).expect("node").content;
    assert_eq!(content.plain_text(), "ac");
    assert!(
        content
            .blocks
            .iter()
            .all(|b| b.spans.iter().all(|s| !s.text.is_empty()))
    );
}

#[test]
fn s46_webs_link_target_replace_enabled() {
    let mut doc = Document::new();
    let mut link_span = plain_span("foo");
    link_span.style.link = Some("webs http://a.com".to_owned());
    let node = add_node(&mut doc, "n", "", spans(vec![link_span]));
    let opts = SearchOptions {
        replace_in_link_targets: true,
        ..Default::default()
    };
    let report = replace_all(&mut doc, "a.com", "b.com", &opts).expect("replace");
    assert_eq!(report.replaced, 1);
    let link = doc.node(node).expect("node").content.blocks[0].spans[0]
        .style
        .link
        .clone()
        .expect("link");
    assert_eq!(link, "webs http://b.com");
}

#[test]
fn s47_link_target_replace_disabled_skips() {
    let mut doc = Document::new();
    let mut link_span = plain_span("foo");
    link_span.style.link = Some("webs http://a.com".to_owned());
    let node = add_node(&mut doc, "n", "", spans(vec![link_span]));
    let report =
        replace_all(&mut doc, "a.com", "b.com", &SearchOptions::default()).expect("replace");
    assert_eq!(report.skipped_unsupported, 1);
    assert_eq!(report.replaced, 0);
    let link = &doc.node(node).expect("node").content.blocks[0].spans[0]
        .style
        .link;
    assert_eq!(link.as_deref(), Some("webs http://a.com"));
}

#[test]
fn s48_file_link_target_is_not_replaced() {
    let mut doc = Document::new();
    let mut link_span = plain_span("foo");
    link_span.style.link = Some("file L2V0Yw==".to_owned());
    let node = add_node(&mut doc, "n", "", spans(vec![link_span]));
    let report = replace_all(&mut doc, "etc", "var", &SearchOptions::default()).expect("replace");
    assert_eq!(report.skipped_unsupported, 1);
    assert_eq!(report.replaced, 0);
    let link = &doc.node(node).expect("node").content.blocks[0].spans[0]
        .style
        .link;
    assert_eq!(link.as_deref(), Some("file L2V0Yw=="));
}

#[test]
fn s49_replaced_text_is_searchable_again() {
    let mut doc = Document::new();
    let content = NodeContent::from_parts(vec![Block::new(None, vec![plain_span("abc")])], vec![]);
    add_node(&mut doc, "n", "", content);
    replace_all(&mut doc, "ab", "xyz", &SearchOptions::default()).expect("replace");
    let matches = find_matches(&doc, "xyz", &SearchOptions::default()).expect("find");
    assert_eq!(matches.len(), 1);
}

#[test]
fn s50_tags_are_not_replaced() {
    let mut doc = Document::new();
    let node = add_node(&mut doc, "n", "alpha", NodeContent::default());
    let report = replace_all(&mut doc, "alpha", "x", &SearchOptions::default()).expect("replace");
    assert_eq!(report.skipped_unsupported, 1);
    assert_eq!(report.replaced, 0);
    assert_eq!(doc.node(node).expect("node").data.tags, "alpha");
}

// ---------- replace_one contract ----------

#[test]
fn replace_one_happy_path_and_error_contracts() {
    let mut doc = Document::new();
    let node = add_node(&mut doc, "alpha-alpha", "", plain("x"));
    let matches = find_matches(&doc, "alpha", &SearchOptions::default()).expect("find");
    let report = replace_one(
        &mut doc,
        "alpha",
        "omega",
        &matches[0],
        &SearchOptions::default(),
    )
    .expect("replace");
    assert_eq!(report.replaced, 1);
    // Name replacement rewrites every non-overlapping occurrence in the name
    // (spec §4.1), so both `alpha` tokens are rewritten.
    assert_eq!(doc.node(node).expect("node").data.name, "omega-omega");

    // Match on a missing node id resolves to MatchNotFound.
    let ghost = crate::SearchMatch {
        node_id: NodeId::new(99),
        field: MatchField::NodeName,
        start: 0,
        end: 1,
        matched_text: "x".to_owned(),
        location: MatchLocation::Metadata,
        line: None,
    };
    assert!(replace_one(&mut doc, "x", "y", &ghost, &SearchOptions::default()).is_err());

    // Tags are not replaceable.
    let mut tag_doc = Document::new();
    let tag_node = add_node(&mut tag_doc, "n", "alpha", NodeContent::default());
    let tag_matches = find_matches(&tag_doc, "alpha", &SearchOptions::default()).expect("find");
    let tag_match = tag_matches
        .iter()
        .find(|m| m.field == MatchField::Tags)
        .expect("tag match")
        .clone();
    assert!(
        replace_one(
            &mut tag_doc,
            "alpha",
            "x",
            &tag_match,
            &SearchOptions::default()
        )
        .is_err()
    );
    assert_eq!(tag_doc.node(tag_node).expect("node").data.tags, "alpha");

    // Readonly node returns NodeReadOnly.
    let mut ro_doc = Document::new();
    let mut data = NodeData::new("ro");
    data.is_readonly = true;
    let ro_node = ro_doc
        .create_node(NodeId::ROOT, data, plain("hit"))
        .expect("node");
    let ro_matches = find_matches(&ro_doc, "hit", &SearchOptions::default()).expect("find");
    let ro_match = ro_matches.into_iter().next().expect("ro match");
    assert!(
        replace_one(
            &mut ro_doc,
            "hit",
            "x",
            &ro_match,
            &SearchOptions::default()
        )
        .is_err()
    );
    assert_eq!(
        ro_doc.node(ro_node).expect("node").content.plain_text(),
        "hit"
    );
}

// ---------- MAJOR-1 shared master resolution (C review) ----------

#[test]
fn s51_shared_master_exclusion_blocks_alias() {
    let mut doc = Document::new();
    let mut master_data = NodeData::new("Master");
    master_data.exclude_me_from_search = true;
    let master = doc
        .create_node(NodeId::ROOT, master_data, plain("master body"))
        .expect("master");
    let copy = add_node(&mut doc, "Copy", "", NodeContent::default());
    doc.node_mut(copy).expect("copy").shared_master_id = Some(master);

    let matches = find_matches(&doc, "master", &SearchOptions::default()).expect("find");
    assert!(matches.is_empty());
}

#[test]
fn s52_shared_master_readonly_blocks_alias_replace() {
    let mut doc = Document::new();
    let mut master_data = NodeData::new("ro");
    master_data.is_readonly = true;
    let master = doc
        .create_node(NodeId::ROOT, master_data, plain("hit"))
        .expect("master");
    let copy = add_node(&mut doc, "Copy", "", NodeContent::default());
    doc.node_mut(copy).expect("copy").shared_master_id = Some(master);

    let matches = find_matches(&doc, "hit", &SearchOptions::default()).expect("find");
    assert!(!matches.is_empty());
    let report = replace_all(&mut doc, "hit", "x", &SearchOptions::default()).expect("replace");
    // Master and alias each surface one match; both resolve to the readonly
    // master and are counted as skipped per match (spec §4.4).
    assert_eq!(report.skipped_readonly, matches.len());
    assert_eq!(report.replaced, 0);
    assert_eq!(
        doc.node(master).expect("master").content.plain_text(),
        "hit"
    );
}

#[test]
fn s53_shared_name_replace_writes_back_to_master() {
    let mut doc = Document::new();
    let master = add_node(&mut doc, "alpha", "", NodeContent::default());
    let copy = add_node(&mut doc, "Copy", "", NodeContent::default());
    doc.node_mut(copy).expect("copy").shared_master_id = Some(master);

    let matches = find_matches(&doc, "alpha", &SearchOptions::default()).expect("find");
    let m = matches
        .iter()
        .find(|x| x.node_id == copy && x.field == MatchField::NodeName)
        .expect("copy name match");
    replace_one(&mut doc, "alpha", "omega", m, &SearchOptions::default()).expect("replace");

    assert_eq!(doc.node(master).expect("master").data.name, "omega");
    assert_eq!(doc.node(copy).expect("copy").data.name, "Copy");
}

#[test]
fn s54_shared_content_replace_writes_back_to_master() {
    let mut doc = Document::new();
    let master = add_node(&mut doc, "m", "", plain("alpha body"));
    let copy = add_node(&mut doc, "c", "", NodeContent::default());
    doc.node_mut(copy).expect("copy").shared_master_id = Some(master);

    let matches = find_matches(&doc, "alpha", &SearchOptions::default()).expect("find");
    let m = matches
        .iter()
        .find(|x| x.node_id == copy && x.field == MatchField::Content)
        .expect("copy body match");
    replace_one(&mut doc, "alpha", "omega", m, &SearchOptions::default()).expect("replace");

    assert_eq!(
        doc.node(master).expect("master").content.plain_text(),
        "omega body"
    );
    assert_eq!(doc.node(copy).expect("copy").content.plain_text(), "");
}

// ---------- MINOR-1 match_content gating of anchors ----------

#[test]
fn s55_match_content_off_skips_anchor_objects_and_links() {
    let mut doc = Document::new();
    let mut link_span = plain_span("foo");
    link_span.style.link = Some("webs http://alpha.com".to_owned());
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![plain_span("plain"), link_span])],
        vec![
            codebox(0, "codebox alpha"),
            table(12, "<row>alpha</row>"),
            image_png(16, "webs http://alpha.com"),
            embedded_file(20, "alpha.dat"),
            image_anchor(24, "alpha-anchor"),
        ],
    );
    add_node(&mut doc, "n", "", content);

    let opts = SearchOptions {
        match_name: false,
        match_tags: false,
        match_content: false,
        ..Default::default()
    };
    let matches = find_matches(&doc, "alpha", &opts).expect("find");
    assert!(matches.is_empty());
}

// ---------- MINOR-3 / MINOR-5 link guard and error field ----------

#[test]
fn s56_image_png_unsupported_error_carries_image_field() {
    let mut doc = Document::new();
    let content = NodeContent::from_parts(
        vec![Block::new(None, vec![plain_span("x")])],
        vec![image_png(0, "file L2V0Yw==")],
    );
    add_node(&mut doc, "n", "", content);
    let opts = SearchOptions {
        replace_in_link_targets: true,
        ..Default::default()
    };
    let matches = find_matches(&doc, "etc", &opts).expect("find");
    let m = matches
        .iter()
        .find(|x| x.field == MatchField::ImagePngLinkTarget)
        .expect("png match");
    let err = replace_one(&mut doc, "etc", "var", m, &opts).expect_err("expected unsupported");
    assert_eq!(
        err,
        SearchError::ReplaceUnsupported(MatchField::ImagePngLinkTarget)
    );
}

#[test]
fn s57_out_of_range_span_location_returns_match_not_found() {
    let mut doc = Document::new();
    let node = add_node(&mut doc, "n", "", spans(vec![plain_span("foo")]));
    let m = crate::SearchMatch {
        node_id: node,
        field: MatchField::LinkTarget,
        start: 0,
        end: 1,
        matched_text: "x".to_owned(),
        location: MatchLocation::Content {
            block: 9,
            span: 9,
            span_start: 0,
        },
        line: None,
    };
    let opts = SearchOptions {
        replace_in_link_targets: true,
        ..Default::default()
    };
    let err = replace_one(&mut doc, "x", "y", &m, &opts).expect_err("expected not found");
    assert_eq!(err, SearchError::MatchNotFound);
}

// ---------- MINOR-4 count path parity ----------

#[test]
fn s58_count_matches_equals_find_length() {
    let mut doc = Document::new();
    add_node(&mut doc, "alpha", "alpha", plain("alpha alpha"));
    let opts = SearchOptions::default();
    let found = find_matches(&doc, "alpha", &opts).expect("find");
    assert_eq!(
        count_matches(&doc, "alpha", &opts).expect("count"),
        found.len()
    );
}
