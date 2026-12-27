//! Node link navigation: parsing reuse, dispatch decisions, opener/probe/tree
//! adapter traits and anchor resolution (spec §5).
//!
//! The link property parser itself lives in [`ct_format::LinkTarget`] (single
//! source of truth); this module adds the shell-side dispatch: web / file /
//! folder opener decisions, internal-node reveal with anchor scroll, and the
//! read-only/unknown/missing/validation failure messages.
//!
//! Opener and filesystem access go through traits so unit tests inject fakes:
//! no real subprocess is spawned and no shell string is assembled from an
//! unescaped path (OBS-8).

use ct_core::{Document, ImageAnchor, NodeContent, NodeId};
use ct_format::LinkTarget;
use ct_storage::config::ConfigFile;
use std::path::{Path, PathBuf};

/// Maximum characters kept in a link/anchor label before the `...` suffix
/// (upstream `MAX_TOOLTIP_LINK_CHARS`, spec §5.3).
pub const MAX_TOOLTIP_LINK_CHARS: usize = 150;

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

/// Severity of a shell-facing diagnostic message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    Error,
    Warning,
    Info,
}

/// A shell-facing diagnostic message (spec §5.2/§5.3). Labels are fixed English
/// for M4; the i18n layer replaces them later (OBS-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiMessage {
    pub kind: MessageKind,
    pub text: String,
}

impl UiMessage {
    /// Build a message with an explicit severity.
    pub fn new(kind: MessageKind, text: String) -> Self {
        Self { kind, text }
    }

    /// Error-level message (invalid link / missing target).
    pub fn error(text: String) -> Self {
        Self {
            kind: MessageKind::Error,
            text,
        }
    }

    /// Warning-level message (recoverable fallback, missing anchor).
    pub fn warning(text: String) -> Self {
        Self {
            kind: MessageKind::Warning,
            text,
        }
    }

    /// Info-level message (external opener dispatched, informational).
    pub fn info(text: String) -> Self {
        Self {
            kind: MessageKind::Info,
            text,
        }
    }
}

/// Truncate a label to [`MAX_TOOLTIP_LINK_CHARS`] characters, appending `...`
/// when it was longer.
pub fn truncate_150(value: &str) -> String {
    let mut chars = value.chars();
    let collected: String = chars.by_ref().take(MAX_TOOLTIP_LINK_CHARS).collect();
    if chars.next().is_some() {
        format!("{collected}...")
    } else {
        collected
    }
}

// ---------------------------------------------------------------------------
// Link configuration snapshot
// ---------------------------------------------------------------------------

/// Shell configuration snapshot consumed by link dispatch (spec §5.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkConfig {
    pub weblink_custom_on: bool,
    pub weblink_custom_act: String,
    pub filelink_custom_on: bool,
    pub filelink_custom_act: String,
    pub folderlink_custom_on: bool,
    pub folderlink_custom_act: String,
    /// Whether a single click (vs double click) activates links.
    pub double_click_link: bool,
}

impl Default for LinkConfig {
    fn default() -> Self {
        Self {
            weblink_custom_on: false,
            weblink_custom_act: "firefox %s".to_string(),
            filelink_custom_on: false,
            filelink_custom_act: "xdg-open %s".to_string(),
            folderlink_custom_on: false,
            folderlink_custom_act: "xdg-open %s".to_string(),
            double_click_link: false,
        }
    }
}

impl LinkConfig {
    /// Build the snapshot from a parsed config file.
    pub fn from_file(file: &ConfigFile) -> Self {
        let raw = file.raw();
        Self {
            weblink_custom_on: raw.get_bool_or("editor", "weblink_custom_on", false),
            weblink_custom_act: raw
                .get_string("editor", "weblink_custom_act")
                .map(str::to_string)
                .unwrap_or_else(|| "firefox %s".to_string()),
            filelink_custom_on: raw.get_bool_or("editor", "filelink_custom_on", false),
            filelink_custom_act: raw
                .get_string("editor", "filelink_custom_act")
                .map(str::to_string)
                .unwrap_or_else(|| "xdg-open %s".to_string()),
            folderlink_custom_on: raw.get_bool_or("editor", "folderlink_custom_on", false),
            folderlink_custom_act: raw
                .get_string("editor", "folderlink_custom_act")
                .map(str::to_string)
                .unwrap_or_else(|| "xdg-open %s".to_string()),
            double_click_link: raw.get_bool_or("editor", "double_click_link", false),
        }
    }
}

