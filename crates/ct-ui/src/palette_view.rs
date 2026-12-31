//! T8.7 command palette GPUI view: search entry, filtered command list,
//! keyboard navigation and activation / cancellation callbacks.
//!
//! The panel mirrors the upstream `CtDialogs::dialog_palette` widget
//! (`ct_dialogs_cmd_palette.cc`): a search entry on top, a scored/sorted
//! command list below, `Up`/`Down` selection, `Enter` activation and
//! `Escape` cancellation. Entries are derived from the existing
//! [`CommandRegistry`] through the display-free [`PaletteModel`]
//! ([`crate::command_palette`]); this module holds only the GPUI projection.
//!
//! Activation never dispatches an action itself. The selected command id is
//! handed to the shell through [`PaletteActivateCallback`], which routes it
//! through the T8.6 [`CommandRouter`](crate::wiring::CommandRouter). Registered
//! commands whose action body belongs to a later wave stay
//! [`PaletteRowState::Pending`](crate::command_palette::PaletteRowState): they
//! render dimmed / marked missing and their callback is never invoked. The
//! shell owns overlay visibility and supplies the availability predicate;
//! this view does not keep a second command table.

use std::sync::Arc;

use gpui_kit::{
    App, Context, Div, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, Rgba, Styled, Window, div, px,
};

use crate::click_id::clickable;
use crate::command_palette::{AvailabilityCheck, PaletteEntry, PaletteModel};
use crate::i18n::I18n;
use crate::theme::{Color, ShellColors};

/// Activation callback: the shell receives the selected command id and routes
/// it through the T8.6 command router. The palette never runs the action.
pub type PaletteActivateCallback = Arc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Close callback: the shell hides the palette overlay after activation or
/// `Escape`.
pub type PaletteCloseCallback = Arc<dyn Fn(&mut Window, &mut App) + 'static>;

const PANEL_WIDTH: f32 = 560.0;
const PANEL_TOP: f32 = 60.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_PADDING_Y: f32 = 6.0;
const SEARCH_PADDING_X: f32 = 12.0;
const SEARCH_PADDING_Y: f32 = 8.0;
const DISABLED_ALPHA: f32 = 0.45;
const DIMMED_ALPHA: f32 = 0.6;
const SELECTED_ALPHA: f32 = 0.16;

/// GPUI command palette view.
///
/// Constructed from a resolved [`PaletteModel`]; the shell injects the
/// activation / close callbacks and the router availability predicate. The
/// view renders whenever mounted; the shell decides when the overlay appears
/// and disappears.
pub struct PaletteView {
    model: PaletteModel,
    colors: ShellColors,
    i18n: I18n,
    /// Text currently typed into the search entry.
    query: String,
    on_activate: Option<PaletteActivateCallback>,
    on_close: Option<PaletteCloseCallback>,
}

