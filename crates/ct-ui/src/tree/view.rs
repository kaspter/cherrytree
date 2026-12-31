//! GPUI interactive tree sidebar view.
//!
//! The view projects the [`super::model`] rows into a virtualized
//! [`uniform_list`]; selection state lives in the [`SelectionModel`]. This
//! is the only GPUI-touching module of the tree task. It never mutates the
//! document: every write intent is handed to the shell through the
//! [`TreeAction`] callback (T9.5 executes the operation against the core
//! document and pushes a refreshed snapshot back via [`TreeView::set_document`]).
//!
//! Upstream references:
//! - `out/oracle-src/src/ct/ct_main_win_events.cc:147-202` (row click / expand)
//! - `out/oracle-src/src/ct/ct_main_win_multi_node_events.cc:417-470` (drop)
//! - `docs/rust/spec/tree-sidebar.md` §4.2 (keys), §6 (DnD), §7 (selection)

use std::collections::HashSet;
use std::sync::Arc;

use ct_core::{Document, NodeId};
use gpui_kit::{
    App, AppContext, ClickEvent, Context, Div, Entity, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, Keystroke, MouseButton, ParentElement, Render, Rgba, ScrollStrategy,
    Styled, Svg, UniformListScrollHandle, Window, div, px, svg, uniform_list,
};

use crate::click_id::clickable;
use crate::theme::{Color, ShellColors};

use super::dnd::{DropIntent, DropPosition};
use super::icons::{TreeIconConfig, icon_bytes};
use super::model::{Row, TreeFilter, ancestor_chain, first_match, visible_rows_filtered};
use super::selection::SelectionModel;

/// Callback invoked when a row is activated (selected) by the user.
pub type SelectCallback = Box<dyn Fn(&mut Window, &mut App, NodeId) + 'static>;

/// Callback invoked for every semantic tree action the view emits.
pub type ActionCallback = Box<dyn Fn(&mut Window, &mut App, TreeAction) + 'static>;

/// Selection mode carried with a [`TreeAction::Select`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectMode {
    /// Plain click: replace the selection.
    Single,
    /// Ctrl/Cmd click: toggle the row.
    Toggle,
    /// Shift click: select the range from the anchor.
    Range,
}

/// Semantic tree action handed to the shell. The view does not execute the
/// write itself; T9.5 routes it to [`super::ops::apply_tree_op`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeAction {
    /// Selection changed to one row, with the held modifier.
    Select { id: NodeId, mode: SelectMode },
    /// Activate the node (Enter / double click).
    Activate(NodeId),
    /// Toggle the node's expanded state.
    ToggleExpand(NodeId),
    /// Begin inline renaming on the cursor node.
    BeginRename(NodeId),
    /// Commit the inline rename buffer.
    CommitRename { id: NodeId, name: String },
    /// Cancel inline renaming without applying the buffer.
    CancelRename,
    /// Add a child under the target node.
    AddChild(NodeId),
    /// Add a sibling after the target node.
    AddSibling(NodeId),
    /// Delete the selected roots.
    Delete(Vec<NodeId>),
    /// Move the cursor node up one sibling.
    MoveUp(NodeId),
    /// Move the cursor node down one sibling.
    MoveDown(NodeId),
    /// Indent the cursor node under its previous sibling.
    Indent(NodeId),
    /// Outdent the cursor node below its parent.
    Outdent(NodeId),
    /// Drop the selection onto a target row.
    Drop {
        source: Vec<NodeId>,
        target: NodeId,
        position: DropPosition,
        keep_focus: bool,
    },
    /// Flip the bookmark state of the cursor node.
    ToggleBookmark(NodeId),
    /// The locate-bar filter changed.
    FilterChanged(String),
    /// Clear the active filter.
    ClearFilter,
    /// Reveal (expand ancestors and scroll to) a node.
    Reveal(NodeId),
    /// Cursor moved during keyboard navigation.
    MoveCursor { cursor: NodeId, extend: bool },
    /// Context menu requested on a row (full menu belongs to M11).
    ContextMenu(NodeId),
}

