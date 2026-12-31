//! T11.4 tree / node / auxiliary dialog family (M11 wave 2).
//!
//! This module owns the display-free state machines and the GPUI projections
//! for the dialogs that operate on the sidebar tree and its nodes:
//!
//! * [`NodePropsState`] / [`NodePropsDialog`] — node name, syntax, read-only,
//!   bookmark, exclude-from-search, tags, icon and read-only date display; the
//!   confirmed fields land as a [`NodePropsResult`] the shell applies through
//!   the existing tree operation layer (T11.7).
//! * [`BookmarksState`] / [`BookmarksDialog`] — bookmark list with jump,
//!   remove, move up/down and sort; [`BookmarksResult`] carries the resolved
//!   [`NodeId`].
//! * [`QuickSelectState`] / [`QuickSelectDialog`] — Quick Node Selection:
//!   case-insensitive filtered list over the whole tree, Enter confirms the
//!   selected [`NodeId`].
//! * [`InvolvedNodesState`] / [`InvolvedNodesDialog`] — list of nodes related to
//!   the active node; the caller supplies the computed entries (backlink
//!   computation itself is owned by the search/navigation layer, see handoff).
//! * [`TreeSummaryState`] / [`TreeSummaryDialog`] — read-only whole-tree
//!   statistics computed from a [`Document`].
//! * [`AboutState`] / [`AboutDialog`] — application name, version, authors,
//!   license and website; no network access.
//! * [`TreeContextMenuState`] / [`TreeContextMenu`] — semantic tree context
//!   menu with keyboard navigation; the selected command id is returned as
//!   [`TreeMenuAction`].
//!
//! Boundaries match the T11.2 foundation: state machines never touch a GPUI
//! window / entity / context; the views attach behind their `Render`
//! implementations. Real-window mounting, focus ownership, pointer activation
//! and 1280×800 screenshots are collected by T11.7. No `unsafe`, no new
//! third-party dependency.
//!
//! The module is registered into `dialogs/mod.rs` by T11.7; until that wiring
//! lands the wave-2 test target compiles this file standalone and the GPUI
//! views / accessors are otherwise flagged as dead code, so the module carries
//! a scoped `dead_code` allowance (no public API is withheld).
#![allow(dead_code)]

use std::sync::Arc;

use ct_core::{Document, NodeEntry, NodeId, PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX};
use gpui_kit::{
    App, Context, Div, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Rgba,
    Styled, Window, div, px,
};

use crate::bookmarks::menu_entries;
use crate::dialogs::frame::{
    DialogButton, DialogButtonRole, DialogFrameShell, DialogFrameSpec, DialogKey, DialogOutcome,
    FrameAction, classify_frame_key,
};
use crate::i18n::I18n;
use crate::theme::{Color, ShellColors};
use crate::tree::model::ancestor_chain;

fn rgba(color: Color, alpha: f32) -> Rgba {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: alpha,
    }
}

type NodePropsCallback = Arc<dyn Fn(Option<NodePropsOutcome>, &mut Window) + 'static>;
type BookmarksCallback = Arc<dyn Fn(Option<BookmarksResult>, &mut Window) + 'static>;
type QuickSelectCallback = Arc<dyn Fn(Option<QuickSelectResult>, &mut Window) + 'static>;
type InvolvedCallback = Arc<dyn Fn(Option<InvolvedResult>, &mut Window) + 'static>;
type SummaryCallback = Arc<dyn Fn(Option<SummaryResult>, &mut Window) + 'static>;
type AboutCallback = Arc<dyn Fn(Option<AboutResult>, &mut Window) + 'static>;
type MenuCallback = Arc<dyn Fn(Option<TreeMenuAction>, &mut Window, &mut App) + 'static>;

// ---------------------------------------------------------------------------
// Node properties
// ---------------------------------------------------------------------------

/// Editable fields captured by the node properties dialog, ready to be applied
/// through the tree operation layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodePropsResult {
    /// Target node id (read-only in the dialog).
    pub node_id: NodeId,
    /// Edited node name.
    pub name: String,
    /// Selected syntax highlighting id.
    pub syntax: String,
    /// Read-only flag.
    pub readonly: bool,
    /// Bookmark flag.
    pub bookmark: bool,
    /// Exclude this node from searches.
    pub exclude_me_from_search: bool,
    /// Exclude this node's subnodes from searches.
    pub exclude_children_from_search: bool,
    /// Comma-separated search tags.
    pub tags: String,
    /// Custom stock icon id; `0` means no custom icon.
    pub icon_id: u32,
}

/// Close result of the node properties dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodePropsOutcome {
    /// Fields accepted and ready to apply.
    Applied(NodePropsResult),
    /// Dialog dismissed without applying.
    Cancelled,
}

/// Which editable text field currently holds the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PropField {
    Name,
    Tags,
}

/// Node properties dialog state machine.
#[derive(Debug, Clone)]
pub struct NodePropsState {
    node_id: NodeId,
    name: String,
    tags: String,
    syntax_options: Vec<String>,
    syntax_index: usize,
    readonly: bool,
    bookmark: bool,
    exclude_me: bool,
    exclude_children: bool,
    icon_id: u32,
    creation_ts: i64,
    last_save_ts: i64,
    focus: PropField,
    error: Option<String>,
    outcome: Option<NodePropsOutcome>,
}

impl NodePropsState {
    /// Build the state from an existing node entry, its stable id, its current
    /// bookmark state and the selectable syntax ids offered by the shell
    /// configuration.
    pub fn new(
        node_id: NodeId,
        entry: &NodeEntry,
        bookmarked: bool,
        syntax_options: Vec<String>,
    ) -> Self {
        let data = &entry.data;
        let syntax_index = syntax_options
            .iter()
            .position(|option| option == &data.syntax)
            .unwrap_or(0);
        Self {
            node_id,
            name: data.name.clone(),
            tags: data.tags.clone(),
            syntax_options,
            syntax_index,
            readonly: data.is_readonly,
            bookmark: bookmarked,
            exclude_me: data.exclude_me_from_search,
            exclude_children: data.exclude_children_from_search,
            icon_id: data.custom_icon_id,
            creation_ts: data.ts_creation,
            last_save_ts: data.ts_last_save,
            focus: PropField::Name,
            error: None,
            outcome: None,
        }
    }

