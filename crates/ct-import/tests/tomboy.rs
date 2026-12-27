//! T3.5.4 Tomboy/Gnote importer synthetic vectors.
#![forbid(unsafe_code)]

mod common;

use ct_core::{NodeId, Weight};
use ct_import::{ImportError, import_tomboy};

#[test]
fn minimal_note() {
    let note = concat!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
        "<note version=\"0.3\">\n",
        "  <title>Harmless Meeting Note</title>\n",
        "  <tags><tag></tag></tags>\n",
        "  <text><note-content version=\"0.1\">This is a normal looking note.</note-content></text>\n",
        "</note>"
    );
    let result = import_tomboy(&common::write_tmp("min.note", note)).expect("import");
    assert_eq!(result.node_count, 1);
    let id = result.document.tree.children_of(NodeId::ROOT).unwrap()[0];
    let entry = result.document.node(id).unwrap();
    assert_eq!(entry.data.name, "Harmless Meeting Note");
    assert_eq!(
        common::plain_text(&result.document, id),
        "This is a normal looking note."
    );
}

#[test]
fn styled_spans_and_links() {
    let note = concat!(
        "<note><title>Styled</title><tags><tag></tag></tags>",
        "<text><note-content>",
        "<bold>Bold</bold><i>Ital</i>",
        "<link:url>https://x.com</link:url>",
        "<link:internal>Sub</link:internal>",
        "</note-content></text></note>"
    );
    let result = import_tomboy(&common::write_tmp("styled.note", note)).expect("import");
    let id = result.document.tree.children_of(NodeId::ROOT).unwrap()[0];
    let links = common::node_links(&result.document, id);
    assert!(links.contains(&"webs https://x.com".to_owned()));
    // The unresolved internal link is downgraded to plain text (spec §4.5) and
    // reported via a warning rather than kept as an unresolved internal link.
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.kind == "unresolved_internal_link")
    );
}

#[test]
fn missing_title_defaults_to_question_marks() {
    let note =
        "<note><tags><tag></tag></tags><text><note-content>body</note-content></text></note>";
    let result = import_tomboy(&common::write_tmp("notitle.note", note)).expect("import");
    let id = result.document.tree.children_of(NodeId::ROOT).unwrap()[0];
    assert_eq!(result.document.node(id).unwrap().data.name, "???");
}

#[test]
fn notebook_tag_creates_parent() {
    let note = concat!(
        "<note><title>Under Notebook</title>",
        "<tags><tag>system:notebook:Work</tag></tags>",
        "<text><note-content>body</note-content></text></note>"
    );
    let result = import_tomboy(&common::write_tmp("notebook.note", note)).expect("import");
    assert_eq!(result.node_count, 2);
    let parent = common::child_by_name(&result.document, NodeId::ROOT, "Work").unwrap();
    let child = common::child_by_name(&result.document, parent, "Under Notebook").unwrap();
    assert_eq!(common::plain_text(&result.document, child), "body");
}

#[test]
fn template_note_is_skipped() {
    let title = "My Personal Notebook Template"; // > 18 chars, template suffix
    let note = format!(
        "<note><title>{title}</title><tags><tag></tag></tags><text><note-content>body</note-content></text></note>"
    );
    let result = import_tomboy(&common::write_tmp("template.note", &note)).expect("import");
    assert_eq!(result.node_count, 0);
}

#[test]
fn malformed_xml_is_invalid_data() {
    let err = import_tomboy(&common::write_tmp("bad.note", "<note><title>x</unclosed>"))
        .expect_err("must fail");
    assert!(matches!(err, ImportError::InvalidData { .. }));
}

#[test]
fn missing_note_content_is_invalid_data() {
    let note = "<note><title>NoBody</title><tags><tag></tag></tags></note>";
    let err = import_tomboy(&common::write_tmp("nobody.note", note)).expect_err("must fail");
    assert!(matches!(err, ImportError::InvalidData { .. }));
}

/// M2 regression: nested `<italic>` inside `<bold>` keeps both parent and child
/// styles; the outer text outside the inner tag keeps the inherited bold.
#[test]
fn nested_styles_accumulate() {
    let note = concat!(
        "<note><title>Nest</title><tags><tag></tag></tags>",
        "<text><note-content><bold>ab <italic>cd</italic> ef</bold></note-content></text></note>"
    );
    let result = import_tomboy(&common::write_tmp("nest.note", note)).expect("import");
    let id = result.document.tree.children_of(NodeId::ROOT).unwrap()[0];
    let spans = common::node_spans(&result.document, id);
    let mid = spans
        .iter()
        .find(|(t, _)| t.contains("cd"))
        .expect("cd span");
    assert_eq!(mid.1.weight, Some(Weight::Heavy), "lost bold: {spans:?}");
    assert!(mid.1.italic, "lost italic: {spans:?}");
    for (t, style) in &spans {
        if t.contains("ab") || t.contains("ef") {
            assert_eq!(
                style.weight,
                Some(Weight::Heavy),
                "{t:?} lost bold: {spans:?}"
            );
            assert!(!style.italic, "{t:?} wrongly italic: {spans:?}");
        }
    }
}
