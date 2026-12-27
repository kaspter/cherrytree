//! GPUI main-window shell view.
//!
//! The shell owns the [`ShellState`], the resolved theme colors, the built-in
//! command registry and the theme registry. It renders the persistent layout
//! regions: menu bar, toolbar, tree sidebar slot, editor slot and status bar.
//!
//! T4.4 integration attaches the real T4.2 [`TreeView`] and the T4.3
//! [`ReadonlyPane`] behind the slots, keeps the selected node in sync between
//! the two, composes the T4.4 status bar / header markers from the shared
//! display-free models, and dispatches link events through the T4.4 navigation
//! model. No editing action is wired in the M4 read-only wave.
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

    /// Loaded document; `None` keeps the T4.1 empty-window behavior.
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
    /// otherwise the T4.1 placeholder layout is preserved.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        state: ShellState,
        colors: ShellColors,
        commands: CommandRegistry,
        themes: ThemeRegistry,
        doc: Option<Arc<Document>>,
        status_config: StatusbarConfig,
        link_config: LinkConfig,
        base_dir: PathBuf,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial = doc
            .as_ref()
            .and_then(|doc| doc.tree.preorder().into_iter().next());

        let root = cx.entity().clone();

        let tree = doc.as_ref().map(|doc| {
            let entity =
                cx.new(|_cx| TreeView::new(doc.clone(), TreeIconConfig::default(), colors));
            let root = root.clone();
            entity.update(cx, |view, _cx| {
                view.set_on_select(Box::new(move |_window, app_cx, id| {
                    root.update(app_cx, |app, cx| app.select_node(id, cx));
                }));
            });
            entity
        });

        if let Some(tree) = &tree
            && let Some(id) = initial
        {
            tree.update(cx, |view, cx| view.reveal_and_select(id, cx));
        }

        let pane = match (&doc, initial) {
            (Some(doc), Some(id)) => Some(cx.new(|cx| {
                ReadonlyPane::new(doc, id, cx).expect("initial node exists in document")
            })),
            _ => None,
        };

        if let Some(pane) = &pane {
            let root = root.clone();
            pane.update(cx, |pane, cx| {
                pane.on_link_activated(cx, move |target, pane_cx| {
                    root.update(pane_cx, |app, cx| app.handle_link(target, cx));
                });
            });
        }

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
            selected: initial,
            messages: Vec::new(),
            opener: ShellOpener::default(),
            probe: ShellProbe,
        };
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

    /// Mark slots attached once the real views exist; placeholders stay reserved
    /// when no document is loaded.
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

    fn placeholder(label: &str, fg: Rgba) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_center()
            .px(px(12.0))
            .py(px(6.0))
            .text_color(fg)
            .child(label.to_string())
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

        let menu_bar = self
            .state
            .visibility
            .menubar
            .then(|| Self::placeholder("Menu bar (T4.1 shell placeholder)", foreground));
        let toolbar = self
            .state
            .visibility
            .toolbar
            .then(|| Self::placeholder("Toolbar (T4.1 shell placeholder)", foreground));

        let tree_slot = self.state.visibility.tree.then(|| {
            let mut column = div().flex().flex_col().w(px(180.0));
            match &self.tree {
                Some(entity) => column = column.child(entity.clone()),
                None => {
                    column =
                        column.child(Self::placeholder("Tree sidebar (T4.2 slot)", foreground));
                }
            }
            column
        });

        let mut editor_column = div().flex().flex_col().flex_1().size_full();
        let editor_pane = self.pane.as_ref().map(|pane| pane.read(_cx).view().clone());
        match editor_pane {
            Some(entity) => editor_column = editor_column.child(entity),
            None => {
                editor_column =
                    editor_column.child(Self::placeholder("Editor (T4.3 slot)", foreground));
            }
        }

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

/// Construct the root entity for `open_window` without a loaded document
/// (T4.1 compatible behavior).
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
            status_config,
            link_config,
            base_dir,
            cx,
        )
    })
}