    /// Default syntax options shipped with the shell: rich text and plain text.
    /// Other program-language ids arrive from configuration in T11.7.
    pub fn default_syntax_options() -> Vec<String> {
        vec![PLAIN_TEXT_SYNTAX.to_owned(), RICH_TEXT_SYNTAX.to_owned()]
    }

    /// Target node id.
    #[must_use]
    pub fn node_id(&self) -> NodeId {
        self.node_id
    }

    /// Edited node name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Edited tag string.
    #[must_use]
    pub fn tags(&self) -> &str {
        &self.tags
    }

    /// Currently selected syntax id.
    #[must_use]
    pub fn syntax(&self) -> &str {
        &self.syntax_options[self.syntax_index]
    }

    /// Offered syntax options.
    #[must_use]
    pub fn syntax_options(&self) -> &[String] {
        &self.syntax_options
    }

    /// Read-only flag.
    #[must_use]
    pub fn readonly(&self) -> bool {
        self.readonly
    }

    /// Bookmark flag.
    #[must_use]
    pub fn bookmark(&self) -> bool {
        self.bookmark
    }

    /// Exclude-this-node flag.
    #[must_use]
    pub fn exclude_me(&self) -> bool {
        self.exclude_me
    }

    /// Exclude-subnodes flag.
    #[must_use]
    pub fn exclude_children(&self) -> bool {
        self.exclude_children
    }

    /// Custom icon id (`0` = none).
    #[must_use]
    pub fn icon_id(&self) -> u32 {
        self.icon_id
    }

    /// Creation timestamp (Unix seconds, read-only display).
    #[must_use]
    pub fn creation_ts(&self) -> i64 {
        self.creation_ts
    }

    /// Last-save timestamp (Unix seconds, read-only display).
    #[must_use]
    pub fn last_save_ts(&self) -> i64 {
        self.last_save_ts
    }

    /// Recorded validation error, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Recorded close result, if the dialog was closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&NodePropsOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Replace the node name.
    pub fn set_name(&mut self, raw: &str) {
        self.name = raw.to_owned();
        self.error = None;
    }

    /// Replace the tag string.
    pub fn set_tags(&mut self, raw: &str) {
        self.tags = raw.to_owned();
        self.error = None;
    }

    /// Flip the read-only flag.
    pub fn toggle_readonly(&mut self) {
        self.readonly = !self.readonly;
    }

    /// Flip the bookmark flag.
    pub fn toggle_bookmark(&mut self) {
        self.bookmark = !self.bookmark;
    }

    /// Flip the exclude-this-node flag.
    pub fn toggle_exclude_me(&mut self) {
        self.exclude_me = !self.exclude_me;
    }

    /// Flip the exclude-subnodes flag.
    pub fn toggle_exclude_children(&mut self) {
        self.exclude_children = !self.exclude_children;
    }

    /// Select a syntax option by index; out-of-range leaves the state untouched.
    pub fn select_syntax(&mut self, index: usize) -> bool {
        if index < self.syntax_options.len() {
            self.syntax_index = index;
            true
        } else {
            false
        }
    }

    /// Cycle the syntax selection forward or backward, wrapping around.
    pub fn cycle_syntax(&mut self, forward: bool) {
        let count = self.syntax_options.len();
        if count == 0 {
            return;
        }
        self.syntax_index = if forward {
            (self.syntax_index + 1) % count
        } else {
            (self.syntax_index + count - 1) % count
        };
    }

    /// Replace the custom icon id (`0` = none).
    pub fn set_icon_id(&mut self, icon_id: u32) {
        self.icon_id = icon_id;
    }

    /// Move the text focus to the next editable field (Tab cycle).
    pub fn cycle_focus(&mut self) {
        self.focus = match self.focus {
            PropField::Name => PropField::Tags,
            PropField::Tags => PropField::Name,
        };
    }

    /// Confirm the fields. An empty (trimmed) name keeps the dialog open and
    /// records the validation error.
    pub fn confirm(&mut self) -> Option<NodePropsOutcome> {
        if self.name.trim().is_empty() {
            self.error = Some("Node name must not be empty.".to_owned());
            return None;
        }
        let result = NodePropsResult {
            node_id: self.node_id,
            name: self.name.trim().to_owned(),
            syntax: self.syntax().to_owned(),
            readonly: self.readonly,
            bookmark: self.bookmark,
            exclude_me_from_search: self.exclude_me,
            exclude_children_from_search: self.exclude_children,
            tags: self.tags.trim().to_owned(),
            icon_id: self.icon_id,
        };
        let outcome = NodePropsOutcome::Applied(result);
        self.outcome = Some(outcome.clone());
        Some(outcome)
    }

    /// Dismiss without applying.
    pub fn cancel(&mut self) {
        self.outcome = Some(NodePropsOutcome::Cancelled);
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels, `Tab`
    /// cycles the text field, `Up`/`Down` cycle the syntax option, printable
    /// characters edit the focused field.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<NodePropsOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                Some(NodePropsOutcome::Cancelled)
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev => {
                self.cycle_focus();
                None
            }
            FrameAction::None => match key.key.as_str() {
                "up" => {
                    self.cycle_syntax(false);
                    None
                }
                "down" => {
                    self.cycle_syntax(true);
                    None
                }
                "backspace" | "delete" => {
                    match self.focus {
                        PropField::Name => self.name.pop(),
                        PropField::Tags => self.tags.pop(),
                    };
                    None
                }
                _ => {
                    if let Some(ch) = key.key_char {
                        match self.focus {
                            PropField::Name => self.name.push(ch),
                            PropField::Tags => self.tags.push(ch),
                        }
                    }
                    None
                }
            },
        }
    }
}

/// GPUI projection of [`NodePropsState`].
pub struct NodePropsDialog {
    state: NodePropsState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<NodePropsCallback>,
}

