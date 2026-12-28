//! GPUI main-window shell view.
//!
//! The shell owns the [`ShellState`], the resolved theme colors, the built-in
//! command registry and the theme registry. It assembles the persistent main
//! window layout in the same order as the upstream `CtMainWin` vbox: menu bar
//! slot, toolbar slot, body row (tree sidebar + editor), status bar slot.
//!
//! T8.1 replaces the T4.1 placeholder shell with real layout regions. The
//! T4.2 [`TreeView`] and T4.3 [`ReadonlyPane`] attach behind the tree/editor
//! slots once a document is loaded; the menu bar, toolbar and concrete status
//! bar components are deferred to T8.2 / T8.3 / T8.4, so their slots keep an
//! empty reserved region without rendering placeholder text or synthetic data.
//! The active-document lifecycle (empty / opened / dirty / pending
//! confirmation) lives in [`crate::lifecycle`]; this module wires the program
//! new / open / save / close entry hooks. Menu, toolbar and shortcut triggers
//! are attached by T8.6.
//!
//! This module is the only `ct-ui` layer that touches GPUI types; all registry,
//! shortcut, theme, config, status-bar, bookmark, navigation and read-only
//! logic lives in display-free modules so it can be unit-tested headless.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ct_core::{Document, NodeId};
use ct_editor::ReadonlyPane;
use ct_format::LinkTarget;
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render, Rgba, Styled,
    Window, WindowBounds, WindowOptions, div, px, size,
};

use crate::bookmarks::is_bookmarked;
use crate::commands::CommandRegistry;
use crate::lifecycle::{CloseDecision, CloseOutcome, DocumentLifecycle};
use crate::navigation::{
    LinkConfig, MessageKind, Opener, PathProbe, UiMessage, find_anchor, resolve,
    truncate_anchor_name,
};
use crate::readonly::HeaderMarkers;
use crate::shell_state::{ShellState, Slot, ViewSlots};
use crate::statusbar::{StatusbarConfig, header_title, node_info_text};
use crate::theme::{Color, ShellColors, ThemeRegistry};
use crate::tree::{TreeIconConfig, TreeView};

/// Name shown when no document is loaded.
pub const APP_NAME: &str = "CherryTree RustCT";

/// Filesystem probe backed by `std::fs` for file/folder link validation.
///
/// The probe is intentionally read-only: it never opens or mutates the target.
#[derive(Default)]
struct ShellProbe;

impl PathProbe for ShellProbe {
    fn is_regular_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }
}

/// External opener for the M4 read-only wave.
///
/// Real process spawning is deferred to a later wave (OBS): the opener records
/// the dispatched target / argv array so the dispatch path stays testable
/// without touching the process or shell layer.
#[derive(Default)]
struct ShellOpener {
    record: std::cell::RefCell<Vec<String>>,
}

impl ShellOpener {
    fn record(&self, entry: String) {
        self.record.borrow_mut().push(entry);
    }
}

impl Opener for ShellOpener {
    fn open_web(&self, url: &str) {
        self.record(format!("web:{url}"));
    }

    fn open_file(&self, path: &str) {
        self.record(format!("file:{path}"));
    }

    fn open_folder(&self, path: &str) {
        self.record(format!("folder:{path}"));
    }

    fn spawn_custom(&self, argv: &[String]) {
        self.record(format!("custom:{}", argv.join(" ")));
    }
}

/// Root view of the application shell.
pub struct ShellApp {
    state: ShellState,
    colors: ShellColors,
    commands: CommandRegistry,
    themes: ThemeRegistry,

    /// Loaded document; `None` keeps the empty-window behavior.
    doc: Option<Arc<Document>>,
    status_config: StatusbarConfig,
    link_config: LinkConfig,
    /// Directory used to resolve relative file/folder links.
    base_dir: PathBuf,

    tree: Option<Entity<TreeView>>,
    pane: Option<Entity<ReadonlyPane>>,
    selected: Option<NodeId>,
    messages: Vec<UiMessage>,
    opener: ShellOpener,
    probe: ShellProbe,
}

