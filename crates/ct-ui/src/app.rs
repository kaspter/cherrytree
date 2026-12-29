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

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ct_core::{Document, NodeId};
use ct_editor::ReadonlyPane;
use ct_format::LinkTarget;
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, Rgba, Styled, Window, WindowBounds,
    WindowOptions, deferred, div, px, size,
};

use crate::bookmarks::is_bookmarked;
use crate::command_palette::{PaletteModel, PaletteRowState};
use crate::commands::CommandRegistry;
use crate::i18n::{I18n, StdEnv};
use crate::keys::KeyBinding;
use crate::lifecycle::{CloseDecision, CloseOutcome, DocumentLifecycle};
use crate::menu_bar::{AvailabilityCheck, MenuBarView, MenuModel, MenuSink};
use crate::navigation::{
    LinkConfig, MessageKind, Opener, PathProbe, UiMessage, find_anchor, resolve,
    truncate_anchor_name,
};
use crate::palette_view::PaletteView;
use crate::readonly::HeaderMarkers;
use crate::shell_state::{ShellState, Slot, ViewSlots};
use crate::statusbar::{
    StatusBarViewModel, StatusbarConfig, header_title, node_info_text_localized,
};
use crate::theme::{Color, ShellColors, ThemeRegistry};
use crate::title_bar::{
    MenubarHint, TitleBrand, TitleConfig, window_title_for_state, window_title_localized,
};
use crate::toolbar::{ToolbarModel, ToolbarSensitivity, ToolbarView};
use crate::tree::{TreeIconConfig, TreeView};
use crate::wiring::{Availability, CommandRouter, DispatchOutcome, RuntimeSensitivity};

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

/// Menu activation sink backed by a shared pending queue.
///
/// [`MenuSink::dispatch`] receives no GPUI context, so the sink only records
/// the command id; the shell drains the queue on the next render with a live
/// context and dispatches through the same [`CommandRouter`] as the toolbar
/// and shortcut entries.
#[derive(Clone)]
struct ShellMenuSink {
    pending: Arc<std::sync::Mutex<Vec<String>>>,
}

impl MenuSink for ShellMenuSink {
    fn dispatch(&self, action_id: &str) {
        if let Ok(mut queue) = self.pending.lock() {
            queue.push(action_id.to_string());
        }
    }
}

/// Root view of the application shell.
pub struct ShellApp {
    state: ShellState,
    colors: ShellColors,
    commands: CommandRegistry,
    themes: ThemeRegistry,

    /// i18n context resolved from the process environment at boot.
    i18n: I18n,
    /// Single dispatch router shared by menu, toolbar and shortcut entries.
    router: CommandRouter,
    /// Menu bar entity attached behind the reserved slot.
    menu_bar: Option<Entity<MenuBarView>>,
    /// Toolbar entity attached behind the reserved slot.
    toolbar: Option<Entity<ToolbarView>>,
    /// T8.7 command palette overlay entity; hidden unless [`Self::palette_open`].
    palette: Option<Entity<PaletteView>>,
    /// Whether the command palette overlay is currently shown.
    palette_open: bool,
    /// Keyboard focus handle for the root shell element. GPUI dispatches key
    /// events along the focused element's ancestor chain; without a tracked
    /// focus the root key-down listener registered below would be skipped.
    focus_handle: FocusHandle,
    /// Whether the one-time initial focus has been applied during the first
    /// frame; the root view must not steal focus on every subsequent render.
    initial_focus_applied: bool,
    /// Title derivation snapshot (`misc.win_title_doc_dir`).
    title_config: TitleConfig,
    /// Pending menu activations (see [`ShellMenuSink`]).
    pending: Arc<std::sync::Mutex<Vec<String>>>,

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
        let focus_handle = cx.focus_handle();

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

        let editable = doc
            .as_ref()
            .zip(selected)
            .and_then(|(d, id)| d.node(id))
            .map(|entry| crate::readonly::is_editable(&entry.data))
            .unwrap_or(false);
        let sensitivity = RuntimeSensitivity {
            document_open: doc.is_some(),
            node_editable: editable,
        };
        let router = CommandRouter::new(commands.clone(), sensitivity);