impl NodePropsDialog {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: NodePropsState,
        colors: ShellColors,
        i18n: I18n,
    ) -> Self {
        Self {
            state,
            colors,
            i18n,
            title: title.into(),
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &NodePropsState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: NodePropsCallback) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), _window);
        }
        cx.notify();
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
        cx.notify();
    }

    fn spec(&self) -> DialogFrameSpec {
        let mut spec = DialogFrameSpec::new(&self.title);
        spec.buttons = vec![
            DialogButton::new("OK", DialogButtonRole::Positive).with_default(true),
            DialogButton::new("Cancel", DialogButtonRole::Negative),
        ];
        spec.default_button = Some(0);
        spec
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let border = rgba(self.colors.foreground, 0.25);

        let name_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .w(px(120.0))
                    .child(self.i18n.tr("Node Name"))
                    .text_color(dimmed),
            )
            .child(
                div()
                    .flex_1()
                    .px(px(8.0))
                    .py(px(5.0))
                    .border_1()
                    .border_color(border)
                    .child(div().child(self.state.name().to_owned()).text_color(fg)),
            );

        let syntax_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .w(px(120.0))
                    .child(self.i18n.tr("Node Type"))
                    .text_color(dimmed),
            )
            .child(
                div()
                    .px(px(8.0))
                    .py(px(5.0))
                    .border_1()
                    .border_color(border)
                    .child(div().child(self.state.syntax().to_owned()).text_color(fg)),
            );

        let check = |label: &str, active: bool| {
            let marker = if active { "[x]" } else { "[ ]" };
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .child(div().child(marker.to_owned()).text_color(fg))
                .child(div().child(self.i18n.tr(label)).text_color(fg))
        };

        let flags_row = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(check("Read Only", self.state.readonly()))
            .child(check("Bookmark", self.state.bookmark()))
            .child(check("Exclude This Node", self.state.exclude_me()))
            .child(check("Exclude Subnodes", self.state.exclude_children()));

        let tags_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .w(px(120.0))
                    .child(self.i18n.tr("Tags for Searching"))
                    .text_color(dimmed),
            )
            .child(
                div()
                    .flex_1()
                    .px(px(8.0))
                    .py(px(5.0))
                    .border_1()
                    .border_color(border)
                    .child(div().child(self.state.tags().to_owned()).text_color(fg)),
            );

        let icon_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .w(px(120.0))
                    .child(self.i18n.tr("Icon"))
                    .text_color(dimmed),
            )
            .child(
                div()
                    .child(format!("{}", self.state.icon_id()))
                    .text_color(fg),
            );

        let date_row = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .child(format!(
                        "{}: {}",
                        self.i18n.tr("Created"),
                        self.state.creation_ts()
                    ))
                    .text_color(dimmed),
            )
            .child(
                div()
                    .child(format!(
                        "{}: {}",
                        self.i18n.tr("Modified"),
                        self.state.last_save_ts()
                    ))
                    .text_color(dimmed),
            );

        let error_line = if let Some(error) = self.state.error() {
            div()
                .child(error.to_owned())
                .text_color(rgba(self.colors.foreground, 0.85))
        } else {
            div()
        };

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(name_row)
            .child(syntax_row)
            .child(flags_row)
            .child(tags_row)
            .child(icon_row)
            .child(date_row)
            .child(error_line)
    }
}

impl Render for NodePropsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut shell = DialogFrameShell::new(self.spec(), self.colors, self.i18n.clone());
        let body = self.render_body();
        let entity = cx.entity().clone();
        let root = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx)
            });
        }));
        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// Bookmarks
// ---------------------------------------------------------------------------

/// One bookmark row projected for the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookmarkRow {
    /// Target node id.
    pub node_id: NodeId,
    /// Resolved node name (empty when missing).
    pub label: String,
    /// The node no longer exists in the tree.
    pub missing: bool,
}

/// Close result of the bookmarks dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookmarksResult {
    /// Jump to the selected node.
    Jump(NodeId),
    /// Remove the bookmark for the selected node.
    Remove(NodeId),
    /// Dialog closed without an action.
    Close,
}

/// Bookmark management dialog state machine.
#[derive(Debug, Clone)]
pub struct BookmarksState {
    entries: Vec<BookmarkRow>,
    selected: usize,
    outcome: Option<BookmarksResult>,
}

impl BookmarksState {
    /// Build the state from explicit rows.
    pub fn new(entries: Vec<BookmarkRow>) -> Self {
        Self {
            entries,
            selected: 0,
            outcome: None,
        }
    }

    /// Project the document's bookmark list; `name_of` resolves a node name,
    /// returning `None` for a deleted node.
    pub fn from_document(doc: &Document, name_of: impl Fn(NodeId) -> Option<String>) -> Self {
        let entries = menu_entries(doc, name_of)
            .into_iter()
            .map(|entry| BookmarkRow {
                node_id: entry.node_id,
                label: entry.label,
                missing: entry.missing,
            })
            .collect();
        Self::new(entries)
    }

    /// Projected bookmark rows in canonical order.
    #[must_use]
    pub fn entries(&self) -> &[BookmarkRow] {
        &self.entries
    }

    /// Currently selected row, if any.
    #[must_use]
    pub fn selected(&self) -> Option<&BookmarkRow> {
        self.entries.get(self.selected)
    }

    /// Selection index.
    #[must_use]
    pub fn selected_index(&self) -> usize {
        self.selected
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<&BookmarksResult> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Move the selection up, staying at the first row when already there.
    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    /// Move the selection down, staying at the last row when already there.
    pub fn move_down(&mut self) {
        if self.selected + 1 < self.entries.len() {
            self.selected += 1;
        }
    }

    /// Reorder the current selection upward, swapping with the previous row.
    /// Returns `false` when the selection cannot move.
    pub fn reorder_up(&mut self) -> bool {
        if self.selected == 0 {
            return false;
        }
        self.entries.swap(self.selected, self.selected - 1);
        self.selected -= 1;
        true
    }

    /// Reorder the current selection downward, swapping with the next row.
    /// Returns `false` when the selection cannot move.
    pub fn reorder_down(&mut self) -> bool {
        if self.selected + 1 >= self.entries.len() {
            return false;
        }
        self.entries.swap(self.selected, self.selected + 1);
        self.selected += 1;
        true
    }

    /// Sort the projected rows by label ascending (missing nodes last).
    pub fn sort_asc(&mut self) {
        self.entries.sort_by(|a, b| {
            a.missing
                .cmp(&b.missing)
                .then(a.label.to_lowercase().cmp(&b.label.to_lowercase()))
        });
        self.selected = 0;
    }

    /// Sort the projected rows by label descending (missing nodes last).
    pub fn sort_desc(&mut self) {
        self.entries.sort_by(|a, b| {
            b.label
                .to_lowercase()
                .cmp(&a.label.to_lowercase())
                .then(a.missing.cmp(&b.missing))
        });
        self.selected = 0;
    }

    /// Emit a jump to the selected node; `None` when the list is empty.
    pub fn jump(&mut self) -> Option<BookmarksResult> {
        let id = self.selected()?.node_id;
        let outcome = BookmarksResult::Jump(id);
        self.outcome = Some(outcome.clone());
        Some(outcome)
    }

    /// Remove the selected bookmark from the projected list; `None` when the
    /// list is empty.
    pub fn remove(&mut self) -> Option<BookmarksResult> {
        let id = self.selected()?.node_id;
        self.entries.remove(self.selected);
        self.selected = self.selected.min(self.entries.len().saturating_sub(1));
        let outcome = BookmarksResult::Remove(id);
        self.outcome = Some(outcome.clone());
        Some(outcome)
    }

    /// Close the dialog without an action.
    pub fn close(&mut self) {
        self.outcome = Some(BookmarksResult::Close);
    }

    /// Route a frame keystroke: `Enter` jumps, `Delete` removes, `Escape`
    /// closes, `Up`/`Down` move the selection.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<BookmarksResult> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.close();
                Some(BookmarksResult::Close)
            }
            FrameAction::Confirm => self.jump(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "up" => {
                    self.move_up();
                    None
                }
                "down" => {
                    self.move_down();
                    None
                }
                "delete" | "backspace" => self.remove(),
                _ => None,
            },
        }
    }
}