impl ShellApp {
    /// Construct the root view.
    ///
    /// When `doc` is present, the tree sidebar and read-only editor are
    /// attached and the first preorder node becomes the initial selection;
    /// otherwise the empty layout regions are kept.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        state: ShellState,
        colors: ShellColors,
        commands: CommandRegistry,
        themes: ThemeRegistry,
        doc: Option<Arc<Document>>,
        doc_path: Option<PathBuf>,
        status_config: StatusbarConfig,
        link_config: LinkConfig,
        base_dir: PathBuf,
        cx: &mut Context<Self>,
    ) -> Self {
        let root = cx.entity().clone();

        let tree;
        let pane;
        let selected;
        if let Some(document) = doc.as_ref() {
            let tree_entity =
                cx.new(|_cx| TreeView::new(document.clone(), TreeIconConfig::default(), colors));
            let tree_root = root.clone();
            tree_entity.update(cx, |view, _cx| {
                view.set_on_select(Box::new(move |_window, app_cx, id| {
                    tree_root.update(app_cx, |app, cx| app.select_node(id, cx));
                }));
            });

            let initial = document.tree.preorder().into_iter().next();
            if let Some(id) = initial {
                tree_entity.update(cx, |view, cx| view.reveal_and_select(id, cx));
            }

            let pane_entity = initial.map(|id| {
                cx.new(|cx| {
                    ReadonlyPane::new(document, id, cx).expect("initial node exists in document")
                })
            });
            if let Some(pane_entity) = &pane_entity {
                let pane_root = root.clone();
                pane_entity.update(cx, |pane, cx| {
                    pane.on_link_activated(cx, move |target, pane_cx| {
                        pane_root.update(pane_cx, |app, cx| app.handle_link(target, cx));
                    });
                });
            }

            tree = Some(tree_entity);
            pane = pane_entity;
            selected = initial;
        } else {
            tree = None;
            pane = None;
            selected = None;
        }

        let lifecycle = match doc.as_ref() {
            Some(_) => DocumentLifecycle::opened(doc_path.unwrap_or_default()),
            None => DocumentLifecycle::new_empty(),
        };

        let mut app = Self {
            state,
            colors,
            commands,
            themes,
            doc,
            status_config,
            link_config,
            base_dir,
            tree,
            pane,
            selected,
            messages: Vec::new(),
            opener: ShellOpener::default(),
            probe: ShellProbe,
        };
        app.state.lifecycle = lifecycle;
        app.attach_slots();
        app
    }

    /// Access the shell state (read-only inspection by tests / later tasks).
    pub fn state(&self) -> &ShellState {
        &self.state
    }

    /// Access the built-in command registry.
    pub fn commands(&self) -> &CommandRegistry {
        &self.commands
    }

    /// Access the theme registry.
    pub fn themes(&self) -> &ThemeRegistry {
        &self.themes
    }

    /// Loaded document, if any.
    pub fn document(&self) -> Option<&Document> {
        self.doc.as_deref()
    }

    /// Current cursor / selected node id.
    pub fn selected_node(&self) -> Option<NodeId> {
        self.selected
    }

    /// Slots attached behind the persistent layout regions.
    pub fn slots(&self) -> &ViewSlots {
        &self.state.slots
    }

    /// Diagnostic messages accumulated since boot (latest last).
    pub fn messages(&self) -> &[UiMessage] {
        &self.messages
    }

    /// Active-document lifecycle state.
    pub fn lifecycle(&self) -> &DocumentLifecycle {
        &self.state.lifecycle
    }

    /// Whether the selected node is editable (read-only gate, spec §6.2).
    pub fn editable(&self) -> bool {
        self.doc
            .as_ref()
            .zip(self.selected)
            .and_then(|(doc, id)| doc.node(id))
            .map(|entry| crate::readonly::is_editable(&entry.data))
            .unwrap_or(false)
    }

    /// Header markers for the selected node: read-only / bookmarked / excluded.
    pub fn header_markers(&self) -> Option<HeaderMarkers> {
        let doc = self.doc.as_ref()?;
        let id = self.selected?;
        let entry = doc.node(id)?;
        Some(HeaderMarkers::new(&entry.data, is_bookmarked(doc, id)))
    }

    /// Composed status bar text for the current selection.
    pub fn statusbar_text(&self) -> String {
        let Some(doc) = self.doc.as_ref() else {
            return "No document loaded".to_string();
        };
        node_info_text(doc, self.selected, &self.status_config)
    }

    /// Window header title for the selected node (hierarchical when configured).
    pub fn header_title(&self) -> String {
        let Some(doc) = self.doc.as_ref() else {
            return self.state.title.clone();
        };
        let Some(id) = self.selected else {
            return self.state.title.clone();
        };
        let title = header_title(doc, id, false);
        if title.is_empty() {
            self.state.title.clone()
        } else {
            title
        }
    }

    /// Mark slots attached once the real views exist; menu/toolbar slots stay
    /// reserved until T8.2 / T8.3 attach concrete components.
    fn attach_slots(&mut self) {
        let attached = self.doc.is_some();
        let slot = if attached {
            Slot::Attached
        } else {
            Slot::Reserved
        };
        self.state.slots.tree = slot;
        self.state.slots.editor = slot;
        self.state.slots.statusbar = slot;
        // Menu bar / toolbar components are deferred to T8.2 / T8.3.
        self.state.slots.menu_bar = Slot::Reserved;
        self.state.slots.toolbar = Slot::Reserved;
    }

    /// Attach a freshly loaded document to the tree / editor views.
    fn attach_document(&mut self, document: Arc<Document>, cx: &mut Context<Self>) {
        let root = cx.entity().clone();
        let initial = document.tree.preorder().into_iter().next();

        let tree_entity =
            cx.new(|_cx| TreeView::new(document.clone(), TreeIconConfig::default(), self.colors));
        let tree_root = root.clone();
        tree_entity.update(cx, |view, _cx| {
            view.set_on_select(Box::new(move |_window, app_cx, id| {
                tree_root.update(app_cx, |app, cx| app.select_node(id, cx));
            }));
        });
        if let Some(id) = initial {
            tree_entity.update(cx, |view, cx| view.reveal_and_select(id, cx));
        }

        let pane_entity = initial.map(|id| {
            cx.new(|cx| {
                ReadonlyPane::new(&document, id, cx).expect("initial node exists in document")
            })
        });
        if let Some(pane_entity) = &pane_entity {
            let pane_root = root.clone();
            pane_entity.update(cx, |pane, cx| {
                pane.on_link_activated(cx, move |target, pane_cx| {
                    pane_root.update(pane_cx, |app, cx| app.handle_link(target, cx));
                });
            });
        }

        self.doc = Some(document);
        self.tree = Some(tree_entity);
        self.pane = pane_entity;
        self.selected = initial;
        self.attach_slots();
    }

    /// Release the current document and its tree / editor views.
    fn release_document(&mut self) {
        self.doc = None;
        self.tree = None;
        self.pane = None;
        self.selected = None;
        self.attach_slots();
    }

    /// Runtime entry: start a new, unsaved empty document.
    ///
    /// The menu/toolbar/shortcut trigger for this action is attached by T8.6;
    /// this is the programmatic lifecycle hook it will call.
    pub fn new_document(&mut self, cx: &mut Context<Self>) {
        self.release_document();
        self.base_dir = PathBuf::from(".");
        self.state.lifecycle = DocumentLifecycle::new_document();
        self.state.title = APP_NAME.to_string();
        cx.notify();
    }

    /// Runtime entry: open an existing `.ctb` / `.ctd` file or multifile
    /// directory through the existing `ct-storage` load path.
    ///
    /// Opening a dirty document requires the save-confirmation flow (M11);
    /// that dialog is not implemented yet, so a dirty document blocks the open
    /// instead of being silently discarded.
    pub fn open_document(&mut self, path: &Path, cx: &mut Context<Self>) -> Result<(), String> {
        if self.state.lifecycle.save_needed() {
            self.messages.push(UiMessage::warning(
                "Unsaved changes require confirmation before opening another document; \
                 the save dialog is not available yet (M11)."
                    .to_string(),
            ));
            cx.notify();
            return Err("Unsaved changes require confirmation (M11)".to_string());
        }

        let document = load_document(path)?;
        let base_dir = path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let title = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| APP_NAME.to_string());

        self.release_document();
        self.attach_document(Arc::new(document), cx);
        self.base_dir = base_dir;
        self.state.lifecycle = DocumentLifecycle::opened(path.to_path_buf());
        self.state.title = title;
        cx.notify();
        Ok(())
    }

    /// Runtime entry: persist the active document to its existing path.
    ///
    /// Save As (choosing a new file / dialog) is M11. A document without a
    /// persisted path cannot be saved here. The actual text-editing bridge that
    /// produces dirty state lands in M9.
    pub fn save_document(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let Some(doc) = self.doc.as_ref() else {
            return Err("No document is loaded".to_string());
        };
        let Some(path) = self.state.lifecycle.path().map(Path::to_path_buf) else {
            return Err("No file path; Save As is not available yet (M11)".to_string());
        };

        persist_document(doc, &path)?;
        let saved_display = path.display().to_string();
        self.state.lifecycle.record_saved(Some(path));
        self.messages
            .push(UiMessage::info(format!("Saved: {saved_display}")));
        cx.notify();
        Ok(())
    }

    /// Runtime entry: request to close the active document.
    ///
    /// A clean document closes immediately. A dirty document enters the
    /// pending-confirmation state; the Yes/No/Cancel dialog itself is M11.
    pub fn request_close(&mut self, cx: &mut Context<Self>) -> CloseOutcome {
        let outcome = self.state.lifecycle.request_close();
        if outcome == CloseOutcome::NeedsConfirmation {
            self.messages.push(UiMessage::warning(
                "Save confirmation pending; the exit dialog is not available yet (M11)."
                    .to_string(),
            ));
        }
        cx.notify();
        outcome
    }

    /// Resolve a pending close with the user's decision, then release the
    /// document when closed.
    pub fn resolve_close(
        &mut self,
        decision: CloseDecision,
        cx: &mut Context<Self>,
    ) -> CloseOutcome {
        let outcome = self.state.lifecycle.resolve_close(decision);
        if self.state.lifecycle.is_empty() {
            self.release_document();
            self.base_dir = PathBuf::from(".");
            self.state.title = APP_NAME.to_string();
        }
        cx.notify();
        outcome
    }

    /// Switch the active selection; a missing node keeps the previous snapshot
    /// and records a warning instead of panicking.
    pub fn select_node(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        if doc.node(id).is_none() {
            self.messages.push(UiMessage::warning(format!(
                "The selected node id {} does not exist anymore.",
                id.raw()
            )));
            cx.notify();
            return;
        }
        self.selected = Some(id);
        if let Some(pane) = &self.pane {
            let rendered = pane.update(cx, |pane, cx| pane.show_node(doc.as_ref(), id, cx));
            if !rendered {
                self.messages.push(UiMessage::warning(format!(
                    "Node {} could not be rendered.",
                    id.raw()
                )));
            }
        }
        cx.notify();
    }

    /// Dispatch a link activated from the read-only pane through the T4.4
    /// navigation model. Internal node links reveal in the tree and resync the
    /// editor; web / file / folder targets go through the opener trait exit.
    pub fn handle_link(&mut self, target: LinkTarget, cx: &mut Context<Self>) {
        let Some(doc) = self.doc.clone() else {
            return;
        };
        let raw = target.to_raw();
        let outcome = resolve(
            &raw,
            doc.as_ref(),
            &self.base_dir,
            &self.link_config,
            &self.probe,
        );

        let mut messages = Vec::new();
        match outcome {
            crate::navigation::NavOutcome::OpenWeb { url, custom_argv } => {
                if custom_argv.is_empty() {
                    self.opener.open_web(&url);
                } else {
                    self.opener.spawn_custom(&custom_argv);
                }
                messages.push(UiMessage::info(format!("Opening web link: {url}")));
            }
            crate::navigation::NavOutcome::OpenFile { path, custom_argv } => {
                if custom_argv.is_empty() {
                    self.opener.open_file(&path);
                } else {
                    self.opener.spawn_custom(&custom_argv);
                }
                messages.push(UiMessage::info(format!("Opening file: {path}")));
            }
            crate::navigation::NavOutcome::OpenFolder { path, custom_argv } => {
                if custom_argv.is_empty() {
                    self.opener.open_folder(&path);
                } else {
                    self.opener.spawn_custom(&custom_argv);
                }
                messages.push(UiMessage::info(format!("Opening folder: {path}")));
            }
            crate::navigation::NavOutcome::RevealNode { node_id, anchor } => {
                if let Some(tree) = &self.tree {
                    tree.update(cx, |view, cx| view.reveal_and_select(node_id, cx));
                }
                self.select_node(node_id, cx);
                if let Some(anchor) = anchor {
                    let found = doc
                        .node(node_id)
                        .map(|entry| find_anchor(&entry.content, &anchor).is_some())
                        .unwrap_or(false);
                    if found {
                        // Anchor scroll is deferred to the T4.3 anchor adapter
                        // (OBS): the node is revealed and rendered, the in-pane
                        // scroll position is not adjusted yet.
                        messages.push(UiMessage::info(format!(
                            "Anchor '{}' located; scroll deferred.",
                            truncate_anchor_name(&anchor)
                        )));
                    } else {
                        messages.push(UiMessage::warning(format!(
                            "No anchor named '{}' found.",
                            truncate_anchor_name(&anchor)
                        )));
                    }
                }
            }
            crate::navigation::NavOutcome::MissingNode { node_id } => {
                messages.push(UiMessage::error(format!(
                    "The Link Refers to a Node that Does Not Exist Anymore (Id = {})",
                    node_id.raw()
                )))
            }
            crate::navigation::NavOutcome::InvalidFile { path } => messages.push(UiMessage::error(
                format!("The File Link '{path}' is Not Valid."),
            )),
            crate::navigation::NavOutcome::InvalidFolder { path } => messages.push(
                UiMessage::error(format!("The Folder Link '{path}' is Not Valid.")),
            ),
            crate::navigation::NavOutcome::UnknownLink { raw } => messages.push(UiMessage::error(
                format!("Tag Name Not Recognized! ({raw})"),
            )),
        }
        self.messages.extend(messages);
        cx.notify();
    }

    fn rgba(color: Color) -> Rgba {
        Rgba {
            r: color.r as f32 / 255.0,
            g: color.g as f32 / 255.0,
            b: color.b as f32 / 255.0,
            a: 1.0,
        }
    }

    /// Build the window options from the current shell geometry/title.
    pub fn window_options(state: &ShellState, cx: &App) -> WindowOptions {
        let bounds = Bounds::centered(
            None,
            size(
                px(state.geometry.width as f32),
                px(state.geometry.height as f32),
            ),
            cx,
        );
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui_kit::TitlebarOptions {
                title: Some(state.title.clone().into()),
                appears_transparent: false,
                traffic_light_position: None,
            }),
            focus: true,
            show: true,
            ..WindowOptions::default()
        }
    }

    /// Compose the status bar marker prefix for the selected node.
    fn statusbar_markers(&self) -> String {
        let Some(markers) = self.header_markers() else {
            return String::new();
        };
        let mut parts = Vec::new();
        if markers.readonly {
            parts.push("只读");
        }
        if markers.bookmarked {
            parts.push("书签");
        }
        if markers.ghost {
            parts.push("排除搜索");
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("{}  -  ", parts.join(" / "))
        }
    }

    fn latest_message(&self) -> Option<&UiMessage> {
        self.messages.last()
    }
}