// ---------------------------------------------------------------------------
// Adapter traits (T4.2 tree / T4.3 rendering / opener / probe)
// ---------------------------------------------------------------------------

/// External opener: web / file / folder and custom command argv arrays.
///
/// Implementations spawn processes from an argv array; the shell layer never
/// assembles a shell command string from an unescaped path (OBS-8).
pub trait Opener {
    /// Open a web URL with the system default browser.
    fn open_web(&self, url: &str);
    /// Open a regular file with the system default application.
    fn open_file(&self, path: &str);
    /// Open a folder with the system default file manager.
    fn open_folder(&self, path: &str);
    /// Spawn a custom action from an already-split argv array.
    fn spawn_custom(&self, argv: &[String]);
}

/// Filesystem probes used to validate file/folder links and resolve relative
/// paths against the document parent directory.
pub trait PathProbe {
    fn is_regular_file(&self, path: &Path) -> bool;
    fn is_dir(&self, path: &Path) -> bool;
    /// Join a possibly relative link path with `base_dir` and normalize `.` /
    /// `..` lexically (symlink resolution is deferred to the real probe).
    fn resolve_rel(&self, path: &Path, base_dir: &Path) -> PathBuf {
        join_rel(path, base_dir)
    }
}

/// Tree selection / positioning adapter (T4.2).
pub trait TreeNav {
    /// Reveal the ancestor chain, scroll into view and select the node.
    fn reveal_and_select(&mut self, id: NodeId);
    /// Current cursor node, if any.
    fn cursor_node(&self) -> Option<NodeId>;
    /// Current selected node ids.
    fn selected_nodes(&self) -> Vec<NodeId>;
    /// Whether the node is editable (read-only gate, spec §6.2).
    fn is_editable(&self, id: NodeId) -> bool;
}

/// Anchor positioning adapter (T4.3 rendering).
pub trait AnchorNav {
    /// Scroll the target node to the named anchor.
    fn scroll_to_anchor(&mut self, node_id: NodeId, name: &str);
}

/// Combined tree/anchor adapter: one backend that serves both the T4.2
/// selection callbacks and the T4.3 anchor callbacks.
pub trait ShellNav: TreeNav + AnchorNav {}

impl<T: TreeNav + AnchorNav> ShellNav for T {}

// ---------------------------------------------------------------------------
// Custom action argv builder (upstream `custom_action_build_argv`)
// ---------------------------------------------------------------------------