/// GPUI projection of [`BookmarksState`].
pub struct BookmarksDialog {
    state: BookmarksState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<BookmarksCallback>,
}

impl BookmarksDialog {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: BookmarksState,
        colors: ShellColors,
        i18n: I18n,
    ) -> Self {
        Self {
            state,
            colors,
            i18n,
            title: title.into(),
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &BookmarksState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: BookmarksCallback) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.jump();
            }
            DialogOutcome::Cancelled => self.state.close(),
            DialogOutcome::Custom(label) => {
                if label.as_str() == "Remove" {
                    self.state.remove();
                }
            }
        }
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
        cx.notify();
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
        cx.notify();
    }

    fn spec(&self) -> DialogFrameSpec {
        let mut spec = DialogFrameSpec::new(&self.title);
        spec.buttons = vec![
            DialogButton::new("Go To", DialogButtonRole::Positive).with_default(true),
            DialogButton::new("Remove", DialogButtonRole::Other),
            DialogButton::new("Close", DialogButtonRole::Negative),
        ];
        spec.default_button = Some(0);
        spec
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);

        let mut rows = Vec::new();
        for (index, entry) in self.state.entries().iter().enumerate() {
            let is_selected = index == self.state.selected_index();
            let label = if entry.missing {
                format!("{} ({})", entry.label, self.i18n.tr("missing"))
            } else {
                entry.label.clone()
            };
            let mut row = div()
                .flex()
                .flex_row()
                .items_center()
                .px(px(8.0))
                .py(px(5.0))
                .text_color(fg)
                .child(div().child(label));
            if is_selected {
                row = row.bg(rgba(self.colors.foreground, 0.12));
            }
            rows.push(row);
        }
        if rows.is_empty() {
            rows.push(
                div().px(px(8.0)).py(px(5.0)).child(
                    div()
                        .child(self.i18n.tr("No bookmarks."))
                        .text_color(dimmed),
                ),
            );
        }
        div().flex().flex_col().children(rows)
    }
}

impl Render for BookmarksDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut shell = DialogFrameShell::new(self.spec(), self.colors, self.i18n.clone());
        let body = self.render_body();
        let entity = cx.entity().clone();
        let root = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx)
            });
        }));
        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// Quick Node Selection
// ---------------------------------------------------------------------------

/// One selectable row in the Quick Node Selection dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickSelectEntry {
    /// Target node id.
    pub id: NodeId,
    /// Display name.
    pub label: String,
    /// Tree depth (root children start at 0).
    pub depth: usize,
}

/// Close result of the Quick Node Selection dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickSelectResult {
    /// The selected node was confirmed.
    Selected(NodeId),
    /// The dialog was dismissed.
    Cancelled,
}

/// Filterable whole-tree selection state machine.
#[derive(Debug, Clone)]
pub struct QuickSelectState {
    entries: Vec<QuickSelectEntry>,
    filter: String,
    selected: usize,
    outcome: Option<QuickSelectResult>,
}

impl QuickSelectState {
    /// Build the state from explicit entries.
    pub fn new(entries: Vec<QuickSelectEntry>) -> Self {
        Self {
            entries,
            filter: String::new(),
            selected: 0,
            outcome: None,
        }
    }

    /// Flatten the document in depth-first preorder.
    pub fn from_document(doc: &Document) -> Self {
        let entries = doc
            .tree
            .preorder()
            .into_iter()
            .filter_map(|id| {
                let entry = doc.node(id)?;
                let depth = ancestor_chain(doc, id).len().saturating_sub(1);
                Some(QuickSelectEntry {
                    id,
                    label: entry.data.name.clone(),
                    depth,
                })
            })
            .collect();
        Self::new(entries)
    }

    /// Current filter text.
    #[must_use]
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Entries matching the filter (case-insensitive substring on the name).
    #[must_use]
    pub fn filtered(&self) -> Vec<&QuickSelectEntry> {
        let needle = self.filter.trim().to_lowercase();
        self.entries
            .iter()
            .filter(|entry| needle.is_empty() || entry.label.to_lowercase().contains(&needle))
            .collect()
    }

    /// Apply a new filter; the selection resets to the first match.
    pub fn set_filter(&mut self, raw: &str) {
        self.filter = raw.to_owned();
        self.selected = 0;
    }

    /// Move the selection up, staying at the first row.
    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    /// Move the selection down, staying at the last row.
    pub fn move_down(&mut self) {
        let len = self.filtered().len();
        if self.selected + 1 < len {
            self.selected += 1;
        }
    }

    /// Currently selected filtered entry, if any.
    #[must_use]
    pub fn selected(&self) -> Option<&QuickSelectEntry> {
        self.filtered().get(self.selected).copied()
    }

    /// Confirm the selected entry; `None` when the list is empty.
    pub fn confirm(&mut self) -> Option<QuickSelectResult> {
        match self.selected() {
            Some(entry) => {
                let outcome = QuickSelectResult::Selected(entry.id);
                self.outcome = Some(outcome.clone());
                Some(outcome)
            }
            None => None,
        }
    }

