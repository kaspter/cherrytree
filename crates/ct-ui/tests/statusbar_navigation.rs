//! T4.4 headless integration tests: status bar text, bookmarks, link
//! navigation and read-only gating through the public `ct-ui` surface.
//!
//! No GPUI entity, window or real subprocess is constructed here; opener /
//! filesystem / tree / anchor dependencies are injected as fakes.

#![forbid(unsafe_code)]

use ct_core::{
    Block, Bookmark, Document, NodeContent, NodeData, NodeEntry, NodeId, NodeTree,
    PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX, TextSpan,
};
use ct_storage::config::ConfigFile;
use ct_ui::bookmarks::{self, BookmarkCommand, BookmarkMutation};
use ct_ui::navigation::{AnchorNav, LinkConfig, Navigator, Opener, PathProbe, TreeNav};
use ct_ui::readonly;
use ct_ui::statusbar::{self, CursorPos, StatusbarConfig};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn rich_node(name: &str, text: &str) -> NodeEntry {
    let mut data = NodeData::new(name);
    data.syntax = RICH_TEXT_SYNTAX.to_string();
    let content = NodeContent {
        blocks: vec![Block {
            spans: vec![TextSpan::plain(text)],
            ..Default::default()
        }],
        ..Default::default()
    };
    NodeEntry::new(data, content)
}

fn plain_node(name: &str) -> NodeEntry {
    let mut data = NodeData::new(name);
    data.syntax = PLAIN_TEXT_SYNTAX.to_string();
    NodeEntry::new(data, NodeContent::default())
}

fn build_doc() -> Document {
    let mut tree = NodeTree::new();
    tree.append_child(
        NodeId::ROOT,
        NodeId::new(1),
        rich_node("Root", "alpha beta gamma"),
    )
    .unwrap();
    tree.append_child(NodeId::new(1), NodeId::new(2), plain_node("Child"))
        .unwrap();
    tree.append_child(NodeId::new(2), NodeId::new(3), plain_node("Grandchild"))
        .unwrap();
    Document {
        tree,
        bookmarks: vec![
            Bookmark::new(NodeId::new(2), 1),
            Bookmark::new(NodeId::new(1), 2),
        ],
        ..Default::default()
    }
}

// Fakes ---------------------------------------------------------------------

#[derive(Default)]
struct FakeOpener {
    calls: RefCell<Vec<String>>,
}

impl Opener for FakeOpener {
    fn open_web(&self, url: &str) {
        self.calls.borrow_mut().push(format!("web:{url}"));
    }
    fn open_file(&self, path: &str) {
        self.calls.borrow_mut().push(format!("file:{path}"));
    }
    fn open_folder(&self, path: &str) {
        self.calls.borrow_mut().push(format!("folder:{path}"));
    }
    fn spawn_custom(&self, argv: &[String]) {
        self.calls
            .borrow_mut()
            .push(format!("custom:{}", argv.join(" ")));
    }
}

#[derive(Default)]
struct FakeProbe {
    files: Vec<PathBuf>,
    dirs: Vec<PathBuf>,
}

impl PathProbe for FakeProbe {
    fn is_regular_file(&self, path: &Path) -> bool {
        self.files.contains(&path.to_path_buf())
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.dirs.contains(&path.to_path_buf())
    }
}

#[derive(Default)]
struct FakeTree {
    revealed: RefCell<Vec<NodeId>>,
    anchors: RefCell<Vec<(NodeId, String)>>,
}

impl TreeNav for FakeTree {
    fn reveal_and_select(&mut self, id: NodeId) {
        self.revealed.borrow_mut().push(id);
    }
    fn cursor_node(&self) -> Option<NodeId> {
        None
    }
    fn selected_nodes(&self) -> Vec<NodeId> {
        Vec::new()
    }
    fn is_editable(&self, _id: NodeId) -> bool {
        true
    }
}

impl AnchorNav for FakeTree {
    fn scroll_to_anchor(&mut self, node_id: NodeId, name: &str) {
        self.anchors.borrow_mut().push((node_id, name.to_string()));
    }
}

// ---------------------------------------------------------------------------
// Status bar
// ---------------------------------------------------------------------------

#[test]
fn statusbar_no_selection_and_sections() {
    let doc = build_doc();
    let cfg = StatusbarConfig::default();

    assert_eq!(
        statusbar::node_info_text(&doc, None, &cfg),
        "No Node is Selected"
    );

    let text = statusbar::node_info_text(&doc, Some(NodeId::new(1)), &cfg);
    assert!(text.starts_with("Node Type: Rich Text"));
    assert!(text.contains("Word Count: 3"));
    // Node 1: 1 direct child, 2 descendants.
    assert!(text.contains("Subnodes: 1/2"));
}

#[test]
fn statusbar_config_from_file_applies_overrides() {
    let file = ConfigFile::parse_str(
        "[misc]\nword_cnt=false\n[editor]\nenable_spell_check=true\nspell_check_lang=fr\n",
    )
    .unwrap();
    let cfg = StatusbarConfig::from_file(&file);
    assert!(!cfg.word_count_on);
    assert!(cfg.spell_check_on);
    assert_eq!(cfg.spell_check_lang, "fr");

    let doc = build_doc();
    let text = statusbar::node_info_text(&doc, Some(NodeId::new(2)), &cfg);
    assert!(!text.contains("Word Count:"));
    assert!(text.contains("Spell Check: fr"));
}

#[test]
fn statusbar_cursor_label_dedup() {
    let mut model = statusbar::StatusbarModel::new();
    let (label, changed) = model.update_cursor(Some(CursorPos { row: 0, col: 4 }));
    assert!(changed);
    assert_eq!(label, " (0,4)");
    let (_, changed) = model.update_cursor(Some(CursorPos { row: 0, col: 4 }));
    assert!(!changed);
}