/// Split a command template into argv tokens, honoring single/double quotes
/// and backslash escapes. A trailing `&` (shell backgrounding) is stripped.
fn shell_split(template: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut in_token = false;
    let mut escape = false;

    for ch in template.chars() {
        if escape {
            cur.push(ch);
            escape = false;
            continue;
        }
        match ch {
            '\\' if !in_single => {
                escape = true;
            }
            '\'' if !in_double => {
                in_single = !in_single;
                in_token = true;
            }
            '"' if !in_single => {
                in_double = !in_double;
                in_token = true;
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if in_token {
                    tokens.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            c => {
                cur.push(c);
                in_token = true;
            }
        }
    }
    if in_token {
        tokens.push(cur);
    }
    if tokens.last().map(|t| t.as_str()) == Some("&") {
        tokens.pop();
    }
    tokens
}

/// Build the custom-action argv: split the template, substitute `%s` in each
/// token; if no token carried `%s`, append the target as a trailing argument
/// (upstream `custom_action_build_argv`, `ct_filesystem.cc`).
pub fn build_custom_argv(template: &str, target: &str) -> Vec<String> {
    let mut argv = shell_split(template);
    if argv.is_empty() {
        return Vec::new();
    }
    let mut substituted = false;
    for arg in &mut argv {
        if arg.contains("%s") {
            *arg = arg.replace("%s", target);
            substituted = true;
        }
    }
    if !substituted {
        argv.push(target.to_string());
    }
    argv
}

// ---------------------------------------------------------------------------
// Dispatch outcome
// ---------------------------------------------------------------------------

/// Resolved navigation outcome before adapter callbacks are invoked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavOutcome {
    /// Open a web URL; empty `custom_argv` means use the system default.
    OpenWeb {
        url: String,
        custom_argv: Vec<String>,
    },
    /// Open a regular file; empty `custom_argv` means use the system default.
    OpenFile {
        path: String,
        custom_argv: Vec<String>,
    },
    /// Open a folder; empty `custom_argv` means use the system default.
    OpenFolder {
        path: String,
        custom_argv: Vec<String>,
    },
    /// Reveal an internal node and optionally scroll to its anchor.
    RevealNode {
        node_id: NodeId,
        anchor: Option<String>,
    },
    /// The referenced node no longer exists.
    MissingNode { node_id: NodeId },
    /// The file link target is not a regular file.
    InvalidFile { path: String },
    /// The folder link target is not a directory.
    InvalidFolder { path: String },
    /// Unrecognized link prefix / malformed value.
    UnknownLink { raw: String },
}

/// Lexical join of `path` against `base_dir` (normalize `.` / `..`).
pub(crate) fn join_rel(path: &Path, base_dir: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_dir.join(path)
    };
    let mut out = PathBuf::new();
    for component in joined.components() {
        use std::path::Component::*;
        match component {
            CurDir => {}
            ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Resolve a raw link property value into a dispatch outcome (pure function).
pub fn resolve(
    raw: &str,
    doc: &Document,
    base_dir: &Path,
    config: &LinkConfig,
    probe: &dyn PathProbe,
) -> NavOutcome {
    match LinkTarget::parse(raw) {
        LinkTarget::Webs { url } => {
            // Upstream strips `amp;` entities before opening (spec §5.1/§5.2).
            let cleaned = url.replace("amp;", "");
            let custom_argv = if config.weblink_custom_on {
                build_custom_argv(&config.weblink_custom_act, &cleaned)
            } else {
                Vec::new()
            };
            NavOutcome::OpenWeb {
                url: cleaned,
                custom_argv,
            }
        }
        LinkTarget::File { path } => {
            let rel = String::from_utf8_lossy(&path).into_owned();
            let resolved = probe.resolve_rel(Path::new(&rel), base_dir);
            let resolved_string = resolved.to_string_lossy().into_owned();
            let valid = probe.is_regular_file(&resolved);
            let custom_argv = if config.filelink_custom_on {
                build_custom_argv(&config.filelink_custom_act, &resolved_string)
            } else {
                Vec::new()
            };
            if valid {
                NavOutcome::OpenFile {
                    path: resolved_string,
                    custom_argv,
                }
            } else {
                NavOutcome::InvalidFile {
                    path: resolved_string,
                }
            }
        }
        LinkTarget::Fold { path } => {
            let rel = String::from_utf8_lossy(&path).into_owned();
            let resolved = probe.resolve_rel(Path::new(&rel), base_dir);
            let resolved_string = resolved.to_string_lossy().into_owned();
            let valid = probe.is_dir(&resolved);
            let custom_argv = if config.folderlink_custom_on {
                build_custom_argv(&config.folderlink_custom_act, &resolved_string)
            } else {
                Vec::new()
            };
            if valid {
                NavOutcome::OpenFolder {
                    path: resolved_string,
                    custom_argv,
                }
            } else {
                NavOutcome::InvalidFolder {
                    path: resolved_string,
                }
            }
        }
        LinkTarget::Node { node_id, anchor } => {
            let id = NodeId::new(node_id);
            if doc.node(id).is_some() {
                NavOutcome::RevealNode {
                    node_id: id,
                    anchor,
                }
            } else {
                NavOutcome::MissingNode { node_id: id }
            }
        }
        LinkTarget::Unknown(_) => NavOutcome::UnknownLink {
            raw: raw.to_owned(),
        },
    }
}

// ---------------------------------------------------------------------------
// Anchor helpers
// ---------------------------------------------------------------------------

/// Find an anchor widget by exact name in the node content (spec §5.3).
pub fn find_anchor<'a>(content: &'a NodeContent, name: &str) -> Option<&'a ImageAnchor> {
    content.anchors.iter().find_map(|object| match object {
        ct_core::AnchoredObject::ImageAnchor(anchor) if anchor.anchor_name == name => Some(anchor),
        _ => None,
    })
}

/// Header anchor name pattern: `h1`..`h6` followed by `-` and digits
/// (upstream regex `^h([1-6])-\d+$`).
pub fn is_header_anchor(name: &str) -> bool {
    let mut chars = name.chars();
    match (chars.next(), chars.next(), chars.next()) {
        (Some('h'), Some('1'..='6'), Some('-')) => chars.all(|c| c.is_ascii_digit()),
        _ => false,
    }
}

/// Truncate an anchor name for the "not found" warning (spec §5.3).
pub fn truncate_anchor_name(name: &str) -> String {
    truncate_150(name)
}

// ---------------------------------------------------------------------------
// Navigator orchestrator
// ---------------------------------------------------------------------------

/// Wires document, config, opener, probe and tree/anchor adapter together.
/// Lifetimes keep it display-free; the GPUI view holds this between calls.
pub struct Navigator<'a, O: Opener, P: PathProbe, N: ShellNav> {
    doc: &'a Document,
    config: &'a LinkConfig,
    base_dir: &'a Path,
    opener: &'a O,
    probe: &'a P,
    nav: &'a mut N,
}