impl Render for ShellApp {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let background = Self::rgba(self.colors.background);
        let foreground = Self::rgba(self.colors.foreground);

        // 1. Menu bar slot (T8.2 attaches the concrete menu bar; the empty
        //    reserved region is kept when no component is attached).
        let menu_bar = self
            .state
            .visibility
            .menubar
            .then(|| div().flex().flex_row().w_full());

        // 2. Toolbar slot (T8.3 attaches the concrete toolbar).
        let toolbar = self
            .state
            .visibility
            .toolbar
            .then(|| div().flex().flex_row().w_full());

        // 3. Body row: tree sidebar + editor.
        let tree_slot = self.state.visibility.tree.then(|| {
            let mut column = div().flex().flex_col().w(px(180.0));
            if let Some(entity) = &self.tree {
                column = column.child(entity.clone());
            }
            column
        });

        let mut editor_column = div().flex().flex_col().flex_1().size_full();
        let editor_pane = self.pane.as_ref().map(|pane| pane.read(_cx).view().clone());
        if let Some(entity) = editor_pane {
            editor_column = editor_column.child(entity);
        }

        // 4. Status bar region (T8.4 attaches the concrete status bar; the
        //    current T4.4 projection keeps the node info / markers / message).
        let statusbar = self.state.visibility.statusbar.then(|| {
            let markers = self.statusbar_markers();
            let info = self.statusbar_text();
            let message = self
                .latest_message()
                .map(|msg| {
                    let prefix = match msg.kind {
                        MessageKind::Error => "Error: ",
                        MessageKind::Warning => "Warning: ",
                        MessageKind::Info => "",
                    };
                    format!("{}{}", prefix, msg.text)
                })
                .unwrap_or_default();
            let line = [markers, info, message]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("  -  ");
            div()
                .flex()
                .items_center()
                .px(px(12.0))
                .py(px(6.0))
                .text_color(foreground)
                .child(line)
        });

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(background)
            .text_color(foreground)
            .children(menu_bar)
            .children(toolbar)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .size_full()
                    .children(tree_slot)
                    .child(editor_column),
            )
            .children(statusbar)
    }
}

