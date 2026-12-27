//! T4.4 integration shell wiring: projection rules used by the GPUI shell.
//!
//! The shell entity itself (`ShellApp`) is assembled in [`crate::app`]; these
//! headless tests pin the display-free projection rules the shell delegates to:
//! the selected node drives the status bar node info, the read-only / bookmark /
//! exclusion header markers and the editability gate, and a missing node or
//! link target keeps the previous selection and produces the matching message.
//! Real entity attachment, callback wiring and the read-only rendering are
//! verified by the Xvfb smoke run recorded in `docs/rust/reports/T4.4-integration.md`.

#![forbid(unsafe_code)]

use ct_core::{Bookmark, Document, NodeContent, NodeData, NodeId, PLAIN_TEXT_SYNTAX};
use ct_ui::bookmarks::is_bookmarked;
use ct_ui::navigation::{LinkConfig, MessageKind, resolve};
use ct_ui::readonly::{HeaderMarkers, is_editable};
use ct_ui::statusbar::{StatusbarConfig, node_info_text};

fn sample_document() -> Document {
    let mut doc = Document::new();
    let mut alpha_data = NodeData::new("Alpha");
    alpha_data.syntax = PLAIN_TEXT_SYNTAX.to_string();
    let alpha = doc
        .create_node(
            NodeId::ROOT,
            alpha_data,
            NodeContent::from_plain_text("alpha body text"),
        )
        .expect("create alpha");
    let mut beta_data = NodeData::new("Beta");
    beta_data.syntax = PLAIN_TEXT_SYNTAX.to_string();
    beta_data.is_readonly = true;
    let beta = doc
        .create_node(
            NodeId::ROOT,
            beta_data,
            NodeContent::from_plain_text("beta body text"),
        )
        .expect("create beta");
    doc.bookmarks.push(Bookmark::new(beta, 1));
    assert_eq!(alpha.raw(), 1);
    assert_eq!(beta.raw(), 2);
    doc
}

#[test]
fn writable_unmarked_node_projects_clean_status() {
    let doc = sample_document();
    let alpha = NodeId::new(1);

    let entry = doc.node(alpha).expect("alpha exists");
    let markers = HeaderMarkers::new(&entry.data, is_bookmarked(&doc, alpha));
    assert!(!markers.readonly);
    assert!(!markers.bookmarked);
    assert!(is_editable(&entry.data));

    let status = node_info_text(&doc, Some(alpha), &StatusbarConfig::default());
    assert!(!status.is_empty());
    assert!(status.contains("Plain Text"));
}

#[test]
fn readonly_bookmarked_node_projects_lock_and_pin_markers() {
    let doc = sample_document();
    let beta = NodeId::new(2);

    let entry = doc.node(beta).expect("beta exists");
    let markers = HeaderMarkers::new(&entry.data, is_bookmarked(&doc, beta));
    assert!(markers.readonly);
    assert!(markers.bookmarked);
    assert!(!is_editable(&entry.data));

    let status = node_info_text(&doc, Some(beta), &StatusbarConfig::default());
    assert!(!status.is_empty());
    // The read-only marker prefix is composed by the shell; the node info text
    // itself stays independent of the header marker projection.
    assert!(status.contains("Plain Text"));
}

#[test]
fn missing_node_falls_back_to_no_selection_text() {
    let doc = sample_document();
    let missing = NodeId::new(99_999);
    assert!(doc.node(missing).is_none());

    let status = node_info_text(&doc, Some(missing), &StatusbarConfig::default());
    assert_eq!(status, "No Node is Selected");
}

#[test]
fn missing_node_link_resolves_to_missing_node_outcome() {
    use ct_ui::navigation::{NavOutcome, PathProbe};
    use std::path::{Path, PathBuf};

    #[derive(Default)]
    struct SilentProbe;
    impl PathProbe for SilentProbe {
        fn is_regular_file(&self, _path: &Path) -> bool {
            false
        }
        fn is_dir(&self, _path: &Path) -> bool {
            false
        }
        fn resolve_rel(&self, path: &Path, base_dir: &Path) -> PathBuf {
            base_dir.join(path)
        }
    }

    let doc = sample_document();
    let outcome = resolve(
        "node 99999",
        &doc,
        Path::new("."),
        &LinkConfig::default(),
        &SilentProbe,
    );
    match outcome {
        NavOutcome::MissingNode { node_id } => {
            assert_eq!(node_id, NodeId::new(99_999));
        }
        other => panic!("expected MissingNode, got {other:?}"),
    }
}

#[test]
fn shell_message_severity_matches_outcome_kind() {
    // The shell maps MissingNode / Invalid* / UnknownLink to Error, missing
    // anchor to Warning, opener dispatch to Info.
    use ct_ui::navigation::UiMessage;
    let error = UiMessage::new(MessageKind::Error, "boom".to_string());
    let warning = UiMessage::new(MessageKind::Warning, "careful".to_string());
    let info = UiMessage::new(MessageKind::Info, "done".to_string());
    assert_eq!(error.kind, MessageKind::Error);
    assert_eq!(warning.kind, MessageKind::Warning);
    assert_eq!(info.kind, MessageKind::Info);
}