impl<'a, O: Opener, P: PathProbe, N: ShellNav> Navigator<'a, O, P, N> {
    /// Construct the navigator.
    pub fn new(
        doc: &'a Document,
        config: &'a LinkConfig,
        base_dir: &'a Path,
        opener: &'a O,
        probe: &'a P,
        nav: &'a mut N,
    ) -> Self {
        Self {
            doc,
            config,
            base_dir,
            opener,
            probe,
            nav,
        }
    }

    /// Handle a link click reported by the rendering layer
    /// (`on_link_clicked(raw_link, origin_node)`, spec §5.5).
    pub fn on_link_clicked(&mut self, raw: &str, _origin: NodeId) -> Vec<UiMessage> {
        let outcome = resolve(raw, self.doc, self.base_dir, self.config, self.probe);
        let mut messages = Vec::new();

        match outcome {
            NavOutcome::OpenWeb { url, custom_argv } => {
                if custom_argv.is_empty() {
                    self.opener.open_web(&url);
                } else {
                    self.opener.spawn_custom(&custom_argv);
                }
            }
            NavOutcome::OpenFile { path, custom_argv } => {
                if custom_argv.is_empty() {
                    self.opener.open_file(&path);
                } else {
                    self.opener.spawn_custom(&custom_argv);
                }
            }
            NavOutcome::OpenFolder { path, custom_argv } => {
                if custom_argv.is_empty() {
                    self.opener.open_folder(&path);
                } else {
                    self.opener.spawn_custom(&custom_argv);
                }
            }
            NavOutcome::RevealNode { node_id, anchor } => {
                self.nav.reveal_and_select(node_id);
                if let Some(name) = anchor {
                    let found = self
                        .doc
                        .node(node_id)
                        .map(|entry| find_anchor(&entry.content, &name).is_some())
                        .unwrap_or(false);
                    if found {
                        self.nav.scroll_to_anchor(node_id, &name);
                    } else {
                        messages.push(UiMessage::warning(format!(
                            "No anchor named '{}' found",
                            truncate_anchor_name(&name)
                        )));
                    }
                }
            }
            NavOutcome::MissingNode { node_id } => messages.push(UiMessage::error(format!(
                "The Link Refers to a Node that Does Not Exist Anymore (Id = {})",
                node_id.raw()
            ))),
            NavOutcome::InvalidFile { path } => messages.push(UiMessage::error(format!(
                "The File Link '{}' is Not Valid.",
                path
            ))),
            NavOutcome::InvalidFolder { path } => messages.push(UiMessage::error(format!(
                "The Folder Link '{}' is Not Valid.",
                path
            ))),
            NavOutcome::UnknownLink { raw } => messages.push(UiMessage::error(format!(
                "Tag Name Not Recognized! ({})",
                raw
            ))),
        }

        messages
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{NodeContent, NodeData, NodeEntry, NodeTree};
    use std::cell::RefCell;
    use std::collections::VecDeque;

    // ---- Fakes ----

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
        fn resolve_rel(&self, path: &Path, base_dir: &Path) -> PathBuf {
            join_rel(path, base_dir)
        }
    }