/// Inline rename editing state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameState {
    /// Node being renamed.
    pub id: NodeId,
    /// Current edit buffer.
    pub buffer: String,
}

/// Pure mapping result for normal-mode tree keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeKeyCommand {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    Home,
    End,
    Activate,
    BeginRename,
    ClearFilter,
}

/// Classified rename-editor keystroke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameKey {
    Insert(char),
    Backspace,
    Commit,
    Cancel,
    Other,
}

/// Map a normal-mode keystroke to a tree command, if the tree owns the key.
///
/// Ctrl / Alt / Super / Function chords are left to the shell command layer;
/// Shift is preserved for range selection and does not disqualify a tree key.
pub fn map_tree_key(keystroke: &Keystroke) -> Option<TreeKeyCommand> {
    if keystroke.modifiers.control
        || keystroke.modifiers.alt
        || keystroke.modifiers.platform
        || keystroke.modifiers.function
    {
        return None;
    }
    Some(match keystroke.key.as_str() {
        "up" => TreeKeyCommand::MoveUp,
        "down" => TreeKeyCommand::MoveDown,
        "left" => TreeKeyCommand::MoveLeft,
        "right" => TreeKeyCommand::MoveRight,
        "home" => TreeKeyCommand::Home,
        "end" => TreeKeyCommand::End,
        "enter" => TreeKeyCommand::Activate,
        "f2" => TreeKeyCommand::BeginRename,
        "escape" => TreeKeyCommand::ClearFilter,
        _ => return None,
    })
}

/// Classify a keystroke while inline renaming.
pub fn map_rename_key(keystroke: &Keystroke) -> RenameKey {
    if keystroke.modifiers.control
        || keystroke.modifiers.alt
        || keystroke.modifiers.platform
        || keystroke.modifiers.function
    {
        return RenameKey::Other;
    }
    match keystroke.key.as_str() {
        "escape" => RenameKey::Cancel,
        "enter" => RenameKey::Commit,
        "backspace" | "delete" => RenameKey::Backspace,
        _ => keystroke
            .key_char
            .as_ref()
            .and_then(|value| value.chars().next())
            .map(RenameKey::Insert)
            .unwrap_or(RenameKey::Other),
    }
}

/// Resolve a drop row fraction (0.0 top .. 1.0 bottom) to a drop position.
pub fn drop_position_at(fraction: f32) -> DropPosition {
    if fraction < DND_TOP {
        DropPosition::Before
    } else if fraction > DND_BOTTOM {
        DropPosition::After
    } else {
        DropPosition::Into
    }
}

/// Drag payload carried between source rows and drop handlers.
#[derive(Clone)]
struct TreeDragPayload {
    source: Vec<NodeId>,
    keep_focus: bool,
    label: String,
}

/// Minimal drag-preview entity (GPUI requires a renderable entity for the
/// dragged value).
struct DragPreview {
    label: String,
}

impl Render for DragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().px(px(8.0)).py(px(4.0)).child(self.label.clone())
    }
}

const ROW_INDENT_PX: f32 = 12.0;
const ICON_SIZE_PX: f32 = 14.0;
const DND_TOP: f32 = 0.34;
const DND_BOTTOM: f32 = 0.66;

/// Interactive tree sidebar entity.
pub struct TreeView {
    doc: Arc<Document>,
    config: TreeIconConfig,
    colors: ShellColors,
    expanded: HashSet<NodeId>,
    selection: SelectionModel,
    on_select: Option<SelectCallback>,
    on_action: Option<ActionCallback>,
    scroll_handle: UniformListScrollHandle,
    focus_handle: Option<FocusHandle>,
    filter: String,
    rename: Option<RenameState>,
    pending_drop: Option<DropIntent>,
}

impl TreeView {
    /// Construct the view state. The entity is created by the shell via
    /// `cx.new(|cx| TreeView::new(...))`.
    pub fn new(doc: Arc<Document>, config: TreeIconConfig, colors: ShellColors) -> Self {
        Self {
            doc,
            config,
            colors,
            expanded: HashSet::new(),
            selection: SelectionModel::new(),
            on_select: None,
            on_action: None,
            scroll_handle: UniformListScrollHandle::default(),
            focus_handle: None,
            filter: String::new(),
            rename: None,
            pending_drop: None,
        }
    }