    /// Dismiss without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(QuickSelectResult::Cancelled);
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<&QuickSelectResult> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Route a frame keystroke: `Up`/`Down` move, `Enter` confirms, `Escape`
    /// cancels, printable characters refine the filter.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<QuickSelectResult> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                Some(QuickSelectResult::Cancelled)
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "up" => {
                    self.move_up();
                    None
                }
                "down" => {
                    self.move_down();
                    None
                }
                "backspace" | "delete" => {
                    self.filter.pop();
                    self.selected = 0;
                    None
                }
                _ => {
                    if let Some(ch) = key.key_char {
                        self.filter.push(ch);
                        self.selected = 0;
                    }
                    None
                }
            },
        }
    }
}

/// GPUI projection of [`QuickSelectState`].
pub struct QuickSelectDialog {
    state: QuickSelectState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<QuickSelectCallback>,
}

impl QuickSelectDialog {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: QuickSelectState,
        colors: ShellColors,
        i18n: I18n,
    ) -> Self {
        Self {
            state,
            colors,
            i18n,
            title: title.into(),
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &QuickSelectState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: QuickSelectCallback) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), _window);
        }
        cx.notify();
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
        cx.notify();
    }

    fn spec(&self) -> DialogFrameSpec {
        let mut spec = DialogFrameSpec::new(&self.title);
        spec.buttons = vec![
            DialogButton::new("OK", DialogButtonRole::Positive).with_default(true),
            DialogButton::new("Cancel", DialogButtonRole::Negative),
        ];
        spec.default_button = Some(0);
        spec
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let border = rgba(self.colors.foreground, 0.25);

        let filter = self.state.filter();
        let filter_text = if filter.is_empty() {
            self.i18n.tr("Filter nodes…")
        } else {
            filter.to_owned()
        };
        let filter_row = div()
            .flex()
            .flex_row()
            .items_center()
            .px(px(8.0))
            .py(px(6.0))
            .border_1()
            .border_color(border)
            .child(div().child(filter_text).text_color(if filter.is_empty() {
                dimmed
            } else {
                fg
            }));

        let mut rows = Vec::new();
        for entry in self.state.filtered() {
            let indent = px(8.0 + entry.depth as f32 * 16.0);
            rows.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .pl(indent)
                    .py(px(5.0))
                    .text_color(fg)
                    .child(div().child(entry.label.clone())),
            );
        }
        if rows.is_empty() {
            rows.push(
                div().px(px(8.0)).py(px(5.0)).child(
                    div()
                        .child(self.i18n.tr("No nodes match."))
                        .text_color(dimmed),
                ),
            );
        }
        let list = div().flex().flex_col().children(rows);
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(filter_row)
            .child(list)
    }
}

impl Render for QuickSelectDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut shell = DialogFrameShell::new(self.spec(), self.colors, self.i18n.clone());
        let body = self.render_body();
        let entity = cx.entity().clone();
        let root = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx)
            });
        }));
        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// Involved nodes
// ---------------------------------------------------------------------------

/// One related-node row in the Involved Nodes dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvolvedEntry {
    /// Target node id.
    pub id: NodeId,
    /// Display name.
    pub label: String,
    /// Relation kind (e.g. `link`, `anchor`, `shared`).
    pub kind: String,
}

/// Close result of the Involved Nodes dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvolvedResult {
    /// Jump to the selected node.
    Jump(NodeId),
    /// Dialog closed without an action.
    Close,
}

/// Involved-nodes dialog state machine. The related-node list is supplied by
/// the caller; backlink / shared-group computation lives in the navigation
/// and search layers.
#[derive(Debug, Clone)]
pub struct InvolvedNodesState {
    entries: Vec<InvolvedEntry>,
    filter: String,
    selected: usize,
    outcome: Option<InvolvedResult>,
}

impl InvolvedNodesState {
    /// Build the state from explicit related-node entries.
    pub fn new(entries: Vec<InvolvedEntry>) -> Self {
        Self {
            entries,
            filter: String::new(),
            selected: 0,
            outcome: None,
        }
    }

    /// Current filter text.
    #[must_use]
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Entries matching the filter (case-insensitive substring on the name).
    #[must_use]
    pub fn filtered(&self) -> Vec<&InvolvedEntry> {
        let needle = self.filter.trim().to_lowercase();
        self.entries
            .iter()
            .filter(|entry| needle.is_empty() || entry.label.to_lowercase().contains(&needle))
            .collect()
    }

    /// Apply a new filter; the selection resets to the first match.
    pub fn set_filter(&mut self, raw: &str) {
        self.filter = raw.to_owned();
        self.selected = 0;
    }

    /// Move the selection up, staying at the first row.
    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    /// Move the selection down, staying at the last row.
    pub fn move_down(&mut self) {
        let len = self.filtered().len();
        if self.selected + 1 < len {
            self.selected += 1;
        }
    }

    /// Currently selected filtered entry, if any.
    #[must_use]
    pub fn selected(&self) -> Option<&InvolvedEntry> {
        self.filtered().get(self.selected).copied()
    }

    /// Emit a jump to the selected node; `None` when the list is empty.
    pub fn jump(&mut self) -> Option<InvolvedResult> {
        match self.selected() {
            Some(entry) => {
                let outcome = InvolvedResult::Jump(entry.id);
                self.outcome = Some(outcome.clone());
                Some(outcome)
            }
            None => None,
        }
    }

    /// Close the dialog without an action.
    pub fn close(&mut self) {
        self.outcome = Some(InvolvedResult::Close);
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<&InvolvedResult> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Route a frame keystroke: `Up`/`Down` move, `Enter` jumps, `Escape`
    /// closes, printable characters refine the filter.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<InvolvedResult> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.close();
                Some(InvolvedResult::Close)
            }
            FrameAction::Confirm => self.jump(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "up" => {
                    self.move_up();
                    None
                }
                "down" => {
                    self.move_down();
                    None
                }
                "backspace" | "delete" => {
                    self.filter.pop();
                    self.selected = 0;
                    None
                }
                _ => {
                    if let Some(ch) = key.key_char {
                        self.filter.push(ch);
                        self.selected = 0;
                    }
                    None
                }
            },
        }
    }
}

/// GPUI projection of [`InvolvedNodesState`].
pub struct InvolvedNodesDialog {
    state: InvolvedNodesState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<InvolvedCallback>,
}