// ---------------------------------------------------------------------------
// Bookmarks
// ---------------------------------------------------------------------------

#[test]
fn bookmark_plan_add_remove_idempotent() {
    let doc = build_doc();

    // Already bookmarked -> reject.
    assert_eq!(
        bookmarks::plan_add(&doc, NodeId::new(2)),
        Err(bookmarks::BookmarkError::AlreadyBookmarked(NodeId::new(2)))
    );
    // Fresh add allocates sequence.
    match bookmarks::plan_add(&doc, NodeId::new(3)).unwrap() {
        BookmarkMutation::Add { node_id, sequence } => {
            assert_eq!(node_id.raw(), 3);
            assert_eq!(sequence, 3);
        }
        other => panic!("expected add, got {other:?}"),
    }
    // Remove absent -> reject.
    assert_eq!(
        bookmarks::plan_remove(&doc, NodeId::new(9)),
        Err(bookmarks::BookmarkError::NotBookmarked(NodeId::new(9)))
    );
    assert!(bookmarks::plan_remove(&doc, NodeId::new(1)).is_ok());
}

#[test]
fn bookmark_menu_entries_canonical_order_and_missing_flag() {
    let doc = build_doc();
    let entries = bookmarks::menu_entries(&doc, |id| match id.raw() {
        1 => Some("Root".to_string()),
        2 => Some("Child".to_string()),
        _ => None,
    });
    // Canonical order by (node_id, sequence): 1 then 2.
    assert_eq!(entries[0].node_id.raw(), 1);
    assert_eq!(entries[1].node_id.raw(), 2);
    assert!(entries.iter().all(|e| !e.missing));
}

#[test]
fn bookmark_command_id_mapping() {
    assert_eq!(
        bookmarks::command_for_id("node_bookmark"),
        Some(BookmarkCommand::Add)
    );
    assert_eq!(
        bookmarks::command_for_id("node_unbookmark"),
        Some(BookmarkCommand::Remove)
    );
    assert_eq!(
        bookmarks::command_for_id("handle_bookmarks"),
        Some(BookmarkCommand::Manage)
    );
}

// ---------------------------------------------------------------------------
// Navigation
// ---------------------------------------------------------------------------

#[test]
fn navigation_webs_dispatches_to_default_opener() {
    let doc = build_doc();
    let opener = FakeOpener::default();
    let probe = FakeProbe::default();
    let mut tree = FakeTree::default();
    let cfg = LinkConfig::default();
    let base = Path::new("/home/user");

    let mut nav = Navigator::new(&doc, &cfg, base, &opener, &probe, &mut tree);
    let msgs = nav.on_link_clicked("webs https://example.com", NodeId::new(1));
    assert!(msgs.is_empty());
    assert_eq!(
        opener.calls.borrow().as_slice(),
        &["web:https://example.com"]
    );
}

#[test]
fn navigation_node_reveals_and_missing_reports_error() {
    let doc = build_doc();
    let opener = FakeOpener::default();
    let probe = FakeProbe::default();
    let mut tree = FakeTree::default();
    let cfg = LinkConfig::default();
    let base = Path::new("/");

    {
        let mut nav = Navigator::new(&doc, &cfg, base, &opener, &probe, &mut tree);
        let msgs = nav.on_link_clicked("node 2", NodeId::new(1));
        assert!(msgs.is_empty());
        assert_eq!(tree.revealed.borrow().as_slice(), &[NodeId::new(2)]);
    }
    {
        let mut nav = Navigator::new(&doc, &cfg, base, &opener, &probe, &mut tree);
        let msgs = nav.on_link_clicked("node 42", NodeId::new(1));
        assert_eq!(msgs.len(), 1);
        assert!(msgs[0].text.contains("Does Not Exist Anymore"));
    }
}

#[test]
fn navigation_unknown_link_reports_tag_error() {
    let doc = build_doc();
    let opener = FakeOpener::default();
    let probe = FakeProbe::default();
    let mut tree = FakeTree::default();
    let cfg = LinkConfig::default();

    let mut nav = Navigator::new(&doc, &cfg, Path::new("/"), &opener, &probe, &mut tree);
    let msgs = nav.on_link_clicked("nod 3", NodeId::new(1));
    assert!(msgs[0].text.contains("Tag Name Not Recognized"));
}

// ---------------------------------------------------------------------------
// Read-only
// ---------------------------------------------------------------------------

#[test]
fn readonly_markers_and_gate() {
    let mut data = NodeData::new("n");
    data.is_readonly = true;
    data.exclude_children_from_search = true;

    let markers = readonly::HeaderMarkers::new(&data, true);
    assert!(markers.readonly);
    assert!(markers.bookmarked);
    assert!(markers.ghost);

    assert!(!readonly::is_editable(&data));
    // Navigation stays allowed; edit actions are gated off.
    assert!(readonly::allows(false, readonly::ActionClass::Navigation));
    assert!(!readonly::allows(false, readonly::ActionClass::Edit));
    // Batch flip targets the inverse of the cursor state.
    assert!(!readonly::batch_flip_target(true));
    assert!(readonly::batch_flip_target(false));
}

#[test]
fn readonly_command_classification() {
    assert_eq!(
        readonly::action_class("open_weblink"),
        readonly::ActionClass::Navigation
    );
    assert_eq!(
        readonly::action_class("node_bookmark"),
        readonly::ActionClass::Edit
    );
    assert_eq!(
        readonly::action_class("rename_node"),
        readonly::ActionClass::Edit
    );
}