impl PaletteView {
    /// Construct the view from a resolved palette model and the shell colors.
    pub fn new(model: PaletteModel, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            model,
            colors,
            i18n,
            query: String::new(),
            on_activate: None,
            on_close: None,
        }
    }

    /// Register the activation callback (shell → T8.6 router dispatch).
    pub fn set_on_activate(&mut self, callback: PaletteActivateCallback) {
        self.on_activate = Some(callback);
    }

    /// Register the close callback (shell hides the overlay).
    pub fn set_on_close(&mut self, callback: PaletteCloseCallback) {
        self.on_close = Some(callback);
    }

    /// Inject the router availability predicate (T8.6). Pending / unavailable
    /// rows render dimmed and cannot be activated.
    pub fn set_availability(&mut self, check: AvailabilityCheck) {
        self.model.set_availability(check);
    }

    /// Read-only access to the palette model (tests / shell inspection).
    pub fn model(&self) -> &PaletteModel {
        &self.model
    }

    /// Current search entry text.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Visible rows projected for the current filter (tests / inspection).
    pub fn entries(&self) -> Vec<PaletteEntry> {
        self.model.entries()
    }

    /// Clear the search entry and reset the list to the full registry order.
    /// The shell calls this when reopening the overlay.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.query.clear();
        self.model.apply_filter(&self.query);
        cx.notify();
    }

    /// Activate the selected row when it is dispatchable; pending / unknown
    /// rows are ignored (no fake handler). Then close the overlay.
    fn activate_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(selected) = self.model.selected() else {
            return;
        };
        let entries = self.model.entries();
        let Some(entry) = entries.iter().find(|row| row.id == selected.id) else {
            return;
        };
        if !entry.is_enabled() {
            return;
        }
        if let Some(callback) = &self.on_activate {
            callback(entry.id, window, cx);
        }
        self.close(window, cx);
    }

    /// Close the overlay through the shell callback (upstream `Escape` /
    /// after `run_command`).
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(callback) = &self.on_close {
            callback(window, cx);
        }
        cx.notify();
    }

    /// Public key forward entry.
    ///
    /// GPUI does not dispatch key events to a child view that has not taken
    /// focus, so the ShellApp root `on_key_down` forwards every keystroke to
    /// this method while the overlay is open. The routing itself is identical
    /// to the view's own render-level handler: printable characters update the
    /// filter; `Up`/`Down` move the selection; `Enter` activates; `Escape`
    /// closes; `Tab` / `Shift+Tab` are intercepted so focus never leaves the
    /// search entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        // Leave chord bindings (Ctrl/Alt/Super/Function) to the shell; plain
        // typing, including Shift-capitalized letters, reaches the entry.
        if keystroke.modifiers.control
            || keystroke.modifiers.alt
            || keystroke.modifiers.platform
            || keystroke.modifiers.function
        {
            return;
        }
        match keystroke.key.as_str() {
            "escape" => self.close(window, cx),
            "enter" => self.activate_selected(window, cx),
            "tab" | "iso_left_tab" => {}
            "up" => {
                self.model.select_previous();
                cx.notify();
            }
            "down" => {
                self.model.select_next();
                cx.notify();
            }
            "backspace" | "delete" => {
                self.query.pop();
                self.model.apply_filter(&self.query);
                cx.notify();
            }
            _ => {
                if let Some(ch) = keystroke
                    .key_char
                    .as_ref()
                    .filter(|value| !value.is_empty())
                {
                    self.query.push_str(ch);
                    self.model.apply_filter(&self.query);
                    cx.notify();
                }
            }
        }
    }

    /// Internal alias kept for the view's own render-level key handler;
    /// delegates to the public [`Self::handle_key`] forward entry.
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.handle_key(event, window, cx);
    }

    fn rgba(color: Color, alpha: f32) -> Rgba {
        Rgba {
            r: color.r as f32 / 255.0,
            g: color.g as f32 / 255.0,
            b: color.b as f32 / 255.0,
            a: alpha,
        }
    }

    /// Clamp a byte offset down to the nearest UTF-8 char boundary so a slice
    /// never splits a multi-byte character.
    fn floor_boundary(text: &str, mut pos: usize) -> usize {
        if pos >= text.len() {
            return text.len();
        }
        while pos > 0 && !text.is_char_boundary(pos) {
            pos -= 1;
        }
        pos
    }

    /// Split `text` at the highlighted byte intervals, marking matched
    /// segments. Intervals come from [`PaletteModel::entries`] and are
    /// byte-accurate for the English source label; slicing is clamped to char
    /// boundaries so a translated fallback label cannot panic on a slice.
    fn segments(text: &str, intervals: &[(usize, usize)]) -> Vec<(String, bool)> {
        let mut out: Vec<(String, bool)> = Vec::new();
        let mut cursor = 0usize;
        for &(raw_start, raw_end) in intervals {
            let start = Self::floor_boundary(text, raw_start);
            let end = Self::floor_boundary(text, raw_end);
            if end <= start {
                continue;
            }
            if start > cursor {
                out.push((text[cursor..start].to_owned(), false));
            }
            out.push((text[start..end].to_owned(), true));
            cursor = end;
        }
        if cursor < text.len() {
            out.push((text[cursor..].to_owned(), false));
        }
        out
    }

    fn render_segments(
        &self,
        text: &str,
        intervals: &[(usize, usize)],
        highlighted: Rgba,
        regular: Rgba,
    ) -> Vec<Div> {
        Self::segments(text, intervals)
            .into_iter()
            .map(|(part, is_match)| {
                div()
                    .child(part)
                    .text_color(if is_match { highlighted } else { regular })
            })
            .collect()
    }

    fn render_row(&self, entry: &PaletteEntry, selected: bool, entity: &Entity<Self>) -> Div {
        let enabled = entry.is_enabled();
        let alpha = match enabled {
            true => 1.0,
            false => DISABLED_ALPHA,
        };
        let fg = Self::rgba(self.colors.foreground, alpha);
        let dimmed = Self::rgba(self.colors.foreground, alpha * DIMMED_ALPHA);
        let highlight = Self::rgba(self.colors.foreground, alpha);

        let label = self.i18n.tr(&entry.label);
        let category = self.i18n.tr(&entry.category);
        let accelerator = entry.accelerator.clone();

        let mut row = clickable(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .px(px(ROW_PADDING_X))
                .py(px(ROW_PADDING_Y))
                .text_color(fg),
            format!("palette-row:{}", entry.id),
        );
        if selected {
            row = row.bg(Self::rgba(self.colors.foreground, SELECTED_ALPHA));
        }

        let mut left = div().flex().flex_row().items_center().gap(px(8.0));
        let mut label_parts = self.render_segments(&label, &entry.label_highlight, highlight, fg);
        left = left.children(label_parts.drain(..));
        if !category.is_empty() {
            left = left.child(div().child(category).text_color(dimmed));
        }
        if !enabled {
            let missing = self.i18n.tr("(not implemented)");
            left = left.child(div().child(missing).text_color(dimmed));
        }

        let shortcut = div().child(accelerator).text_color(dimmed);
        let row_entity = entity.clone();
        let entry_id = entry.id;
        row = row.child(left).child(shortcut);
        if enabled {
            row.interactivity().on_click(move |_event, window, cx| {
                row_entity.update(cx, |view, cx| view.activate_by_id(entry_id, window, cx));
            });
        }
        row
    }

    /// Activate the row with the given id (click handler); re-resolves the row
    /// so a pending state reached between renders cannot fire a stale handler.
    fn activate_by_id(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.model.entries().into_iter().find(|row| row.id == id) else {
            return;
        };
        if !entry.is_enabled() {
            return;
        }
        if let Some(callback) = &self.on_activate {
            callback(entry.id, window, cx);
        }
        self.close(window, cx);
    }
}