    /// Register the selection callback (T4.4 / shell wiring, kept for
    /// compatibility).
    pub fn set_on_select(&mut self, callback: SelectCallback) {
        self.on_select = Some(callback);
    }

    /// Register the semantic action callback (T9.5 shell integration).
    pub fn set_on_action(&mut self, callback: ActionCallback) {
        self.on_action = Some(callback);
    }

    /// Replace the document snapshot and prune stale expansion, selection,
    /// rename and drop state.
    pub fn set_document(&mut self, doc: Arc<Document>, cx: &mut Context<Self>) {
        self.doc = doc;
        let existing: HashSet<NodeId> = self.doc.tree.node_ids().collect();
        self.expanded.retain(|id| existing.contains(id));

        let order = self.order();
        let kept: Vec<NodeId> = self
            .selection
            .selected()
            .iter()
            .copied()
            .filter(|id| existing.contains(id))
            .collect();
        let mut next = SelectionModel::new();
        for id in &kept {
            next.click(*id, true, false, &order);
        }
        self.selection = next;

        self.rename = None;
        self.pending_drop = None;
        self.filter = String::new();
        cx.notify();
    }

    /// Take keyboard focus.
    pub fn focus(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(handle) = &self.focus_handle {
            handle.focus(window, cx);
        }
    }

    /// Update the active locate filter and snap the cursor to the first match
    /// if it fell out of the filtered projection.
    pub fn set_filter(&mut self, query: String, cx: &mut Context<Self>) {
        self.filter = query;
        self.rename = None;
        let order = self.order();
        let still_visible = self
            .selection
            .cursor_node()
            .is_some_and(|cursor| order.contains(&cursor));
        let first = (!still_visible)
            .then(|| first_match(&self.doc, &self.filter()))
            .flatten();
        if let Some(first) = first {
            self.selection.set_single(first);
        }
        cx.notify();
    }

    /// Current filter string.
    pub fn filter(&self) -> TreeFilter {
        TreeFilter::new(self.filter.clone())
    }

    /// Current inline rename state, if editing.
    pub fn rename_state(&self) -> Option<&RenameState> {
        self.rename.as_ref()
    }

    /// Current tree cursor.
    pub fn cursor_node(&self) -> Option<NodeId> {
        self.selection.cursor_node()
    }

    /// Selected node ids in visible-row preorder, folded by data holder.
    pub fn selected_nodes(&self) -> Vec<NodeId> {
        let order = self.order();
        self.selection.selected_nodes_dedup(&self.doc, &order)
    }

    /// Selected roots (selected nodes whose parent is not selected).
    pub fn selected_roots(&self) -> Vec<NodeId> {
        self.selection.roots(&self.doc)
    }

    /// Current projected rows (filtered + expanded projection).
    pub fn visible_rows(&self) -> Vec<Row> {
        self.projected_rows()
    }

    /// Expand the ancestor chain, select the node and scroll it into view.
    pub fn reveal_and_select(&mut self, id: NodeId, cx: &mut Context<Self>) {
        for ancestor in ancestor_chain(&self.doc, id) {
            self.expanded.insert(ancestor);
        }
        self.selection.set_single(id);
        let rows = self.projected_rows();
        if let Some(index) = rows.iter().position(|row| row.id == id) {
            self.scroll_handle
                .scroll_to_item(index, ScrollStrategy::Top);
        }
        cx.notify();
    }

    /// Toggle a node's expanded state.
    pub fn toggle_expand(&mut self, id: NodeId, cx: &mut Context<Self>) {
        if !self.expanded.remove(&id) {
            self.expanded.insert(id);
        }
        cx.notify();
    }

    /// Emit an action through the shell callback, if one is registered.
    fn emit(&self, action: TreeAction, window: &mut Window, cx: &mut App) {
        if let Some(callback) = &self.on_action {
            callback(window, cx, action);
        }
    }