impl InvolvedNodesDialog {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: InvolvedNodesState,
        colors: ShellColors,
        i18n: I18n,
    ) -> Self {
        Self {
            state,
            colors,
            i18n,
            title: title.into(),
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &InvolvedNodesState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: InvolvedCallback) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.jump();
            }
            DialogOutcome::Cancelled => self.state.close(),
            DialogOutcome::Custom(_) => {}
        }
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
        cx.notify();
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
        cx.notify();
    }

    fn spec(&self) -> DialogFrameSpec {
        let mut spec = DialogFrameSpec::new(&self.title);
        spec.buttons = vec![
            DialogButton::new("Go To", DialogButtonRole::Positive).with_default(true),
            DialogButton::new("Close", DialogButtonRole::Negative),
        ];
        spec.default_button = Some(0);
        spec
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let border = rgba(self.colors.foreground, 0.25);

        let filter = self.state.filter();
        let filter_text = if filter.is_empty() {
            self.i18n.tr("Filter nodes…")
        } else {
            filter.to_owned()
        };
        let filter_row = div()
            .flex()
            .flex_row()
            .items_center()
            .px(px(8.0))
            .py(px(6.0))
            .border_1()
            .border_color(border)
            .child(div().child(filter_text).text_color(if filter.is_empty() {
                dimmed
            } else {
                fg
            }));

        let mut rows = Vec::new();
        for entry in self.state.filtered() {
            rows.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(8.0))
                    .py(px(5.0))
                    .text_color(fg)
                    .child(div().child(entry.label.clone()))
                    .child(div().child(format!("({})", entry.kind)).text_color(dimmed)),
            );
        }
        if rows.is_empty() {
            rows.push(
                div().px(px(8.0)).py(px(5.0)).child(
                    div()
                        .child(self.i18n.tr("No involved nodes."))
                        .text_color(dimmed),
                ),
            );
        }
        let list = div().flex().flex_col().children(rows);
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(filter_row)
            .child(list)
    }
}

impl Render for InvolvedNodesDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut shell = DialogFrameShell::new(self.spec(), self.colors, self.i18n.clone());
        let body = self.render_body();
        let entity = cx.entity().clone();
        let root = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx)
            });
        }));
        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// Tree summary
// ---------------------------------------------------------------------------

/// Whole-tree statistics shown in the Tree Summary Information dialog.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeSummary {
    /// Rich text nodes.
    pub rich_text_nodes: usize,
    /// Plain text nodes.
    pub plain_text_nodes: usize,
    /// Code nodes (any other syntax).
    pub code_nodes: usize,
    /// Persisted PNG images.
    pub images: usize,
    /// LaTeX boxes.
    pub latex_boxes: usize,
    /// Embedded files.
    pub embedded_files: usize,
    /// Heavy and light tables.
    pub tables: usize,
    /// Code boxes.
    pub codeboxes: usize,
    /// Header anchors.
    pub anchors: usize,
    /// Nodes mirroring a shared master.
    pub shared_nodes: usize,
    /// Distinct shared master groups.
    pub shared_groups: usize,
    /// Total characters across all node text.
    pub chars: usize,
}

/// Close result of the summary dialog (read-only dialog: only close).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummaryResult {
    /// Dialog closed.
    Close,
}

/// Tree summary dialog state machine.
#[derive(Debug, Clone)]
pub struct TreeSummaryState {
    summary: TreeSummary,
    outcome: Option<SummaryResult>,
}

impl TreeSummaryState {
    /// Compute the statistics over the whole document.
    #[must_use]
    pub fn from_document(doc: &Document) -> Self {
        let mut summary = TreeSummary::default();
        let mut groups = std::collections::HashSet::new();
        for id in doc.tree.preorder() {
            let Some(entry) = doc.node(id) else {
                continue;
            };
            match entry.data.syntax.as_str() {
                RICH_TEXT_SYNTAX => summary.rich_text_nodes += 1,
                PLAIN_TEXT_SYNTAX => summary.plain_text_nodes += 1,
                _ => summary.code_nodes += 1,
            }
            summary.chars += entry.content.char_len();
            if let Some(master) = entry.shared_master_id {
                summary.shared_nodes += 1;
                groups.insert(master);
            }
            for anchor in &entry.content.anchors {
                match anchor {
                    ct_core::AnchoredObject::ImagePng(_) => summary.images += 1,
                    ct_core::AnchoredObject::ImageAnchor(_) => summary.anchors += 1,
                    ct_core::AnchoredObject::ImageLatex(_) => summary.latex_boxes += 1,
                    ct_core::AnchoredObject::ImageEmbFile(_) => summary.embedded_files += 1,
                    ct_core::AnchoredObject::TableHeavy(_)
                    | ct_core::AnchoredObject::TableLight(_) => {
                        summary.tables += 1;
                    }
                    ct_core::AnchoredObject::CodeBox(_) => summary.codeboxes += 1,
                    ct_core::AnchoredObject::Link(_) => {}
                }
            }
        }
        summary.shared_groups = groups.len();
        Self {
            summary,
            outcome: None,
        }
    }

    /// Build the state from an explicit summary (tests / injection).
    pub fn new(summary: TreeSummary) -> Self {
        Self {
            summary,
            outcome: None,
        }
    }

    /// Computed statistics.
    #[must_use]
    pub fn summary(&self) -> &TreeSummary {
        &self.summary
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<SummaryResult> {
        self.outcome
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Close the dialog.
    pub fn close(&mut self) {
        self.outcome = Some(SummaryResult::Close);
    }

    /// Route a frame keystroke: `Enter` / `Escape` close the dialog.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<SummaryResult> {
        match classify_frame_key(key) {
            FrameAction::Cancel | FrameAction::Confirm => {
                self.close();
                Some(SummaryResult::Close)
            }
            FrameAction::FocusNext | FrameAction::FocusPrev | FrameAction::None => None,
        }
    }
}

/// GPUI projection of [`TreeSummaryState`].
pub struct TreeSummaryDialog {
    state: TreeSummaryState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<SummaryCallback>,
}

impl TreeSummaryDialog {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: TreeSummaryState,
        colors: ShellColors,
        i18n: I18n,
    ) -> Self {
        Self {
            state,
            colors,
            i18n,
            title: title.into(),
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &TreeSummaryState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: SummaryCallback) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed | DialogOutcome::Cancelled => self.state.close(),
            DialogOutcome::Custom(_) => {}
        }
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome(), window);
        }
        cx.notify();
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome(), window);
        }
        cx.notify();
    }

    fn spec(&self) -> DialogFrameSpec {
        let mut spec = DialogFrameSpec::new(&self.title);
        spec.buttons = vec![DialogButton::new("OK", DialogButtonRole::Positive).with_default(true)];
        spec.default_button = Some(0);
        spec
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let summary = self.state.summary();

        let rows: Vec<(&str, usize)> = vec![
            ("Number of Rich Text Nodes", summary.rich_text_nodes),
            ("Number of Plain Text Nodes", summary.plain_text_nodes),
            ("Number of Code Nodes", summary.code_nodes),
            ("Number of Images", summary.images),
            ("Number of LatexBoxes", summary.latex_boxes),
            ("Number of Embedded Files", summary.embedded_files),
            ("Number of Tables", summary.tables),
            ("Number of CodeBoxes", summary.codeboxes),
            ("Number of Anchors", summary.anchors),
            ("Number of Shared Nodes / Groups", summary.shared_nodes),
            ("Number of Characters", summary.chars),
        ];

        let mut body = Vec::new();
        for (label, value) in rows {
            body.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .child(div().child(self.i18n.tr(label)).text_color(dimmed))
                    .child(div().child(format!("{value}")).text_color(fg)),
            );
        }
        div().flex().flex_col().gap(px(6.0)).children(body)
    }
}