/// Load a `.ctb` / `.ctd` file or a multifile directory into a [`Document`].
///
/// Reuses the existing `ct-storage` load backends; this function does not
/// touch the format layer.
fn load_document(path: &Path) -> Result<Document, String> {
    if !path.exists() {
        return Err(format!("Document not found: {}", path.display()));
    }
    if path.is_dir() {
        return Ok(ct_storage::multifile::load_multifile(path)
            .map_err(|err| err.to_string())?
            .document);
    }
    match path.extension().and_then(|value| value.to_str()) {
        Some("ctb") => Ok(ct_storage::ctb::load_ctb(path)
            .map_err(|err| err.to_string())?
            .document),
        Some("ctd") => Ok(ct_storage::ctd::load_ctd(path)
            .map_err(|err| err.to_string())?
            .document),
        Some(other) => Err(format!(
            "Unsupported document type '.{other}': {}",
            path.display()
        )),
        None => Err(format!("Unrecognized document file: {}", path.display())),
    }
}

/// Persist a [`Document`] to `path` through the matching existing storage
/// backend.
fn persist_document(doc: &Document, path: &Path) -> Result<(), String> {
    if path.is_dir() {
        return ct_storage::multifile::save_multifile(path, doc).map_err(|err| err.to_string());
    }
    match path.extension().and_then(|value| value.to_str()) {
        Some("ctb") => ct_storage::ctb::save_ctb(path, doc).map_err(|err| err.to_string()),
        Some("ctd") => ct_storage::ctd::save_ctd(path, doc).map_err(|err| err.to_string()),
        Some(other) => Err(format!(
            "Unsupported document type '.{other}': {}",
            path.display()
        )),
        None => Err(format!("Unrecognized document file: {}", path.display())),
    }
}

/// Construct the root entity for `open_window` without a loaded document
/// (empty shell).
pub fn spawn_shell(
    state: ShellState,
    colors: ShellColors,
    commands: CommandRegistry,
    themes: ThemeRegistry,
    cx: &mut App,
) -> Entity<ShellApp> {
    spawn_shell_with_document(
        state,
        colors,
        commands,
        themes,
        None,
        None,
        StatusbarConfig::default(),
        LinkConfig::default(),
        PathBuf::new(),
        cx,
    )
}

/// Construct the root entity, attaching the tree / editor views when a
/// document is supplied.
#[allow(clippy::too_many_arguments)]
pub fn spawn_shell_with_document(
    state: ShellState,
    colors: ShellColors,
    commands: CommandRegistry,
    themes: ThemeRegistry,
    doc: Option<Arc<Document>>,
    doc_path: Option<PathBuf>,
    status_config: StatusbarConfig,
    link_config: LinkConfig,
    base_dir: PathBuf,
    cx: &mut App,
) -> Entity<ShellApp> {
    cx.new(|cx| {
        ShellApp::new(
            state,
            colors,
            commands,
            themes,
            doc,
            doc_path,
            status_config,
            link_config,
            base_dir,
            cx,
        )
    })
}
