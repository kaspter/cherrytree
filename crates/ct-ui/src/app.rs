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

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use ct_core::{Document, NodeContent, NodeId};
use ct_editor::{
    CommandOutcome, EditablePane, ListKind, MarkKind, MoveDirection, MoveUnit, NumberStyle,
    ReadonlyPane, RichCommand, TextAlign, install_editor_keybindings,
};
use ct_format::LinkTarget;
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, Rgba, Styled, Window, WindowBounds,
    WindowOptions, deferred, div, px, size,
};

use crate::bookmarks::is_bookmarked;
use crate::command_palette::{PaletteModel, PaletteRowState};
use crate::commands::CommandRegistry;
use crate::doc_session::DocSession;
use crate::find_bar::{
    FindBarHost, FindBarMode, FindBarOptions, FindBarStatus, FindBarView, FindDirection, FindScope,
};
use crate::find_dialog::{self, FindAction};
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
use crate::rich_ops::{
    self, CharFormatAction, CodeboxAction, ListAction, ObjectAction, ParagraphAction,
    ParagraphAlign, RichAction, RichIntent, RichOpError, TableAction, TextTransform,
};
use crate::shell_state::{ShellState, Slot, ViewSlots};
use crate::statusbar::{
    StatusBarViewModel, StatusbarConfig, cursor_label, header_title, node_info_text_localized,
};
use crate::theme::{Color, ShellColors, ThemeRegistry};
use crate::title_bar::{
    MenubarHint, TitleBrand, TitleConfig, window_title_for_state, window_title_localized,
};
use crate::toolbar::{ToolbarModel, ToolbarSensitivity, ToolbarView};
use crate::tree::{TreeAction, TreeIconConfig, TreeOp, TreeView, first_match, match_count};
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

/// Host request recorded by the bar trait and drained by the shell on the next
/// frame with a live GPUI context.
///
/// The [`FindBarHost`] trait methods are invoked by the frozen `find_bar` view
/// without a context, while the editor search/replace methods require a
/// `Context<EditablePane>`; the adapter therefore records the intent and the
/// shell executes it from [`ShellApp::drain_find_host`].
enum HostRequest {
    Find {
        query: String,
        case_sensitive: bool,
        regex: bool,
        backward: bool,
    },
    Next {
        backward: bool,
    },
    ReplaceCurrent {
        replacement: String,
    },
    ReplaceAll {
        replacement: String,
    },
    Close,
    Locate {
        query: String,
    },
}

/// Shared mutable state behind the bar-host adapter: the cached counter and
/// the pending requests recorded without a GPUI context.
#[derive(Default)]
struct HostState {
    cached: FindBarStatus,
    pending: Vec<HostRequest>,
    /// Query that already produced a fresh search; used to decide whether an
    /// iteration request must instead re-run a fresh search after the user
    /// changed the query text (the frozen bar issues no fresh-search effect on
    /// typing).
    last_query: Option<String>,
}

/// Bar-host adapter owned by the shell.
struct ShellFindHost {
    state: Rc<RefCell<HostState>>,
}

impl FindBarHost for ShellFindHost {
    fn find(
        &mut self,
        query: &str,
        options: FindBarOptions,
        direction: FindDirection,
    ) -> Result<FindBarStatus, UiMessage> {
        let backward = matches!(direction, FindDirection::Backward);
        let mut state = self.state.borrow_mut();
        state.pending.push(HostRequest::Find {
            query: query.to_owned(),
            case_sensitive: options.case_sensitive,
            regex: options.regex,
            backward,
        });
        Ok(state.cached)
    }

    fn find_next(&mut self) -> Result<FindBarStatus, UiMessage> {
        let mut state = self.state.borrow_mut();
        state.pending.push(HostRequest::Next { backward: false });
        Ok(state.cached)
    }

    fn find_previous(&mut self) -> Result<FindBarStatus, UiMessage> {
        let mut state = self.state.borrow_mut();
        state.pending.push(HostRequest::Next { backward: true });
        Ok(state.cached)
    }

    fn replace_current(&mut self, replacement: &str) -> Result<FindBarStatus, UiMessage> {
        let mut state = self.state.borrow_mut();
        state.pending.push(HostRequest::ReplaceCurrent {
            replacement: replacement.to_owned(),
        });
        Ok(state.cached)
    }

    fn replace_all(&mut self, replacement: &str) -> Result<FindBarStatus, UiMessage> {
        let mut state = self.state.borrow_mut();
        state.pending.push(HostRequest::ReplaceAll {
            replacement: replacement.to_owned(),
        });
        Ok(state.cached)
    }

    fn status(&self) -> FindBarStatus {
        self.state.borrow().cached
    }

    fn close(&mut self) {
        self.state.borrow_mut().pending.push(HostRequest::Close);
    }

    fn open_tree_locate(&mut self, query: &str) -> Result<(), UiMessage> {
        self.state.borrow_mut().pending.push(HostRequest::Locate {
            query: query.to_owned(),
        });
        Ok(())
    }
}