    fn projected_rows(&self) -> Vec<Row> {
        visible_rows_filtered(&self.doc, &self.expanded, &self.filter(), &self.config)
    }

    fn order(&self) -> Vec<NodeId> {
        self.projected_rows().iter().map(|row| row.id).collect()
    }

    fn row_by_id(&self, id: NodeId) -> Option<Row> {
        self.projected_rows().into_iter().find(|row| row.id == id)
    }

    /// Handle a row activation: update selection, fire select callback and
    /// emit the action.
    fn row_clicked(&mut self, id: NodeId, event: &ClickEvent, window: &mut Window, cx: &mut App) {
        let additive = event.modifiers().control || event.modifiers().platform;
        let extend = event.modifiers().shift;
        let order = self.order();
        self.selection.click(id, additive, extend, &order);
        let mode = if additive {
            SelectMode::Toggle
        } else if extend {
            SelectMode::Range
        } else {
            SelectMode::Single
        };
        self.emit(TreeAction::Select { id, mode }, window, cx);
        if let Some(callback) = &self.on_select {
            callback(window, cx, id);
        }
    }

    fn arrow_clicked(&mut self, id: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_expand(id, cx);
        self.emit(TreeAction::ToggleExpand(id), window, cx);
        cx.stop_propagation();
    }

    fn move_cursor(
        &mut self,
        delta: isize,
        extend: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let order = self.order();
        if order.is_empty() {
            return;
        }
        self.selection.move_cursor(&order, delta, extend);
        if let Some(cursor) = self.selection.cursor_node() {
            self.emit(TreeAction::MoveCursor { cursor, extend }, window, cx);
        }
        cx.notify();
    }

    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename.is_some() {
            self.handle_rename_key(event, window, cx);
            return;
        }
        let Some(command) = map_tree_key(&event.keystroke) else {
            return;
        };
        cx.stop_propagation();
        let extend = event.keystroke.modifiers.shift;
        match command {
            TreeKeyCommand::MoveUp => self.move_cursor(-1, extend, window, cx),
            TreeKeyCommand::MoveDown => self.move_cursor(1, extend, window, cx),
            TreeKeyCommand::Home => self.move_cursor_to_edge(true, window, cx),
            TreeKeyCommand::End => self.move_cursor_to_edge(false, window, cx),
            TreeKeyCommand::MoveLeft => self.navigate_left(window, cx),
            TreeKeyCommand::MoveRight => self.navigate_right(window, cx),
            TreeKeyCommand::Activate => {
                if let Some(cursor) = self.selection.cursor_node() {
                    self.emit(TreeAction::Activate(cursor), window, cx);
                }
            }
            TreeKeyCommand::BeginRename => self.begin_rename(window, cx),
            TreeKeyCommand::ClearFilter => {
                if !self.filter.trim().is_empty() {
                    self.filter.clear();
                    cx.notify();
                }
            }
        }
    }

    fn move_cursor_to_edge(&mut self, home: bool, window: &mut Window, cx: &mut Context<Self>) {
        let order = self.order();
        let Some(&target) = order.first().filter(|_| home).or_else(|| order.last()) else {
            return;
        };
        self.selection.set_single(target);
        self.emit(
            TreeAction::MoveCursor {
                cursor: target,
                extend: false,
            },
            window,
            cx,
        );
        cx.notify();
    }

    fn navigate_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cursor) = self.selection.cursor_node() else {
            return;
        };
        let Some(row) = self.row_by_id(cursor) else {
            return;
        };
        if row.has_children && row.expanded {
            self.expanded.remove(&cursor);
            self.emit(TreeAction::ToggleExpand(cursor), window, cx);
        } else if !row.parent.is_root() {
            self.selection.set_single(row.parent);
        }
        cx.notify();
    }

    fn navigate_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cursor) = self.selection.cursor_node() else {
            return;
        };
        let Some(row) = self.row_by_id(cursor) else {
            return;
        };
        if !row.has_children {
            return;
        }
        if !row.expanded {
            self.expanded.insert(cursor);
            self.emit(TreeAction::ToggleExpand(cursor), window, cx);
        } else if let Some(first) = self
            .doc
            .tree
            .children_of(cursor)
            .ok()
            .and_then(|children| children.first().copied())
        {
            self.selection.set_single(first);
        }
        cx.notify();
    }

    fn begin_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cursor) = self.selection.cursor_node() else {
            return;
        };
        let Some(row) = self.row_by_id(cursor) else {
            return;
        };
        if row.is_readonly {
            return;
        }
        self.rename = Some(RenameState {
            id: cursor,
            buffer: row.name,
        });
        self.emit(TreeAction::BeginRename(cursor), window, cx);
        cx.notify();
    }

    fn handle_rename_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match map_rename_key(&event.keystroke) {
            RenameKey::Cancel => self.finish_rename(false, window, cx),
            RenameKey::Commit => self.finish_rename(true, window, cx),
            RenameKey::Backspace => {
                if let Some(state) = &mut self.rename {
                    state.buffer.pop();
                }
                cx.notify();
            }
            RenameKey::Insert(ch) => {
                if let Some(state) = &mut self.rename {
                    state.buffer.push(ch);
                }
                cx.notify();
            }
            RenameKey::Other => {}
        }
    }

    fn finish_rename(&mut self, commit: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.rename.take() else {
            return;
        };
        if commit {
            self.emit(
                TreeAction::CommitRename {
                    id: state.id,
                    name: state.buffer,
                },
                window,
                cx,
            );
        } else {
            self.emit(TreeAction::CancelRename, window, cx);
        }
        cx.notify();
    }
}