impl Render for TreeSummaryDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut shell = DialogFrameShell::new(self.spec(), self.colors, self.i18n.clone());
        let body = self.render_body();
        let entity = cx.entity().clone();
        let root = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx)
            });
        }));
        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// About
// ---------------------------------------------------------------------------

/// Close result of the About dialog (read-only dialog: only close).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AboutResult {
    /// Dialog closed.
    Close,
}

/// About dialog state machine: application name, version, authors, license
/// and website. Version comes from the package metadata; no network access.
#[derive(Debug, Clone)]
pub struct AboutState {
    program: String,
    version: String,
    comments: String,
    license: String,
    website: String,
    authors: Vec<String>,
    outcome: Option<AboutResult>,
}

impl AboutState {
    /// Build the About dialog content from the package metadata.
    pub fn new() -> Self {
        let license = "This program is free software; you can redistribute it and/or modify \
it under the terms of the GNU General Public License as published by \
the Free Software Foundation; either version 3 of the License, or \
(at your option) any later version.";
        Self {
            program: "CherryTree".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            comments: "A Hierarchical Note Taking Application, featuring Rich Text and Syntax Highlighting".to_owned(),
            license: license.to_owned(),
            website: "https://www.giuspen.net/cherrytree/".to_owned(),
            authors: vec![
                "Giuseppe Penone <giuspen@gmail.com>".to_owned(),
                "Evgenii Gurianov <https://github.com/txe>".to_owned(),
            ],
            outcome: None,
        }
    }

    /// Program name.
    #[must_use]
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Package version.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Short description.
    #[must_use]
    pub fn comments(&self) -> &str {
        &self.comments
    }

    /// License text.
    #[must_use]
    pub fn license(&self) -> &str {
        &self.license
    }

    /// Website URL (display only; no link activation).
    #[must_use]
    pub fn website(&self) -> &str {
        &self.website
    }

    /// Author credits.
    #[must_use]
    pub fn authors(&self) -> &[String] {
        &self.authors
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<AboutResult> {
        self.outcome
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Close the dialog.
    pub fn close(&mut self) {
        self.outcome = Some(AboutResult::Close);
    }

    /// Route a frame keystroke: `Enter` / `Escape` close the dialog.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<AboutResult> {
        match classify_frame_key(key) {
            FrameAction::Cancel | FrameAction::Confirm => {
                self.close();
                Some(AboutResult::Close)
            }
            FrameAction::FocusNext | FrameAction::FocusPrev | FrameAction::None => None,
        }
    }
}

impl Default for AboutState {
    fn default() -> Self {
        Self::new()
    }
}

/// GPUI projection of [`AboutState`].
pub struct AboutDialog {
    state: AboutState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<AboutCallback>,
}

impl AboutDialog {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: AboutState,
        colors: ShellColors,
        i18n: I18n,
    ) -> Self {
        Self {
            state,
            colors,
            i18n,
            title: title.into(),
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &AboutState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: AboutCallback) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed | DialogOutcome::Cancelled => self.state.close(),
            DialogOutcome::Custom(_) => {}
        }
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome(), window);
        }
        cx.notify();
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome(), window);
        }
        cx.notify();
    }

    fn spec(&self) -> DialogFrameSpec {
        let mut spec = DialogFrameSpec::new(&self.title);
        spec.buttons = vec![DialogButton::new("OK", DialogButtonRole::Positive).with_default(true)];
        spec.default_button = Some(0);
        spec
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let state = &self.state;

        let title_line = div()
            .flex()
            .flex_row()
            .gap(px(8.0))
            .child(div().child(state.program().to_owned()).text_color(fg))
            .child(
                div()
                    .child(format!("v{}", state.version()))
                    .text_color(dimmed),
            );

        let mut author_lines = Vec::new();
        for author in state.authors() {
            author_lines.push(div().child(author.clone()).text_color(fg));
        }

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(title_line)
            .child(div().child(state.comments().to_owned()).text_color(dimmed))
            .child(div().flex().flex_col().gap(px(2.0)).children(author_lines))
            .child(div().child(state.website().to_owned()).text_color(dimmed))
            .child(div().child(state.license().to_owned()).text_color(dimmed))
    }
}

impl Render for AboutDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut shell = DialogFrameShell::new(self.spec(), self.colors, self.i18n.clone());
        let body = self.render_body();
        let entity = cx.entity().clone();
        let root = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx)
            });
        }));
        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// Tree context menu
// ---------------------------------------------------------------------------

/// One semantic entry in the tree context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeMenuItem {
    /// Upstream command id (matches the command registry).
    pub command: &'static str,
    /// Visible label.
    pub label: &'static str,
    /// Stock icon name (may be empty).
    pub icon: &'static str,
    /// Whether the command mutates the document/tree (read-only sensitivity).
    pub editable: bool,
}

impl TreeMenuItem {
    /// Build a menu entry.
    pub fn new(
        command: &'static str,
        label: &'static str,
        icon: &'static str,
        editable: bool,
    ) -> Self {
        Self {
            command,
            label,
            icon,
            editable,
        }
    }
}