        let i18n = I18n::new(None, &StdEnv).unwrap_or_else(|_| {
            I18n::new(Some("en"), &StdEnv).expect("identity English catalog is infallible")
        });

        // Backend-readiness set shared by the menu bar and toolbar availability
        // predicates. The runtime sensitivity gate stays in the model snapshot
        // and the dispatch path; the predicate only reflects this wave's backend.
        let ready_ids: HashSet<&'static str> = router.ready_ids().clone();

        let pending: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();

        let menu_model = MenuModel::build(router.registry(), &i18n);
        let sink = Arc::new(ShellMenuSink {
            pending: pending.clone(),
        });
        let menu_ready = ready_ids.clone();
        let menu_availability: AvailabilityCheck =
            Arc::new(move |id: &str| menu_ready.contains(id));
        let menu_bar = Some(cx.new(|_cx| {
            MenuBarView::new_with_availability(menu_model, colors, Some(sink), menu_availability)
        }));

        let toolbar_model = ToolbarModel::from_registry_localized(
            router.registry(),
            &i18n,
            ToolbarSensitivity {
                document_open: doc.is_some(),
                node_editable: editable,
            },
            true,
        )
        .expect("frozen toolbar layout resolves against the registry");
        let mut toolbar_model = toolbar_model;
        toolbar_model.apply_availability(|id| ready_ids.contains(id));
        let toolbar = Some(cx.new(|_cx| ToolbarView::new(toolbar_model, colors)));

        let toolbar_root = cx.entity().clone();
        if let Some(toolbar_entity) = &toolbar {
            let toolbar_ready = ready_ids.clone();
            toolbar_entity.update(cx, |view, _cx| {
                view.set_availability(Arc::new(move |id: &str| toolbar_ready.contains(id)));
                view.set_on_activate(Arc::new(move |command_id, _window, cx: &mut App| {
                    toolbar_root.update(cx, |app, cx| app.dispatch(command_id, cx));
                }));
            });
        }

        // T8.7 command palette: model derived solely from the registry; the
        // shell injects the router availability projection and routes
        // activations back through the shared dispatch entry. The router clone
        // carries the construction-time sensitivity snapshot, matching the
        // toolbar model snapshot precedent; the gate is re-checked at dispatch.
        let palette_model = PaletteModel::from_registry(router.registry())
            .expect("palette model builds from the built-in registry");
        let palette = Some(cx.new(|_cx| PaletteView::new(palette_model, colors, i18n.clone())));
        if let Some(palette_entity) = &palette {
            let palette_router = router.clone();
            let palette_root = cx.entity().clone();
            palette_entity.update(cx, |view, _cx| {
                view.set_availability(Arc::new(move |id: &str| {
                    match palette_router.availability(id) {
                        Availability::Enabled => PaletteRowState::Enabled,
                        Availability::Disabled => PaletteRowState::Disabled,
                        Availability::Pending => PaletteRowState::Pending,
                        Availability::Unknown => PaletteRowState::Unknown,
                    }
                }));
                let activate_root = palette_root.clone();
                view.set_on_activate(Arc::new(move |id, _window, cx: &mut App| {
                    activate_root.update(cx, |app, cx| app.dispatch(id, cx));
                }));
                let close_root = palette_root.clone();
                view.set_on_close(Arc::new(move |_window, cx: &mut App| {
                    close_root.update(cx, |app, _cx| app.palette_open = false);
                }));
            });
        }