impl Render for PaletteView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fg = Self::rgba(self.colors.foreground, 1.0);
        let bg = Self::rgba(self.colors.background, 1.0);
        let border = Self::rgba(self.colors.foreground, 0.25);
        let dimmed = Self::rgba(self.colors.foreground, DIMMED_ALPHA);

        let entity = cx.entity().clone();
        let entries = self.model.entries();
        let selected = self.model.selected().map(|command| command.id);

        let placeholder = self.i18n.tr("Type a command to search…");
        let search_text = if self.query.is_empty() {
            placeholder
        } else {
            self.query.clone()
        };

        let mut rows = Vec::with_capacity(entries.len());
        for entry in &entries {
            let is_selected = selected == Some(entry.id);
            rows.push(self.render_row(entry, is_selected, &entity));
        }

        let search_row = div()
            .flex()
            .flex_row()
            .items_center()
            .px(px(SEARCH_PADDING_X))
            .py(px(SEARCH_PADDING_Y))
            .text_color(if self.query.is_empty() { dimmed } else { fg })
            .child(search_text);

        let list = div().flex().flex_col().children(rows);

        let panel = div()
            .flex()
            .flex_col()
            .w(px(PANEL_WIDTH))
            .bg(bg)
            .border_1()
            .border_color(border)
            .occlude()
            .child(search_row)
            .child(list);

        let root_entity = entity.clone();
        div()
            .absolute()
            .top(px(PANEL_TOP))
            .left(px(0.0))
            .right(px(0.0))
            .flex()
            .flex_row()
            .justify_center()
            .child(panel)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.on_key_down(event, window, cx));
            })
    }
}