    #[derive(Default)]
    struct FakeTree {
        revealed: RefCell<Vec<NodeId>>,
        anchors: RefCell<VecDeque<(NodeId, String)>>,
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
            self.anchors
                .borrow_mut()
                .push_back((node_id, name.to_string()));
        }
    }

    fn doc_with_node(id: NodeId) -> Document {
        let mut tree = NodeTree::new();
        tree.append_child(
            NodeId::ROOT,
            id,
            NodeEntry::new(NodeData::new("n"), NodeContent::default()),
        )
        .unwrap();
        Document {
            tree,
            ..Document::default()
        }
    }

    fn doc_with_anchor(id: NodeId, anchor_name: &str) -> Document {
        let content = NodeContent {
            anchors: vec![ct_core::AnchoredObject::ImageAnchor(ImageAnchor {
                char_offset: 0,
                justification: ct_core::Justification::Left,
                anchor_name: anchor_name.to_string(),
                state: ct_core::AnchorExpandedState::Expanded,
            })],
            ..Default::default()
        };
        let mut tree = NodeTree::new();
        tree.append_child(
            NodeId::ROOT,
            id,
            NodeEntry::new(NodeData::new("n"), content),
        )
        .unwrap();
        Document {
            tree,
            ..Document::default()
        }
    }

    #[test]
    fn parse_reuses_ct_format_targets() {
        assert_eq!(
            LinkTarget::parse("webs http://example.com"),
            LinkTarget::Webs {
                url: "http://example.com".to_string()
            }
        );
        assert!(matches!(
            LinkTarget::parse("node 4"),
            LinkTarget::Node { .. }
        ));
        assert!(matches!(
            LinkTarget::parse("file L2V0Yw=="),
            LinkTarget::File { .. }
        ));
        assert!(matches!(
            LinkTarget::parse("fold L2V0Yw=="),
            LinkTarget::Fold { .. }
        ));
        assert!(matches!(LinkTarget::parse("nope"), LinkTarget::Unknown(_)));
    }

    #[test]
    fn webs_strips_amp_entity_and_dispatches_default_or_custom() {
        let doc = Document::default();
        let base = Path::new("/home/user");
        let probe = FakeProbe::default();

        let default_cfg = LinkConfig::default();
        let outcome = resolve(
            "webs http://example.com/aamp;b",
            &doc,
            base,
            &default_cfg,
            &probe,
        );
        match outcome {
            NavOutcome::OpenWeb { url, custom_argv } => {
                assert_eq!(url, "http://example.com/ab");
                assert!(custom_argv.is_empty());
            }
            other => panic!("expected web, got {other:?}"),
        }

        let custom_cfg = LinkConfig {
            weblink_custom_on: true,
            weblink_custom_act: "firefox %s".to_string(),
            ..Default::default()
        };
        let outcome = resolve("webs http://example.com", &doc, base, &custom_cfg, &probe);
        match outcome {
            NavOutcome::OpenWeb { custom_argv, .. } => {
                assert_eq!(custom_argv, vec!["firefox", "http://example.com"]);
            }
            other => panic!("expected custom web, got {other:?}"),
        }
    }

    #[test]
    fn file_and_folder_validate_against_probe() {
        let doc = Document::default();
        let base = Path::new("/home/user");
        let probe = FakeProbe {
            files: vec![PathBuf::from("/etc/fstab")],
            dirs: vec![PathBuf::from("/etc")],
        };
        let cfg = LinkConfig::default();

        // base64 "/etc/fstab"
        let ok_file = resolve("file L2V0Yy9mc3RhYg==", &doc, base, &cfg, &probe);
        assert!(matches!(ok_file, NavOutcome::OpenFile { .. }));

        let bad_file = resolve("file L2V0Yw==", &doc, base, &cfg, &probe);
        assert!(matches!(bad_file, NavOutcome::InvalidFile { .. }));

        let ok_fold = resolve("fold L2V0Yw==", &doc, base, &cfg, &probe);
        assert!(matches!(ok_fold, NavOutcome::OpenFolder { .. }));

        let bad_fold = resolve("fold L2V0Yy9mc3RhYg==", &doc, base, &cfg, &probe);
        assert!(matches!(bad_fold, NavOutcome::InvalidFolder { .. }));
    }

    #[test]
    fn node_reveal_and_missing() {
        let doc = doc_with_node(NodeId::new(4));
        let base = Path::new("/");
        let probe = FakeProbe::default();
        let cfg = LinkConfig::default();

        let hit = resolve("node 4", &doc, base, &cfg, &probe);
        assert_eq!(
            hit,
            NavOutcome::RevealNode {
                node_id: NodeId::new(4),
                anchor: None
            }
        );

        let anch = resolve("node 4 intro", &doc, base, &cfg, &probe);
        assert_eq!(
            anch,
            NavOutcome::RevealNode {
                node_id: NodeId::new(4),
                anchor: Some("intro".to_string())
            }
        );

        let missing = resolve("node 99", &doc, base, &cfg, &probe);
        assert_eq!(
            missing,
            NavOutcome::MissingNode {
                node_id: NodeId::new(99)
            }
        );
    }

    #[test]
    fn navigator_invokes_adapters_and_opener() {
        let doc = doc_with_anchor(NodeId::new(4), "intro");
        let base = Path::new("/");
        let opener = FakeOpener::default();
        let probe = FakeProbe::default();
        let mut tree = FakeTree::default();
        let cfg = LinkConfig::default();

        {
            let mut nav = Navigator::new(&doc, &cfg, base, &opener, &probe, &mut tree);
            let msgs = nav.on_link_clicked("webs https://example.com", NodeId::new(4));
            assert!(msgs.is_empty());
            assert_eq!(
                opener.calls.borrow().as_slice(),
                &["web:https://example.com"]
            );
        }
        {
            let mut nav = Navigator::new(&doc, &cfg, base, &opener, &probe, &mut tree);
            let msgs = nav.on_link_clicked("node 4 intro", NodeId::new(4));
            assert!(msgs.is_empty());
            assert_eq!(tree.revealed.borrow().as_slice(), &[NodeId::new(4)]);
            assert_eq!(
                tree.anchors.borrow_mut().pop_front(),
                Some((NodeId::new(4), "intro".to_string()))
            );
        }
        {
            let mut nav = Navigator::new(&doc, &cfg, base, &opener, &probe, &mut tree);
            let msgs = nav.on_link_clicked("node 99", NodeId::new(4));
            assert_eq!(msgs.len(), 1);
            assert!(msgs[0].text.contains("Does Not Exist Anymore"));
        }
        {
            let mut nav = Navigator::new(&doc, &cfg, base, &opener, &probe, &mut tree);
            let msgs = nav.on_link_clicked("garbage", NodeId::new(4));
            assert!(msgs[0].text.contains("Tag Name Not Recognized"));
        }
    }

    #[test]
    fn missing_anchor_emits_warning_without_scrolling() {
        let doc = doc_with_anchor(NodeId::new(4), "intro");
        let base = Path::new("/");
        let opener = FakeOpener::default();
        let probe = FakeProbe::default();
        let mut tree = FakeTree::default();
        let cfg = LinkConfig::default();

        let mut nav = Navigator::new(&doc, &cfg, base, &opener, &probe, &mut tree);
        let msgs = nav.on_link_clicked("node 4 missing-anchor", NodeId::new(4));
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].kind, MessageKind::Warning);
        assert!(
            msgs[0]
                .text
                .contains("No anchor named 'missing-anchor' found")
        );
        assert!(tree.anchors.borrow().is_empty());
    }

    #[test]
    fn custom_argv_builds_and_substitutes() {
        assert_eq!(
            build_custom_argv("firefox %s", "https://x"),
            vec!["firefox", "https://x"]
        );
        // No placeholder: target appended.
        assert_eq!(build_custom_argv("xdg-open", "/p"), vec!["xdg-open", "/p"]);
        // Trailing & stripped; quotes honored.
        assert_eq!(
            build_custom_argv("sh -c \"%s\" &", "/p"),
            vec!["sh", "-c", "/p"]
        );
        assert!(build_custom_argv("", "/p").is_empty());
    }

    #[test]
    fn anchor_pattern_and_truncation() {
        assert!(is_header_anchor("h1-3"));
        assert!(is_header_anchor("h6-12"));
        assert!(!is_header_anchor("h7-1"));
        assert!(!is_header_anchor("h1-x"));
        assert!(!is_header_anchor("intro"));

        let long = "x".repeat(200);
        let truncated = truncate_anchor_name(&long);
        assert!(truncated.ends_with("..."));
        assert_eq!(truncated.len(), MAX_TOOLTIP_LINK_CHARS + 3);

        let content = NodeContent {
            anchors: vec![ct_core::AnchoredObject::ImageAnchor(ImageAnchor {
                char_offset: 0,
                justification: ct_core::Justification::Left,
                anchor_name: "intro".to_string(),
                state: ct_core::AnchorExpandedState::Expanded,
            })],
            ..Default::default()
        };
        assert!(find_anchor(&content, "intro").is_some());
        assert!(find_anchor(&content, "missing").is_none());
    }

    #[test]
    fn join_rel_normalizes_parent_dirs() {
        assert_eq!(
            join_rel(Path::new("../docs/a"), Path::new("/home/user")),
            PathBuf::from("/home/docs/a")
        );
        assert_eq!(
            join_rel(Path::new("/abs/path"), Path::new("/base")),
            PathBuf::from("/abs/path")
        );
    }
}