        let mut app = Self {
            state,
            colors,
            commands,
            themes,
            i18n,
            router,
            menu_bar,
            toolbar,
            palette,
            palette_open: false,
            focus_handle,
            initial_focus_applied: false,
            title_config: TitleConfig::default(),
            pending,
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
        app.state.slots.menu_bar = Slot::Attached;
        app.state.slots.toolbar = Slot::Attached;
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

    /// i18n context resolved at boot.
    pub fn i18n(&self) -> &I18n {
        &self.i18n
    }

    /// Shared command router (menu / toolbar / shortcut dispatch).
    pub fn router(&self) -> &CommandRouter {
        &self.router
    }

    /// Recompute the document-open / editable sensitivity snapshot from the
    /// current shell state.
    fn refresh_sensitivity(&mut self) {
        self.router.set_sensitivity(RuntimeSensitivity {
            document_open: self.doc.is_some(),
            node_editable: self.editable(),
        });
    }

    /// Drain activations recorded by the menu sink and dispatch them with a
    /// live context.
    fn drain_pending(&mut self, cx: &mut Context<Self>) {
        let drained: Vec<String> = match self.pending.lock() {
            Ok(mut queue) => std::mem::take(&mut *queue),
            Err(_) => Vec::new(),
        };
        for id in drained {
            self.dispatch(&id, cx);
        }
    }

    /// Single dispatch entry shared by the menu sink, toolbar callback and
    /// shortcut routing. The router classifies the command; only Ready-enabled
    /// ids reach a backend hook.
    pub fn dispatch(&mut self, id: &str, cx: &mut Context<Self>) {
        match self.router.classify(id) {
            DispatchOutcome::Executed(_) => self.dispatch_ready(id, cx),
            DispatchOutcome::SkippedPending(_) => {
                self.messages.push(UiMessage::warning(format!(
                    "Action '{id}' is not implemented yet (deferred to a later wave)."
                )));
                cx.notify();
            }
            DispatchOutcome::SkippedUnavailable(_) => {
                self.messages.push(UiMessage::warning(format!(
                    "Action '{id}' is currently unavailable."
                )));
                cx.notify();
            }
            DispatchOutcome::SkippedUnknown(_) => {
                self.messages
                    .push(UiMessage::error(format!("Unknown action '{id}'.")));
                cx.notify();
            }
        }
    }

    /// Run the backend hook for a command the router classified as Ready.
    fn dispatch_ready(&mut self, id: &str, cx: &mut Context<Self>) {
        match id {
            "toggle_show_tree" => {
                self.state.toggle_tree();
                cx.notify();
            }
            "toggle_show_menubar" => {
                self.state.toggle_menu_bar();
                cx.notify();
            }
            "toggle_show_toolbar" => {
                self.state.toggle_toolbar();
                cx.notify();
            }
            "toggle_show_statusbar" => {
                self.state.toggle_statusbar();
                cx.notify();
            }
            "ct_save" => {
                if let Err(err) = self.save_document(cx) {
                    self.messages.push(UiMessage::warning(err));
                }
            }
            "command_palette" => {
                self.palette_open = true;
                if let Some(palette) = &self.palette {
                    palette.update(cx, |view, cx| view.reset(cx));
                }
                cx.notify();
            }
            other => {
                self.messages.push(UiMessage::warning(format!(
                    "Action '{other}' has no handler in this wave."
                )));
                cx.notify();
            }
        }
        self.refresh_sensitivity();
    }

    /// Resolved accelerator for the menubar toggle, used by the title hint.
    fn menubar_shortcut(&self) -> Option<String> {
        self.router
            .by_id("toggle_show_menubar")
            .and_then(|def| def.binding.as_ref())
            .map(|binding| binding.display())
    }

    /// Compose the window title from the lifecycle, visibility and i18n.
    fn compose_title(&self) -> String {
        let menubar = MenubarHint {
            visible: self.state.visibility.menubar,
            shortcut: self.menubar_shortcut(),
        };
        window_title_localized(
            self.state.lifecycle(),
            &self.title_config,
            &TitleBrand::default(),
            &menubar,
            &self.i18n,
        )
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
    ///
    /// The initial WM name is derived through [`window_title_for_state`] from the
    /// lifecycle (dirty prefix + persisted path) and brand, matching the
    /// title-bar composition used by the render loop. The i18n-resolved title
    /// replaces it on the first frame; the render path keeps it in sync on open,
    /// save, selection and dirty-state changes.
    pub fn window_options(state: &ShellState, cx: &App) -> WindowOptions {
        let bounds = Bounds::centered(
            None,
            size(
                px(state.geometry.width as f32),
                px(state.geometry.height as f32),
            ),
            cx,
        );
        let initial_title =
            window_title_for_state(state, &TitleConfig::default(), &TitleBrand::default(), None);
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui_kit::TitlebarOptions {
                title: Some(initial_title.into()),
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
            parts.push(self.i18n.tr("Read Only"));
        }
        if markers.bookmarked {
            parts.push(self.i18n.tr("Bookmarks"));
        }
        if markers.ghost {
            parts.push(self.i18n.tr("Exclude from Searches"));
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

impl Focusable for ShellApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ShellApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Drain activations recorded by the menu sink before composing the
        // frame, so the three entries share one dispatch path.
        self.drain_pending(cx);

        // One-time initial focus on the root shell element. GPUI dispatches
        // keys along the focused element's ancestor chain; without this the
        // root key-down listener is skipped. The flag keeps later frames from
        // stealing focus back to the shell.
        if !self.initial_focus_applied {
            self.initial_focus_applied = true;
            window.focus(&self.focus_handle, cx);
        }

        // Keep the window title in sync with the lifecycle / visibility.
        let title = self.compose_title();
        if title != self.state.title {
            self.state.title = title.clone();
            window.set_window_title(&title);
        }

        let background = Self::rgba(self.colors.background);
        let foreground = Self::rgba(self.colors.foreground);

        // 1. Menu bar slot: concrete T8.2 menu bar view.
        let menu_bar = self.state.visibility.menubar.then(|| {
            let entity = self.menu_bar.clone();
            div().flex().flex_row().w_full().children(entity)
        });

        // 2. Toolbar slot: concrete T8.3 toolbar view.
        let toolbar = self.state.visibility.toolbar.then(|| {
            let entity = self.toolbar.clone();
            div().flex().flex_row().w_full().children(entity)
        });

        // 3. Body row: tree sidebar + editor.
        let tree_slot = self.state.visibility.tree.then(|| {
            let mut column = div().flex().flex_col().w(px(180.0));
            if let Some(entity) = &self.tree {
                column = column.child(entity.clone());
            }
            column
        });

        let mut editor_column = div().flex().flex_col().flex_1().size_full();
        let editor_pane = self.pane.as_ref().map(|pane| pane.read(cx).view().clone());
        if let Some(entity) = editor_pane {
            editor_column = editor_column.child(entity);
        }

        // 4. Status bar region: T8.4 status-bar view model (node info, i18n
        //    localized); the marker prefix and latest message stay with the
        //    existing app projection.
        let statusbar = self.state.visibility.statusbar.then(|| {
            let markers = self.statusbar_markers();
            let info = match self.doc.as_ref() {
                Some(doc) => {
                    node_info_text_localized(doc, self.selected, &self.status_config, &self.i18n)
                }
                None => "No document loaded".to_string(),
            };
            let vm = StatusBarViewModel::from_parts(&self.status_config, String::new(), info);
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
            let line = [markers, vm.node_info, message]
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

        // Root key-down listener: normalize the keystroke, resolve it through
        // the registry and dispatch through the same router as the menu and
        // toolbar entries.
        let app_root = cx.entity().clone();
        let root = div()
            .flex()
            .flex_col()
            .size_full()
            .bg(background)
            .text_color(foreground)
            .track_focus(&self.focus_handle)
            .on_key_down(move |event: &KeyDownEvent, window, cx: &mut App| {
                // While the palette overlay is open, forward every keystroke to
                // the palette view (GPUI does not dispatch keys to an unfocused
                // child). The palette routes printable chars, Up/Down, Enter,
                // Escape; control/alt/function chords are left to the shell.
                let palette = app_root.read(cx).palette.clone();
                if app_root.read(cx).palette_open
                    && let Some(palette) = palette
                {
                    palette.update(cx, |view, cx| view.handle_key(event, window, cx));
                    return;
                }
                let binding = KeyBinding::from_parts(
                    event.keystroke.modifiers.control,
                    event.keystroke.modifiers.shift,
                    event.keystroke.modifiers.alt,
                    event.keystroke.modifiers.platform,
                    event.keystroke.key.as_str(),
                );
                let target = app_root
                    .read(cx)
                    .router
                    .lookup_binding(&binding)
                    .map(|def| def.id);
                if let Some(id) = target {
                    app_root.update(cx, |app, cx| app.dispatch(id, cx));
                }
            });

        // Palette overlay: deferred draw at priority 2 so it floats above the
        // menu dropdown (priority 1) and the ordinary content without pushing
        // the main layout down.
        let palette_overlay = self
            .palette_open
            .then(|| self.palette.clone())
            .flatten()
            .map(|palette| deferred(palette).with_priority(2));

        root.children(menu_bar)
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
            .children(palette_overlay)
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