impl Render for TreeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.focus_handle.is_none() {
            self.focus_handle = Some(cx.focus_handle());
        }
        let rows = self.projected_rows();
        let selected: HashSet<NodeId> = self.selection.selected().iter().copied().collect();
        let drag_source = self.selected_roots();
        let colors = self.colors;
        let rename = self.rename.clone();
        let pending = self.pending_drop;
        let key_entity = cx.entity().clone();
        let row_entity = cx.entity().clone();

        div()
            .flex()
            .flex_col()
            .size_full()
            .text_color(color_to_rgba(colors.foreground))
            .track_focus(
                self.focus_handle
                    .as_ref()
                    .expect("focus handle created above"),
            )
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                key_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
            .child(
                uniform_list(
                    "tree-sidebar-rows",
                    rows.len(),
                    move |range, _window, _cx| {
                        rows[range]
                            .iter()
                            .map(|row| {
                                row_element(
                                    row,
                                    &selected,
                                    &drag_source,
                                    colors,
                                    row_entity.clone(),
                                    pending,
                                    &rename,
                                )
                            })
                            .collect()
                    },
                )
                .h_full()
                .track_scroll(&self.scroll_handle),
            )
    }
}

/// Build one row element. Kept free of `self` so the closure can capture the
/// precomputed selection set, colors and pending drop by value.
#[allow(clippy::too_many_arguments)]
fn row_element(
    row: &Row,
    selected: &HashSet<NodeId>,
    drag_source: &[NodeId],
    colors: ShellColors,
    entity: Entity<TreeView>,
    pending: Option<DropIntent>,
    rename: &Option<RenameState>,
) -> Div {
    let id = row.id;
    let is_selected = selected.contains(&id);
    let fg = row
        .foreground
        .map(rgb24_to_rgba)
        .unwrap_or_else(|| color_to_rgba(colors.foreground));

    let arrow: Option<String> = row.has_children.then(|| {
        if row.expanded {
            "▾".to_string()
        } else {
            "▸".to_string()
        }
    });
    let primary: Option<Svg> = icon_bytes(row.primary_icon)
        .map(|bytes| svg().data(bytes).w(px(ICON_SIZE_PX)).h(px(ICON_SIZE_PX)));
    let aux: Option<Svg> = row
        .aux_icon
        .and_then(icon_bytes)
        .map(|bytes| svg().data(bytes).w(px(ICON_SIZE_PX)).h(px(ICON_SIZE_PX)));

    let rename_edit = rename.as_ref().filter(|state| state.id == id);
    let label = rename_edit.map(|state| state.buffer.clone());
    let is_drop_target = pending.is_some_and(|intent| intent.target == id);
    let drop_position = pending.map(|intent| intent.position);

    let mut el = clickable(
        div()
            .flex()
            .items_center()
            .pl(px(row.depth as f32 * ROW_INDENT_PX))
            .px(px(6.0))
            .text_color(fg),
        ("tree-row", id.raw() as u64),
    );
    if is_selected || is_drop_target {
        el = el.bg(highlight_bg());
    }
    if drop_position == Some(DropPosition::Before) {
        el = el.border_t_1();
    } else if drop_position == Some(DropPosition::After) {
        el = el.border_b_1();
    }

    let row_entity = entity.clone();
    el.interactivity()
        .on_click(move |event: &ClickEvent, window, cx| {
            row_entity.update(cx, |view, cx| view.row_clicked(id, event, window, cx));
        });

    let arrow_entity = entity.clone();
    let arrow_el = match arrow {
        Some(glyph) => {
            let mut arrow_el = clickable(
                div()
                    .w(px(ICON_SIZE_PX))
                    .items_center()
                    .justify_center()
                    .child(glyph),
                ("tree-arrow", id.raw() as u64),
            );
            arrow_el
                .interactivity()
                .on_click(move |_event, window, cx| {
                    arrow_entity.update(cx, |view, cx| view.arrow_clicked(id, window, cx));
                });
            arrow_el
        }
        None => div().w(px(ICON_SIZE_PX)),
    };

    let payload = TreeDragPayload {
        source: drag_source.to_vec(),
        keep_focus: false,
        label: row.name.clone(),
    };
    let menu_entity = entity.clone();
    let drop_entity = entity.clone();
    let move_entity = entity.clone();
    el.interactivity()
        .on_drag(payload.clone(), |value, _point, _window, cx| {
            cx.new(|_| DragPreview {
                label: value.label.clone(),
            })
        });
    el = el
        .on_mouse_down(MouseButton::Right, move |_event, window, cx| {
            menu_entity.update(cx, |view, cx| {
                view.emit(TreeAction::ContextMenu(id), window, cx);
            });
        })
        .on_drag_move::<TreeDragPayload>(move |event, _window, cx| {
            let height = event.bounds.size.height.as_f32();
            let fraction = if height > 0.0 {
                (event.event.position.y.as_f32() / height).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let position = drop_position_at(fraction);
            move_entity.update(cx, |view, _cx| {
                view.pending_drop = Some(DropIntent {
                    target: id,
                    position,
                });
            });
        })
        .on_drop::<TreeDragPayload>(move |payload, window, cx| {
            let source = payload.source.clone();
            let keep_focus = payload.keep_focus;
            drop_entity.update(cx, |view, cx| {
                let pending = view.pending_drop.take();
                if let Some(intent) = pending {
                    view.emit(
                        TreeAction::Drop {
                            source,
                            target: intent.target,
                            position: intent.position,
                            keep_focus,
                        },
                        window,
                        cx,
                    );
                }
            });
        });

    let name_el = match label {
        Some(buffer) => div().child(buffer).child("▍"),
        None => div().child(row.name.clone()),
    };

    el.child(arrow_el)
        .children(primary)
        .children(aux)
        .child(name_el)
}

fn color_to_rgba(color: Color) -> Rgba {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: 1.0,
    }
}

fn rgb24_to_rgba(color: ct_core::Rgb24) -> Rgba {
    Rgba {
        r: ((color.value() >> 16) & 0xff) as f32 / 255.0,
        g: ((color.value() >> 8) & 0xff) as f32 / 255.0,
        b: (color.value() & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

fn highlight_bg() -> Rgba {
    // Upstream `tt_sel_bg`; M4 uses a neutral highlight until T4.3 theme
    // tokens land (spec OBS-8).
    Rgba {
        r: 0.78,
        g: 0.82,
        b: 0.92,
        a: 1.0,
    }
}