/// Which side of the body row currently owns keyboard focus.
///
/// The shell tracks the target explicitly so the registered
/// `toggle_focus_tree_text` command (Ctrl+Tab) can alternate between the tree
/// sidebar and the editor pane the same way the upstream main window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum FocusTarget {
    /// Tree sidebar owns the focus.
    Tree,
    /// Editor / read-only pane owns the focus (default after a document loads).
    #[default]
    Editor,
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
    /// Which body pane the last focus toggle / tree action selected.
    focus_target: FocusTarget,
    /// Whether the editor-pane initial focus has been installed after the
    /// document attached; guarded so later frames do not refocus on every
    /// render.
    pane_focus_applied: bool,
    /// Whether the find / locate bar was parked over the root handle on the
    /// previous frame; used to restore the recorded pane focus after close.
    prev_bar_open: bool,
    /// Title derivation snapshot (`misc.win_title_doc_dir`).
    title_config: TitleConfig,
    /// Pending menu activations (see [`ShellMenuSink`]).
    pending: Arc<std::sync::Mutex<Vec<String>>>,

    /// Mutable document session (document, selection, dirty flag, caret).
    session: DocSession,
    status_config: StatusbarConfig,
    link_config: LinkConfig,
    /// Directory used to resolve relative file/folder links.
    base_dir: PathBuf,

    tree: Option<Entity<TreeView>>,
    /// Editable editor pane, present when the selected node is writable.
    editor: Option<Entity<EditablePane>>,
    /// Read-only viewer pane, present when the selected node is locked.
    viewer: Option<Entity<ReadonlyPane>>,
    /// Find / replace bar overlay entity.
    find_bar: Option<Entity<FindBarView>>,
    /// Host adapter bridging the bar trait onto the shell/editor.
    find_host: Rc<RefCell<Box<dyn FindBarHost>>>,
    /// Shared host state (cached counter + pending requests).
    host_state: Rc<RefCell<HostState>>,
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
        let focus_handle = cx.focus_handle();

        let session = DocSession::new(doc.as_ref().map(|arc| (**arc).clone()));

        let lifecycle = match doc.as_ref() {
            Some(_) => DocumentLifecycle::opened(doc_path.unwrap_or_default()),
            None => DocumentLifecycle::new_empty(),
        };

        let editable = session.selected_editable();
        let sensitivity = RuntimeSensitivity {
            document_open: session.document().is_some(),
            node_editable: editable,
        };
        let router = CommandRouter::new(commands.clone(), sensitivity);

        let host_state = Rc::new(RefCell::new(HostState::default()));
        let find_host: Rc<RefCell<Box<dyn FindBarHost>>> =
            Rc::new(RefCell::new(Box::new(ShellFindHost {
                state: host_state.clone(),
            })));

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
                view.set_on_close(Arc::new(move |window, cx: &mut App| {
                    close_root.update(cx, |app, cx| {
                        app.palette_open = false;
                        // Hand keyboard focus back to the tree / editor pane:
                        // while the overlay is open the shell root owns focus.
                        app.apply_focus_target(Some(window), cx);
                    });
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
            focus_target: FocusTarget::Editor,
            pane_focus_applied: false,
            prev_bar_open: false,
            title_config: TitleConfig::default(),
            pending,
            session,
            status_config,
            link_config,
            base_dir,
            tree: None,
            editor: None,
            viewer: None,
            find_bar: None,
            find_host,
            host_state,
            messages: Vec::new(),
            opener: ShellOpener::default(),
            probe: ShellProbe,
        };
        // Install the gpui-rich default editor keybindings once at startup
        // (idempotent).
        install_editor_keybindings(cx);
        app.attach_document(doc, cx);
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
        self.session.document()
    }

    /// Current cursor / selected node id.
    pub fn selected_node(&self) -> Option<NodeId> {
        self.session.selected()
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
            document_open: self.session.document().is_some(),
            node_editable: self.editable(),
        });
    }

    /// Move the GPUI focus to the pane recorded in [`Self::focus_target`].
    ///
    /// The window is only available on the shortcut/keyboard dispatch path;
    /// menu / toolbar activations that run without a window leave the focus
    /// target recorded and apply it on the next key-driven dispatch.
    fn apply_focus_target(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let Some(window) = window else {
            return;
        };
        match self.focus_target {
            FocusTarget::Tree => self.focus_tree(window, cx),
            FocusTarget::Editor => self.focus_editor(window, cx),
        }
    }

    /// Give the tree sidebar keyboard focus.
    fn focus_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tree) = &self.tree {
            tree.update(cx, |view, cx| view.focus(window, cx));
        }
    }

    /// Give the active editor / read-only pane keyboard focus.
    fn focus_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = &self.editor {
            editor.update(cx, |pane, cx| pane.focus(window, cx));
        } else if let Some(viewer) = &self.viewer {
            let handle = viewer.read(cx).view().read(cx).focus_handle(cx);
            handle.focus(window, cx);
        }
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
        self.dispatch_inner(None, id, cx);
    }

    /// Shortcut-routing entry that carries the active window so focus-target
    /// commands can move the GPUI focus handle directly.
    pub fn dispatch_with_window(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.dispatch_inner(Some(window), id, cx);
    }

    fn dispatch_inner(&mut self, window: Option<&mut Window>, id: &str, cx: &mut Context<Self>) {
        match self.router.classify(id) {
            DispatchOutcome::Executed(_) => self.dispatch_ready(window, id, cx),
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
    fn dispatch_ready(&mut self, window: Option<&mut Window>, id: &str, cx: &mut Context<Self>) {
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
            "toggle_focus_tree_text" => {
                self.focus_target = match self.focus_target {
                    FocusTarget::Tree => FocusTarget::Editor,
                    FocusTarget::Editor => FocusTarget::Tree,
                };
                self.apply_focus_target(window, cx);
            }
            "ct_save" => {
                if let Err(err) = self.save_document(cx) {
                    self.messages.push(UiMessage::warning(err));
                }
            }
            "command_palette" => {
                self.palette_open = true;
                if let Some(palette) = &self.palette {
                    // Re-project availability from the live router: the
                    // construction-time closure captured a startup sensitivity
                    // snapshot (no document open), which left every document /
                    // editable command permanently disabled in the palette.
                    let palette_router = self.router.clone();
                    palette.update(cx, |view, cx| {
                        view.set_availability(Arc::new(move |id: &str| {
                            match palette_router.availability(id) {
                                Availability::Enabled => PaletteRowState::Enabled,
                                Availability::Disabled => PaletteRowState::Disabled,
                                Availability::Pending => PaletteRowState::Pending,
                                Availability::Unknown => PaletteRowState::Unknown,
                            }
                        }));
                        view.reset(cx);
                    });
                }
                // Move keyboard focus onto the shell root while the overlay is
                // open: a focused editable pane keeps its gpui-rich key context
                // active and would swallow Enter/Backspace/Escape as editor
                // actions before the palette forwarder sees them.
                if let Some(window) = window {
                    self.focus_handle.focus(window, cx);
                }
                cx.notify();
            }
            // Tree structural / selection commands.
            "tree_add_node" => {
                if let Some(id) = self.tree_cursor() {
                    self.tree_command(TreeOp::AddSibling { target: id }, cx);
                }
            }
            "tree_add_subnode" => {
                if let Some(id) = self.tree_cursor() {
                    self.tree_command(TreeOp::AddChild { target: id }, cx);
                }
            }
            "tree_node_prop" => self.tree_command_begin_rename(cx),
            "tree_node_del" => self.tree_command_delete(cx),
            "tree_node_up" => {
                if let Some(id) = self.tree_cursor() {
                    self.tree_command(TreeOp::MoveUp { id }, cx);
                }
            }
            "tree_node_down" => {
                if let Some(id) = self.tree_cursor() {
                    self.tree_command(TreeOp::MoveDown { id }, cx);
                }
            }
            "tree_node_left" => {
                if let Some(id) = self.tree_cursor() {
                    self.tree_command(TreeOp::Outdent { id }, cx);
                }
            }
            "tree_node_right" => {
                if let Some(id) = self.tree_cursor() {
                    self.tree_command(TreeOp::Indent { id }, cx);
                }
            }
            "node_bookmark" | "node_unbookmark" => {
                if let Some(id) = self.tree_cursor() {
                    self.tree_command(TreeOp::ToggleBookmark { id }, cx);
                }
            }
            // Editor: history / clipboard / delete.
            "act_undo" => self.editor_command(|pane, cx| pane.undo(cx), cx),
            "act_redo" => self.editor_command(|pane, cx| pane.redo(cx), cx),
            "copy_plain" | "copy_row" => self.editor_command(|pane, cx| pane.copy(cx), cx),
            "cut_plain" | "cut_row" => self.editor_command(|pane, cx| pane.cut(cx), cx),
            "paste_plain" => self.editor_command(|pane, cx| pane.paste(cx), cx),
            "del_row" => self.editor_command(
                |pane, cx| {
                    pane.dispatch_rich(
                        RichCommand::Delete {
                            direction: MoveDirection::Backward,
                            unit: MoveUnit::Grapheme,
                        },
                        cx,
                    )
                },
                cx,
            ),
            // Editor: format marks.
            "fmt_bold" => self.editor_mark(MarkKind::Bold, cx),
            "fmt_italic" => self.editor_mark(MarkKind::Italic, cx),
            "fmt_underline" => self.editor_mark(MarkKind::Underline, cx),
            "fmt_strikethrough" => self.editor_mark(MarkKind::Strikethrough, cx),
            "fmt_monospace" => self.editor_mark(MarkKind::InlineCode, cx),
            "fmt_rm" => self.editor_command(|pane, cx| pane.clear_formatting(cx), cx),
            other => {
                if self.dispatch_rich_command(other, None, cx) {
                    return;
                }
                if let Some(action) = find_dialog::action_for_command(other) {
                    self.dispatch_find_action(action, cx);
                } else {
                    self.messages.push(UiMessage::warning(format!(
                        "Action '{other}' has no handler in this wave."
                    )));
                    cx.notify();
                }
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
        self.session.selected_editable()
    }

    /// Header markers for the selected node: read-only / bookmarked / excluded.
    pub fn header_markers(&self) -> Option<HeaderMarkers> {
        let doc = self.session.document()?;
        let id = self.session.selected()?;
        let entry = doc.node(id)?;
        Some(HeaderMarkers::new(&entry.data, is_bookmarked(doc, id)))
    }

    /// Window header title for the selected node (hierarchical when configured).
    pub fn header_title(&self) -> String {
        let Some(doc) = self.session.document() else {
            return self.state.title.clone();
        };
        let Some(id) = self.session.selected() else {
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
        let attached = self.session.document().is_some();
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
    fn attach_document(&mut self, document: Option<Arc<Document>>, cx: &mut Context<Self>) {
        self.release_document();
        let root = cx.entity().clone();
        let Some(document) = document else {
            self.attach_slots();
            return;
        };
        let initial = document.tree.preorder().into_iter().next();

        let tree_entity =
            cx.new(|_cx| TreeView::new(document.clone(), TreeIconConfig::default(), self.colors));
        let tree_root = root.clone();
        tree_entity.update(cx, |view, _cx| {
            let tr = tree_root.clone();
            view.set_on_select(Box::new(move |window, app_cx, id| {
                tr.update(app_cx, |app, cx| {
                    app.handle_tree_select(Some(window), id, cx)
                });
            }));
            let tr2 = tree_root.clone();
            view.set_on_action(Box::new(move |window, app_cx, action| {
                tr2.update(app_cx, |app, cx| {
                    app.handle_tree_action(Some(window), action, cx)
                });
            }));
        });
        if let Some(id) = initial {
            tree_entity.update(cx, |view, cx| view.reveal_and_select(id, cx));
        }

        let find_bar =
            cx.new(|_cx| FindBarView::new(self.find_host.clone(), self.colors, self.i18n.clone()));

        self.session.attach((*document).clone());
        self.tree = Some(tree_entity);
        self.find_bar = Some(find_bar);

        if let Some(id) = initial {
            self.render_node(id, cx);
        }
        self.attach_slots();
    }

    /// Release the current document and its tree / editor views.
    fn release_document(&mut self) {
        self.session.release();
        self.tree = None;
        self.editor = None;
        self.viewer = None;
        self.attach_slots();
    }

    /// Rebuild the editable editor pane for `id` and register its callbacks.
    fn build_editor(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let Some(doc) = self.session.document() else {
            return;
        };
        let root = cx.entity().clone();
        let entity = cx.new(|cx| {
            EditablePane::new(doc, id, true, cx).expect("initial node exists in document")
        });
        entity.update(cx, |pane, cx| {
            let er = root.clone();
            pane.on_content_changed(cx, move |node_id, content, pane_cx| {
                er.update(pane_cx, |app, cx| {
                    app.on_editor_content_changed(node_id, content, cx)
                });
            });
            let er = root.clone();
            pane.on_selection_changed(cx, move |pos, pane_cx| {
                er.update(pane_cx, |app, cx| app.on_editor_selection_changed(pos, cx));
            });
            let er = root.clone();
            pane.on_link_activated(cx, move |target, pane_cx| {
                er.update(pane_cx, |app, cx| app.handle_link(target, cx));
            });
        });
        self.editor = Some(entity);
    }

    /// Rebuild the read-only viewer pane for `id`.
    fn build_viewer(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let Some(doc) = self.session.document() else {
            return;
        };
        let root = cx.entity().clone();
        let entity =
            cx.new(|cx| ReadonlyPane::new(doc, id, cx).expect("initial node exists in document"));
        entity.update(cx, |pane, cx| {
            let er = root.clone();
            pane.on_link_activated(cx, move |target, pane_cx| {
                er.update(pane_cx, |app, cx| app.handle_link(target, cx));
            });
        });
        self.viewer = Some(entity);
    }

    /// Render `id` in the editor or viewer, matching the node's editable flag;
    /// rebuilds the pane only when the policy type changes.
    fn render_node(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let Some(doc) = self.session.document() else {
            return;
        };
        let editable = self.session.selected_editable();
        if editable {
            self.viewer = None;
            let reused = self.editor.as_ref().is_some_and(|editor| {
                editor.update(cx, |pane, cx| pane.show_node(doc, id, true, cx))
            });
            if !reused {
                self.editor = None;
                self.build_editor(id, cx);
            }
        } else {
            self.editor = None;
            let reused = self
                .viewer
                .as_ref()
                .is_some_and(|viewer| viewer.update(cx, |pane, cx| pane.show_node(doc, id, cx)));
            if !reused {
                self.viewer = None;
                self.build_viewer(id, cx);
            }
        }
    }

    /// Refresh the tree snapshot after a document mutation.
    ///
    /// The snapshot push is deferred to the end of the effect cycle: a tree
    /// action (inline rename commit, drop, drag) is emitted while the
    /// [`TreeView`] update is still on the stack, so updating the entity
    /// synchronously would re-enter it and panic.
    fn refresh_tree_snapshot(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.session.document() else {
            return;
        };
        let Some(tree) = &self.tree else {
            return;
        };
        let snapshot = Arc::new(doc.clone());
        let tree = tree.clone();
        cx.defer(move |cx| {
            tree.update(cx, |view, cx| view.set_document(snapshot, cx));
        });
    }

    /// Editor content changed: write the body back into the core document and
    /// mark the lifecycle dirty.
    fn on_editor_content_changed(
        &mut self,
        id: NodeId,
        content: NodeContent,
        cx: &mut Context<Self>,
    ) {
        match self.session.write_back_content(id, content) {
            Ok(()) => {
                self.state.lifecycle.mark_modified();
            }
            Err(err) => self.messages.push(UiMessage::warning(err)),
        }
        self.refresh_sensitivity();
        cx.notify();
    }

    /// Editor caret moved: project the 1-based line/column into the status bar.
    fn on_editor_selection_changed(&mut self, pos: Option<(usize, usize)>, cx: &mut Context<Self>) {
        self.session.set_cursor_1based(pos);
        cx.notify();
    }

    /// Current tree cursor node; `None` when no node is selected.
    fn tree_cursor(&self) -> Option<NodeId> {
        self.session.selected()
    }

    /// Apply a tree operation to the session, refresh the tree snapshot and the
    /// active pane; rejected operations record an error in the message stack.
    fn tree_command(&mut self, op: TreeOp, cx: &mut Context<Self>) {
        match self.session.apply_tree_op(&op) {
            Ok(_result) => {
                self.state.lifecycle.mark_modified();
                self.refresh_tree_snapshot(cx);
                if let Some(id) = self.session.selected() {
                    self.render_node(id, cx);
                }
                self.refresh_sensitivity();
                cx.notify();
            }
            Err(err) => self.messages.push(UiMessage::error(err.to_string())),
        }
    }

    /// Delete the selected roots from the tree.
    fn tree_command_delete(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let ids = tree.read(cx).selected_roots();
        if ids.is_empty() {
            return;
        }
        self.tree_command(TreeOp::Delete { ids }, cx);
    }

    /// Begin inline renaming on the tree cursor (F2 entry; the rename buffer
    /// lives in the tree view). The menu/command entry records the status hint;
    /// the actual inline editor is opened by the tree view's F2 handler.
    fn tree_command_begin_rename(&mut self, cx: &mut Context<Self>) {
        if self.tree_cursor().is_none() {
            return;
        }
        self.messages.push(UiMessage::info(
            "Inline rename: press F2 in the tree, or use the node properties panel (M11)."
                .to_string(),
        ));
        cx.notify();
    }

    /// Route a semantic tree action emitted by the sidebar into the operation
    /// layer or the selection/filter projection.
    fn handle_tree_action(
        &mut self,
        window: Option<&mut Window>,
        action: TreeAction,
        cx: &mut Context<Self>,
    ) {
        match action {
            TreeAction::Select { id, .. }
            | TreeAction::Activate(id)
            | TreeAction::MoveCursor { cursor: id, .. } => {
                self.handle_tree_select(window, id, cx);
            }
            TreeAction::ToggleExpand(_id) => {
                // The tree view toggles its expansion state before emitting
                // this notification. Updating the tree synchronously here
                // would re-enter the entity while its own update is still on
                // the stack (`cannot update TreeView while it is already
                // being updated`), so the shell only acknowledges the event.
            }
            TreeAction::CommitRename { id, name } => {
                self.tree_command(TreeOp::Rename { id, name }, cx);
            }
            TreeAction::CancelRename | TreeAction::BeginRename(_) => {}
            TreeAction::AddChild(target) => {
                self.tree_command(TreeOp::AddChild { target }, cx);
            }
            TreeAction::AddSibling(target) => {
                self.tree_command(TreeOp::AddSibling { target }, cx);
            }
            TreeAction::Delete(ids) => {
                self.tree_command(TreeOp::Delete { ids }, cx);
            }
            TreeAction::MoveUp(id) => {
                self.tree_command(TreeOp::MoveUp { id }, cx);
            }
            TreeAction::MoveDown(id) => {
                self.tree_command(TreeOp::MoveDown { id }, cx);
            }
            TreeAction::Indent(id) => {
                self.tree_command(TreeOp::Indent { id }, cx);
            }
            TreeAction::Outdent(id) => {
                self.tree_command(TreeOp::Outdent { id }, cx);
            }
            TreeAction::Drop {
                source,
                target,
                position,
                keep_focus,
            } => {
                self.tree_command(
                    TreeOp::Drop {
                        source,
                        target,
                        position,
                        keep_focus,
                    },
                    cx,
                );
            }
            TreeAction::ToggleBookmark(id) => {
                self.tree_command(TreeOp::ToggleBookmark { id }, cx);
            }
            TreeAction::FilterChanged(query) => self.tree_set_filter(query, cx),
            TreeAction::ClearFilter => self.tree_set_filter(String::new(), cx),
            TreeAction::Reveal(id) => {
                if let Some(tree) = &self.tree {
                    tree.update(cx, |view, cx| view.reveal_and_select(id, cx));
                }
                self.select_node(id, cx);
            }
            TreeAction::ContextMenu(_) => {
                self.messages.push(UiMessage::warning(
                    "The node context menu is deferred to M11.".to_string(),
                ));
            }
        }
    }

    /// Push a locate filter into the tree and snap to the first match.
    fn tree_set_filter(&mut self, query: String, cx: &mut Context<Self>) {
        if let Some(tree) = &self.tree {
            tree.update(cx, |view, cx| view.set_filter(query, cx));
        }
    }

    /// Select the first filtered match along the same path as a tree click.
    ///
    /// `TreeView::set_filter` only snaps the tree cursor and does not emit a
    /// Select action, so a locate submission must not leave the shell's active
    /// node / right-hand pane behind the tree cursor. The switch reuses
    /// [`Self::select_node`], the same handler a tree Select action takes.
    fn apply_locate_selection(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.session.document() else {
            return;
        };
        let Some(tree) = &self.tree else {
            return;
        };
        let filter = tree.read(cx).filter();
        let total = match_count(doc, &filter);
        let first = first_match(doc, &filter);
        if let Some(first) = first
            && self.session.selected() != Some(first)
        {
            self.select_node(first, cx);
        }
        // Project the locate match list onto the bar counter: first match is
        // index 0, an empty filter leaves the default 0 / 0 snapshot.
        self.host_state.borrow_mut().cached = FindBarStatus {
            current: first.map(|_| 0),
            total,
        };
    }

    /// Run a closure against the active editor pane; read-only rejections are
    /// recorded as warnings rather than panicking.
    fn editor_command<F>(&mut self, f: F, cx: &mut Context<Self>)
    where
        F: FnOnce(&mut EditablePane, &mut Context<EditablePane>) -> CommandOutcome,
    {
        let Some(editor) = &self.editor else {
            return;
        };
        let outcome = editor.update(cx, |pane, cx| f(pane, cx));
        match outcome {
            CommandOutcome::RejectedReadOnly => {
                self.messages.push(UiMessage::warning(
                    "The node is read-only; the edit was refused.".to_string(),
                ));
            }
            CommandOutcome::RejectedByPolicy => {
                self.messages.push(UiMessage::warning(
                    "The action was rejected by the editor policy.".to_string(),
                ));
            }
            CommandOutcome::Executed | _ => {}
        }
        cx.notify();
    }

    /// Toggle a format mark on the current editor selection.
    fn editor_mark(&mut self, mark: MarkKind, cx: &mut Context<Self>) {
        self.editor_command(
            |pane, cx| pane.dispatch_rich(RichCommand::ToggleMark(mark), cx),
            cx,
        );
    }

    /// Classify a command id through the T10.5 rich-action layer and execute it.
    ///
    /// Returns `false` when the id does not belong to the rich-content layer
    /// (`Ok(None)`), so the caller can fall through to the find / tree paths.
    /// Blocked and invalid-argument ids record a status-bar message and count
    /// as handled.
    fn dispatch_rich_command(
        &mut self,
        id: &str,
        arg: Option<&str>,
        cx: &mut Context<Self>,
    ) -> bool {
        match rich_ops::classify_command_id(id, arg) {
            Ok(None) => false,
            Ok(Some(action)) => {
                self.execute_rich_action(&action, cx);
                true
            }
            Err(RichOpError::Blocked(dep)) => {
                self.messages.push(UiMessage::warning(
                    rich_ops::describe_blocked(&dep).to_string(),
                ));
                cx.notify();
                true
            }
            Err(err) => {
                self.messages.push(UiMessage::warning(err.to_string()));
                cx.notify();
                true
            }
        }
    }

    /// Execute a classified rich action against the active editor pane (or the
    /// core session for text transforms).
    fn execute_rich_action(&mut self, action: &RichAction, cx: &mut Context<Self>) {
        match &action.intent {
            RichIntent::Char(kind) => self.dispatch_char_format(kind, cx),
            RichIntent::Paragraph(para) => self.dispatch_paragraph(para, cx),
            RichIntent::List(list) => self.dispatch_list(list, cx),
            RichIntent::Table(table) => self.dispatch_table(table, cx),
            RichIntent::Codebox(box_) => self.dispatch_codebox(box_, cx),
            RichIntent::Object(object) => self.dispatch_object(object, cx),
            RichIntent::TextTransform(op) => self.dispatch_text_transform(*op, cx),
            RichIntent::Dispatch(_) => self.messages.push(UiMessage::info(
                "The routed command carries no shell-level target; M11 property dialogs will drive it."
                    .to_string(),
            )),
        }
    }

    /// Character-format dispatch: marks reach the pane; properties that need a
    /// dialog (size / color / clone / repeat) record an M11 hint.
    fn dispatch_char_format(&mut self, kind: &CharFormatAction, cx: &mut Context<Self>) {
        match kind {
            CharFormatAction::Bold => self.editor_mark(MarkKind::Bold, cx),
            CharFormatAction::Italic => self.editor_mark(MarkKind::Italic, cx),
            CharFormatAction::Underline => self.editor_mark(MarkKind::Underline, cx),
            CharFormatAction::Strikethrough => self.editor_mark(MarkKind::Strikethrough, cx),
            CharFormatAction::Monospace => self.editor_mark(MarkKind::InlineCode, cx),
            CharFormatAction::Subscript => self.editor_mark(MarkKind::Subscript, cx),
            CharFormatAction::Superscript => self.editor_mark(MarkKind::Superscript, cx),
            CharFormatAction::ClearFormatting => {
                self.editor_command(|pane, cx| pane.clear_formatting(cx), cx);
            }
            CharFormatAction::Small
            | CharFormatAction::TextColorFg
            | CharFormatAction::TextColorBg
            | CharFormatAction::CloneFormat
            | CharFormatAction::RepeatFormat => {
                self.messages.push(UiMessage::info(
                    "Font size/color and clone/repeat-format actions open the format properties dialog (M11)."
                        .to_string(),
                ));
                cx.notify();
            }
        }
    }

    /// Paragraph-format dispatch: headings, alignment, indent, quote, break and
    /// rule go through the pane's block-level commands.
    fn dispatch_paragraph(&mut self, para: &ParagraphAction, cx: &mut Context<Self>) {
        match para {
            ParagraphAction::Heading(level) => {
                self.editor_command(|pane, cx| pane.set_heading(*level, cx), cx)
            }
            ParagraphAction::Align(align) => {
                let target = match align {
                    ParagraphAlign::Left => TextAlign::Left,
                    ParagraphAlign::Center => TextAlign::Center,
                    ParagraphAlign::Right => TextAlign::Right,
                    ParagraphAlign::Justify => TextAlign::Justify,
                };
                self.editor_command(|pane, cx| pane.set_text_align(target, cx), cx)
            }
            ParagraphAction::Indent => self.editor_command(|pane, cx| pane.indent(cx), cx),
            ParagraphAction::Outdent => self.editor_command(|pane, cx| pane.outdent(cx), cx),
            ParagraphAction::Blockquote => {
                self.editor_command(|pane, cx| pane.toggle_blockquote(cx), cx)
            }
            ParagraphAction::InsertSoftBreak => {
                self.editor_command(|pane, cx| pane.insert_soft_break(cx), cx)
            }
            ParagraphAction::SplitBlock => self.editor_command(|pane, cx| pane.split_block(cx), cx),
            ParagraphAction::HorizontalRule => {
                self.editor_command(|pane, cx| pane.insert_horizontal_rule(cx), cx)
            }
        }
    }

    /// List / checklist dispatch: toggle the current block's list kind or
    /// adjust its indent level.
    fn dispatch_list(&mut self, list: &ListAction, cx: &mut Context<Self>) {
        match list {
            ListAction::Bullet => {
                self.editor_command(|pane, cx| pane.toggle_list(ListKind::Bullet, cx), cx)
            }
            ListAction::Ordered => self.editor_command(
                |pane, cx| pane.toggle_list(ListKind::Ordered(NumberStyle::Decimal), cx),
                cx,
            ),
            ListAction::Checklist => {
                self.editor_command(|pane, cx| pane.toggle_list(ListKind::Checklist, cx), cx)
            }
            ListAction::Indent => self.editor_command(|pane, cx| pane.indent(cx), cx),
            ListAction::Outdent => self.editor_command(|pane, cx| pane.outdent(cx), cx),
        }
    }

    /// Table dispatch: insert / row / column commands reach the pane; actions
    /// without a native gpui-rich 0.1.0-pre.3 command record an M11 hint.
    fn dispatch_table(&mut self, table: &TableAction, cx: &mut Context<Self>) {
        match table {
            TableAction::InsertTable {
                rows,
                cols,
                with_header,
            } => self.editor_command(
                |pane, cx| pane.table_insert(*rows, *cols, *with_header, cx),
                cx,
            ),
            TableAction::InsertRow { after } => {
                self.editor_command(|pane, cx| pane.table_insert_row(*after, cx), cx)
            }
            TableAction::DeleteRow => self.editor_command(|pane, cx| pane.table_delete_row(cx), cx),
            TableAction::InsertColumn { after } => {
                self.editor_command(|pane, cx| pane.table_insert_column(*after, cx), cx)
            }
            TableAction::DeleteColumn => {
                self.editor_command(|pane, cx| pane.table_delete_column(cx), cx)
            }
            TableAction::MoveRow { .. }
            | TableAction::MoveColumn { .. }
            | TableAction::DeleteTable
            | TableAction::DuplicateRow => {
                self.messages.push(UiMessage::info(
                    "Row/column move, delete-table and duplicate-row have no native command in gpui-rich 0.1.0-pre.3; deferred to M11."
                        .to_string(),
                ));
                cx.notify();
            }
        }
    }

    /// Codebox dispatch: insert/toggle reaches the pane; properties, language
    /// picker and deletion wait for the M11 codebox dialog.
    fn dispatch_codebox(&mut self, codebox: &CodeboxAction, cx: &mut Context<Self>) {
        match codebox {
            CodeboxAction::Insert => self.editor_command(|pane, cx| pane.toggle_code_block(cx), cx),
            CodeboxAction::ChangeProperties
            | CodeboxAction::Delete
            | CodeboxAction::DeleteKeepingText
            | CodeboxAction::SetLanguage => {
                self.messages.push(UiMessage::info(
                    "Codebox properties/language/delete actions open the codebox dialog (M11)."
                        .to_string(),
                ));
                cx.notify();
            }
        }
    }

    /// Object / link dispatch: insertion and property edits wait for the M11
    /// dialogs (B5 file picker is not introduced); activation rides the
    /// editor's link-activation event instead.
    fn dispatch_object(&mut self, object: &ObjectAction, cx: &mut Context<Self>) {
        match object {
            ObjectAction::InsertImage
            | ObjectAction::InsertLatex
            | ObjectAction::InsertEmbFile
            | ObjectAction::InsertAnchor
            | ObjectAction::InsertToc
            | ObjectAction::InsertTimestamp
            | ObjectAction::InsertSpecialChar => {
                self.messages.push(UiMessage::info(
                    "Object insertion opens the file/object properties dialog (M11; B5 file picker not introduced)."
                        .to_string(),
                ));
                cx.notify();
            }
            ObjectAction::InsertLink => {
                self.messages.push(UiMessage::info(
                    "Link editing opens the link properties dialog (M11); existing links activate through the editor."
                        .to_string(),
                ));
                cx.notify();
            }
            ObjectAction::OpenLink
            | ObjectAction::ResizeImage
            | ObjectAction::ToggleChecklistItem => {
                self.messages.push(UiMessage::info(
                    "The target object is selected from the editor context; direct command-id targeting lands in M11."
                        .to_string(),
                ));
                cx.notify();
            }
        }
    }

    /// Text transform dispatch: apply the display-free transform over the
    /// selected node's core content, write it back, mark the session dirty and
    /// re-render the pane so the change is visible and persists on save.
    fn dispatch_text_transform(&mut self, op: TextTransform, cx: &mut Context<Self>) {
        let Some(id) = self.session.selected() else {
            self.messages.push(UiMessage::warning(
                "No node selected for the text transform.".to_string(),
            ));
            cx.notify();
            return;
        };
        let Some(entry) = self.session.node_content(id) else {
            self.messages.push(UiMessage::warning(
                "No document open for the text transform.".to_string(),
            ));
            cx.notify();
            return;
        };
        let transformed =
            DocSession::transform_node_content(entry, op, rich_ops::DEFAULT_TAB_WIDTH);
        match self.session.write_back_content(id, transformed) {
            Ok(()) => {
                self.state.lifecycle.mark_modified();
                self.render_node(id, cx);
                self.refresh_sensitivity();
                cx.notify();
            }
            Err(err) => self.messages.push(UiMessage::warning(err)),
        }
    }

    /// Dispatch a find/replace action through the find bar.
    fn dispatch_find_action(&mut self, action: FindAction, cx: &mut Context<Self>) {
        let Some(bar) = &self.find_bar else {
            return;
        };
        match action {
            FindAction::OpenInNode => {
                bar.update(cx, |view, cx| {
                    view.open(FindBarMode::Find, FindScope::Node, "", cx)
                });
            }
            FindAction::OpenInAllNodes => {
                bar.update(cx, |view, cx| {
                    view.open(FindBarMode::Find, FindScope::AllNodes, "", cx)
                });
            }
            FindAction::OpenInNodeNames => {
                bar.update(cx, |view, cx| {
                    view.dispatch_action(FindAction::OpenInNodeNames, cx);
                });
            }
            FindAction::Next | FindAction::Previous | FindAction::ReplaceAgain => {
                bar.update(cx, |view, cx| view.dispatch_action(action, cx));
            }
            FindAction::ReplaceInNode => {
                bar.update(cx, |view, cx| {
                    view.open(FindBarMode::Replace, FindScope::Node, "", cx)
                });
            }
            FindAction::ReplaceInAllNodes => {
                bar.update(cx, |view, cx| {
                    view.open(FindBarMode::Replace, FindScope::AllNodes, "", cx)
                });
            }
            FindAction::ShowAllMatches => {
                self.messages.push(UiMessage::warning(
                    "The all-matches dialog is deferred to M11.".to_string(),
                ));
            }
        }
    }

    /// Keep the tree locate filter aligned with the bar's locate scope.
    fn sync_locate_filter(&mut self, cx: &mut Context<Self>) {
        let locate_active = self.find_bar.as_ref().is_some_and(|bar| {
            bar.read(cx).state().open && bar.read(cx).state().scope == FindScope::NodeNames
        });
        if locate_active {
            let query = self
                .find_bar
                .as_ref()
                .map(|bar| bar.read(cx).state().query.clone())
                .unwrap_or_default();
            self.tree_set_filter(query, cx);
            self.apply_locate_selection(cx);
            // The frozen bar emits no host effect while the locate buffer is
            // typed, so the match counter is projected here; refresh the bar on
            // the same frame instead of reading the cached snapshot one frame
            // late.
            if let Some(bar) = &self.find_bar {
                bar.update(cx, |view, cx| view.refresh_status(cx));
            }
        } else {
            let filtered = self
                .tree
                .as_ref()
                .is_some_and(|tree| !tree.read(cx).filter().is_empty());
            if filtered {
                self.tree_set_filter(String::new(), cx);
                self.host_state.borrow_mut().cached = FindBarStatus::default();
            }
        }
    }

    /// Drain pending host requests recorded by the find bar adapter and execute
    /// them against the active editor / tree with a live context.
    fn drain_find_host(&mut self, cx: &mut Context<Self>) {
        let requests: Vec<HostRequest> = std::mem::take(&mut self.host_state.borrow_mut().pending);
        for request in requests {
            match request {
                HostRequest::Find {
                    query,
                    case_sensitive,
                    regex,
                    backward,
                } => {
                    let status = self.run_find(&query, case_sensitive, regex, backward, cx);
                    self.host_state.borrow_mut().last_query = Some(query);
                    self.host_state.borrow_mut().cached = status;
                }
                HostRequest::Next { backward } => {
                    // The frozen bar issues an iterate effect on Enter/F3/F4.
                    // If the query text changed since the last fresh search, the
                    // editor still holds the old snapshot, so re-run a fresh
                    // search instead of iterating the stale one.
                    let (query, options) = self
                        .find_bar
                        .as_ref()
                        .map(|bar| {
                            let state = bar.read(cx).state();
                            (state.query.clone(), state.options)
                        })
                        .unwrap_or_default();
                    let last = self.host_state.borrow().last_query.clone();
                    let fresh = last.as_deref() != Some(query.as_str());
                    let status = if fresh && !query.is_empty() {
                        self.run_find(&query, options.case_sensitive, options.regex, backward, cx)
                    } else {
                        self.run_find_next(backward, cx)
                    };
                    self.host_state.borrow_mut().last_query = Some(query);
                    self.host_state.borrow_mut().cached = status;
                }
                HostRequest::ReplaceCurrent { replacement } => {
                    let status = self.run_replace(&replacement, false, cx);
                    self.host_state.borrow_mut().cached = status;
                }
                HostRequest::ReplaceAll { replacement } => {
                    let status = self.run_replace(&replacement, true, cx);
                    self.host_state.borrow_mut().cached = status;
                }
                HostRequest::Close => {}
                HostRequest::Locate { query } => {
                    self.tree_set_filter(query, cx);
                    self.apply_locate_selection(cx);
                }
            }
        }
        if let Some(bar) = &self.find_bar {
            bar.update(cx, |view, cx| view.refresh_status(cx));
        }
    }

    fn run_find(
        &mut self,
        query: &str,
        case_sensitive: bool,
        regex: bool,
        backward: bool,
        cx: &mut Context<Self>,
    ) -> FindBarStatus {
        let Some(editor) = &self.editor else {
            return FindBarStatus::default();
        };
        let (active, total) = editor.update(cx, |pane, cx| {
            pane.find(query, case_sensitive, regex, backward, cx);
            pane.search_status(cx)
        });
        FindBarStatus {
            current: active,
            total,
        }
    }

    fn run_find_next(&mut self, backward: bool, cx: &mut Context<Self>) -> FindBarStatus {
        let Some(editor) = &self.editor else {
            return FindBarStatus::default();
        };
        let (active, total) = editor.update(cx, |pane, cx| {
            pane.find_next(backward, cx);
            pane.search_status(cx)
        });
        FindBarStatus {
            current: active,
            total,
        }
    }

    fn run_replace(
        &mut self,
        replacement: &str,
        all: bool,
        cx: &mut Context<Self>,
    ) -> FindBarStatus {
        let Some(editor) = &self.editor else {
            return FindBarStatus::default();
        };
        let (active, total) = editor.update(cx, |pane, cx| {
            if all {
                pane.replace_all(replacement, cx);
            } else {
                pane.replace_current(replacement, cx);
            }
            pane.search_status(cx)
        });
        FindBarStatus {
            current: active,
            total,
        }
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
        self.attach_document(Some(Arc::new(document)), cx);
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
        let Some(doc) = self.session.document() else {
            return Err("No document is loaded".to_string());
        };
        let Some(path) = self.state.lifecycle.path().map(Path::to_path_buf) else {
            return Err("No file path; Save As is not available yet (M11)".to_string());
        };

        persist_document(doc, &path)?;
        let saved_display = path.display().to_string();
        self.session.mark_saved();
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

    /// Select a node from a tree click / activation and record the sidebar as
    /// the focus owner. The tree already owns focus when the action originates
    /// from it, so this path must not re-enter the [`TreeView`] update just to
    /// call `focus`; the recorded target is applied on the next focus toggle.
    fn handle_tree_select(
        &mut self,
        _window: Option<&mut Window>,
        id: NodeId,
        cx: &mut Context<Self>,
    ) {
        self.select_node(id, cx);
        self.focus_target = FocusTarget::Tree;
    }

    /// Switch the active selection; a missing node keeps the previous snapshot
    /// and records a warning instead of panicking.
    pub fn select_node(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let Some(doc) = self.session.document() else {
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
        self.session.select(Some(id));
        self.render_node(id, cx);
        self.refresh_sensitivity();
        cx.notify();
    }

    /// Dispatch a link activated from the read-only pane through the T4.4
    /// navigation model. Internal node links reveal in the tree and resync the
    /// editor; web / file / folder targets go through the opener trait exit.
    pub fn handle_link(&mut self, target: LinkTarget, cx: &mut Context<Self>) {
        let Some(doc) = self.session.document().cloned() else {
            return;
        };
        let raw = target.to_raw();
        let outcome = resolve(&raw, &doc, &self.base_dir, &self.link_config, &self.probe);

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
        // Drain find-bar host requests recorded without a GPUI context.
        self.drain_find_host(cx);
        // Keep the tree locate filter in sync with the locate bar's query; the
        // frozen bar emits no host request on typing, so the shell re-applies
        // the filter while the locate scope is active and clears it otherwise.
        self.sync_locate_filter(cx);

        // One-time initial focus on the root shell element. GPUI dispatches
        // keys along the focused element's ancestor chain; without this the
        // root key-down listener is skipped. The flag keeps later frames from
        // stealing focus back to the shell. Once the document panes are mounted
        // the editor pane takes the focus, matching the upstream default.
        if !self.initial_focus_applied {
            self.initial_focus_applied = true;
            window.focus(&self.focus_handle, cx);
        }
        if !self.pane_focus_applied && (self.editor.is_some() || self.viewer.is_some()) {
            self.pane_focus_applied = true;
            self.focus_target = FocusTarget::Editor;
            self.focus_editor(window, cx);
        }
        // While the find / locate bar is open, park focus on the root shell
        // element. The focused tree / editor input handler would otherwise
        // consume Enter, arrow and Home/End keys before they bubble up to the
        // root listener that forwards them to the synthetic bar entry. When
        // the bar closes, restore the recorded pane focus.
        let bar_open = self
            .find_bar
            .as_ref()
            .is_some_and(|bar| bar.read(cx).state().open);
        if bar_open {
            window.focus(&self.focus_handle, cx);
        } else if self.prev_bar_open {
            self.apply_focus_target(Some(window), cx);
        }
        self.prev_bar_open = bar_open;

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
        let editor_pane = self
            .editor
            .as_ref()
            .map(|pane| pane.read(cx).view().clone())
            .or_else(|| {
                self.viewer
                    .as_ref()
                    .map(|pane| pane.read(cx).view().clone())
            });

        // Find / replace inline strip, mounted above the editor while open.
        let find_strip = self
            .find_bar
            .as_ref()
            .and_then(|bar| bar.read(cx).state().open.then_some(bar.clone()));
        if let Some(bar) = find_strip {
            editor_column = editor_column.child(bar);
        }
        if let Some(entity) = editor_pane {
            editor_column = editor_column.child(entity);
        }

        // 4. Status bar region: T8.4 status-bar view model (node info, i18n
        //    localized); the marker prefix and latest message stay with the
        //    existing app projection.
        let statusbar = self.state.visibility.statusbar.then(|| {
            let markers = self.statusbar_markers();
            let info = match self.session.document() {
                Some(doc) => node_info_text_localized(
                    doc,
                    self.session.selected(),
                    &self.status_config,
                    &self.i18n,
                ),
                None => "No document loaded".to_string(),
            };
            let cursor = cursor_label(self.session.cursor());
            let vm = StatusBarViewModel::from_parts(&self.status_config, cursor, info);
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
                // While the find/replace bar is open, forward printable and
                // iteration keys to it; the bar falls through on chords it
                // does not own. Modifier chords (Ctrl/Alt/Super/Function) are
                // left for the shell shortcut registry so Open/Replace/Locate
                // and Close chords still resolve while the bar is visible.
                let find_bar = app_root.read(cx).find_bar.clone();
                let chord = event.keystroke.modifiers.control
                    || event.keystroke.modifiers.alt
                    || event.keystroke.modifiers.platform
                    || event.keystroke.modifiers.function;
                if let Some(bar) = find_bar
                    && bar.read(cx).state().open
                    && !chord
                {
                    bar.update(cx, |view, cx| view.handle_key(event, window, cx));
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
                    app_root.update(cx, |app, cx| app.dispatch_with_window(id, window, cx));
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
