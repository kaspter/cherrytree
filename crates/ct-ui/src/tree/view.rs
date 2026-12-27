//! GPUI read-only tree sidebar view.
//!
//! The view projects the [`super::model`] rows into a virtualized
//! [`uniform_list`]; selection state lives in the [`SelectionModel`]. This is
//! the only GPUI-touching module of the T4.2 tree task; it never mutates the
//! document. Shell integration (modifier detection, focus transfer, editor
//! binding) lands with T4.1/T4.3 wiring; the view exposes stable accessors and
//! an `on_select` callback for T4.4.

use std::collections::HashSet;
use std::sync::Arc;

use ct_core::{Document, NodeId};
use gpui_kit::{
    App, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement, Render, Rgba,
    ScrollStrategy, Styled, Svg, UniformListScrollHandle, Window, div, px, svg, uniform_list,
};

use crate::theme::{Color, ShellColors};

use super::icons::{TreeIconConfig, icon_bytes};
use super::model::{Row, ancestor_chain, visible_rows};
use super::selection::SelectionModel;

/// Callback invoked when a row is activated (selected) by the user.
pub type SelectCallback = Box<dyn Fn(&mut Window, &mut App, NodeId) + 'static>;

const ROW_INDENT_PX: f32 = 12.0;
const ICON_SIZE_PX: f32 = 14.0;

/// Read-only tree sidebar entity.
pub struct TreeView {
    doc: Arc<Document>,
    config: TreeIconConfig,
    colors: ShellColors,
    expanded: HashSet<NodeId>,
    selection: SelectionModel,
    on_select: Option<SelectCallback>,
    scroll_handle: UniformListScrollHandle,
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
            scroll_handle: UniformListScrollHandle::default(),
        }
    }

    /// Register the selection callback (T4.4 / shell wiring).
    pub fn set_on_select(&mut self, callback: SelectCallback) {
        self.on_select = Some(callback);
    }

    /// Current tree cursor.
    pub fn cursor_node(&self) -> Option<NodeId> {
        self.selection.cursor_node()
    }

    /// Selected node ids in visible-row preorder, folded by data holder.
    pub fn selected_nodes(&self) -> Vec<NodeId> {
        let rows = visible_rows(&self.doc, &self.expanded, &self.config);
        let order: Vec<NodeId> = rows.iter().map(|row| row.id).collect();
        self.selection.selected_nodes_dedup(&self.doc, &order)
    }

    /// Selected roots (selected nodes whose parent is not selected).
    pub fn selected_roots(&self) -> Vec<NodeId> {
        self.selection.roots(&self.doc)
    }

    /// Expand the ancestor chain, select the node and scroll it into view.
    /// Used by bookmark jumps / node link navigation (T4.4).
    pub fn reveal_and_select(&mut self, id: NodeId, cx: &mut Context<Self>) {
        for ancestor in ancestor_chain(&self.doc, id) {
            self.expanded.insert(ancestor);
        }
        self.selection.set_single(id);
        let rows = visible_rows(&self.doc, &self.expanded, &self.config);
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

    /// Activate a row: update selection, notify, fire the select callback.
    fn activate_row(
        &mut self,
        id: NodeId,
        additive: bool,
        extend: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let rows = visible_rows(&self.doc, &self.expanded, &self.config);
        let order: Vec<NodeId> = rows.iter().map(|row| row.id).collect();
        self.selection.click(id, additive, extend, &order);
        if let Some(callback) = &self.on_select {
            callback(window, cx, id);
        }
    }
}

impl Render for TreeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = visible_rows(&self.doc, &self.expanded, &self.config);
        let selected: HashSet<NodeId> = self.selection.selected().iter().copied().collect();
        let colors = self.colors;
        let entity = cx.entity().clone();

        div()
            .flex()
            .flex_col()
            .size_full()
            .text_color(color_to_rgba(colors.foreground))
            .child(
                uniform_list(
                    "tree-sidebar-rows",
                    rows.len(),
                    move |range, _window, _cx| {
                        rows[range]
                            .iter()
                            .map(|row| row_element(row, &selected, colors, entity.clone()))
                            .collect()
                    },
                )
                .h_full()
                .track_scroll(&self.scroll_handle),
            )
    }
}

/// Build one row element. Kept free of `self` so the closure can capture the
/// precomputed selection set and colors by value.
fn row_element(
    row: &Row,
    selected: &HashSet<NodeId>,
    colors: ShellColors,
    entity: Entity<TreeView>,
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

    let mut el = div()
        .flex()
        .items_center()
        .pl(px(row.depth as f32 * ROW_INDENT_PX))
        .px(px(6.0))
        .text_color(fg);
    if is_selected {
        el = el.bg(highlight_bg());
    }
    el.interactivity().on_click(move |_event, window, cx| {
        entity.update(cx, |this, _cx| {
            this.activate_row(id, false, false, window, _cx);
        });
    });
    el.children(arrow)
        .children(primary)
        .children(aux)
        .child(row.name.clone())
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