/// Result of activating a context menu entry, or dismissing the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeMenuAction {
    /// Dispatch the registered command id.
    Command(&'static str),
    /// Menu dismissed without an action.
    Close,
}

/// Semantic tree context menu state machine with keyboard navigation.
#[derive(Debug, Clone)]
pub struct TreeContextMenuState {
    items: Vec<TreeMenuItem>,
    selected: usize,
    outcome: Option<TreeMenuAction>,
}

impl TreeContextMenuState {
    /// Build the menu from explicit entries.
    pub fn new(items: Vec<TreeMenuItem>) -> Self {
        Self {
            items,
            selected: 0,
            outcome: None,
        }
    }

    /// Default entries aligned with the command registry and the supported
    /// tree operations.
    pub fn default_items() -> Vec<TreeMenuItem> {
        vec![
            TreeMenuItem::new("tree_add_node", "Add Node...", "ct_tree-node-add", true),
            TreeMenuItem::new(
                "tree_add_subnode",
                "Add Subnode...",
                "ct_tree-subnode-add",
                true,
            ),
            TreeMenuItem::new("tree_dup_node", "Duplicate Node", "ct_tree-node-dupl", true),
            TreeMenuItem::new(
                "tree_dup_node_subnodes",
                "Duplicate Node and Subnodes",
                "ct_tree-nodesub-dupl",
                true,
            ),
            TreeMenuItem::new(
                "tree_shared_node",
                "Create Shared Node",
                "ct_tree-node-shared",
                true,
            ),
            TreeMenuItem::new(
                "tree_node_prop",
                "Change Node Properties...",
                "ct_cherry_edit",
                true,
            ),
            TreeMenuItem::new("tree_node_toggle_ro", "Toggle Read Only", "ct_locked", true),
            TreeMenuItem::new("node_bookmark", "Add to Bookmarks", "ct_pin-add", true),
            TreeMenuItem::new(
                "node_unbookmark",
                "Remove from Bookmarks",
                "ct_pin-remove",
                true,
            ),
            TreeMenuItem::new("tree_node_up", "Node Up", "ct_go-up", true),
            TreeMenuItem::new("tree_node_down", "Node Down", "ct_go-down", true),
            TreeMenuItem::new("tree_node_left", "Node Left", "ct_go-back", true),
            TreeMenuItem::new("tree_node_right", "Node Right", "ct_go-forward", true),
            TreeMenuItem::new(
                "tree_all_sort_asc",
                "Sort Tree Ascending",
                "ct_sort-asc",
                true,
            ),
            TreeMenuItem::new(
                "tree_all_sort_desc",
                "Sort Tree Descending",
                "ct_sort-desc",
                true,
            ),
            TreeMenuItem::new("tree_node_del", "Delete Node", "ct_edit_delete", true),
            TreeMenuItem::new("select_node", "Quick Node Selection...", "ct_find", false),
        ]
    }

    /// Build the menu with the default entries.
    pub fn default_menu() -> Self {
        Self::new(Self::default_items())
    }

    /// Menu entries in display order.
    #[must_use]
    pub fn items(&self) -> &[TreeMenuItem] {
        &self.items
    }

    /// Currently selected entry, if any.
    #[must_use]
    pub fn selected(&self) -> Option<&TreeMenuItem> {
        self.items.get(self.selected)
    }

    /// Selection index.
    #[must_use]
    pub fn selected_index(&self) -> usize {
        self.selected
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<TreeMenuAction> {
        self.outcome
    }

    /// Whether the menu is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Move the selection up, wrapping around.
    pub fn move_up(&mut self) {
        let count = self.items.len();
        if count > 0 {
            self.selected = (self.selected + count - 1) % count;
        }
    }

    /// Move the selection down, wrapping around.
    pub fn move_down(&mut self) {
        let count = self.items.len();
        if count > 0 {
            self.selected = (self.selected + 1) % count;
        }
    }

    /// Activate the selected entry; `None` when the menu is empty.
    pub fn activate(&mut self) -> Option<TreeMenuAction> {
        match self.selected() {
            Some(item) => {
                let action = TreeMenuAction::Command(item.command);
                self.outcome = Some(action);
                Some(action)
            }
            None => None,
        }
    }

    /// Dismiss the menu without an action.
    pub fn close(&mut self) {
        self.outcome = Some(TreeMenuAction::Close);
    }

    /// Route a frame keystroke: `Up`/`Down` move (wrap), `Enter` activates,
    /// `Escape` dismisses.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<TreeMenuAction> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.close();
                Some(TreeMenuAction::Close)
            }
            FrameAction::Confirm => self.activate(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "up" => {
                    self.move_up();
                    None
                }
                "down" => {
                    self.move_down();
                    None
                }
                _ => None,
            },
        }
    }
}

/// GPUI projection of [`TreeContextMenuState`]: a menu overlay panel.
pub struct TreeContextMenu {
    state: TreeContextMenuState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<MenuCallback>,
}

impl TreeContextMenu {
    /// Construct the view over a state machine.
    pub fn new(state: TreeContextMenuState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &TreeContextMenuState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: MenuCallback) {
        self.on_outcome = Some(callback);
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome(), window, cx);
        }
        cx.notify();
    }

    fn render_panel(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let border = rgba(self.colors.foreground, 0.25);
        let bg = rgba(self.colors.background, 1.0);

        let mut rows = Vec::new();
        for (index, item) in self.state.items().iter().enumerate() {
            let is_selected = index == self.state.selected_index();
            let label = self.i18n.tr(item.label);
            let mut row = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(6.0))
                .text_color(fg)
                .child(div().child(label));
            if is_selected {
                row = row.bg(rgba(self.colors.foreground, 0.12));
            }
            rows.push(row);
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .px(px(10.0))
                    .py(px(6.0))
                    .child(div().child(self.i18n.tr("No actions.")).text_color(fg)),
            );
        }
        div()
            .flex()
            .flex_col()
            .w(px(240.0))
            .bg(bg)
            .border_1()
            .border_color(border)
            .occlude()
            .children(rows)
    }
}

impl Render for TreeContextMenu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = self.render_panel();
        let entity = cx.entity().clone();
        let root = entity.clone();
        // The menu overlay itself owns the key route; there is no dimmed
        // frame mask, matching the upstream popup menu.
        body.on_key_down(move |event: &KeyDownEvent, window, cx| {
            root.update(cx, |view, cx| view.handle_key(event, window, cx));
        })
    }
}
