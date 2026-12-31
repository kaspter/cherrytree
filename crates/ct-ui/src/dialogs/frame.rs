//! Generic modal dialog frame: display-free model + GPUI shell render helper.
//!
//! The frame owns the parts every M11 dialog shares:
//!
//! * button definitions ([`DialogButton`]) with a coarse role
//!   ([`DialogButtonRole`]);
//! * the close result ([`DialogOutcome`]: confirmed / cancelled / custom);
//! * the layout specification ([`DialogFrameSpec`]): title, constrained
//!   panel size that fits the 1280×800 window, scrollable body, button row,
//!   default button and whether `Escape` may cancel;
//! * the keyboard routing table ([`classify_frame_key`]) and the focus-cycle
//!   helper ([`FocusCycle`]);
//! * the GPUI [`DialogFrameShell`]: dimmed overlay mask, centered panel,
//!   title bar, scrollable body slot and the button row.
//!
//! The concrete dialog views ([`crate::dialogs::message`],
//! [`crate::dialogs::input`]) build a [`DialogFrameSpec`] from their own
//! state, hand their body element to the shell and forward root key events
//! to the frame router. The shell never opens a window itself; the shell app
//! owns overlay visibility and focus (T11.7).

use std::sync::Arc;

use gpui_kit::{App, Div, InteractiveElement, ParentElement, Rgba, Styled, Window, div, px};

use crate::click_id::clickable;
use crate::i18n::I18n;
use crate::theme::{Color, ShellColors};

/// Default panel width; stays well inside the 1280×800 window.
pub const DEFAULT_DIALOG_WIDTH: f32 = 520.0;
/// Default panel height; the body scrolls past this limit instead of overflowing.
pub const DEFAULT_DIALOG_MAX_HEIGHT: f32 = 600.0;
/// Horizontal padding around the panel body.
const BODY_PADDING_X: f32 = 12.0;
/// Vertical padding around the panel body.
const BODY_PADDING_Y: f32 = 8.0;
/// Space reserved for title bar + button row so the body never overflows.
const CHROME_HEIGHT: f32 = 124.0;
/// Mask alpha over the application behind the dialog.
const MASK_ALPHA: f32 = 0.35;
/// Default-button emphasis background alpha.
const DEFAULT_BG_ALPHA: f32 = 0.08;

/// Coarse role of a frame button, mapped onto the close outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogButtonRole {
    /// Affirmative action (OK / Yes / Open / Save). Maps to
    /// [`DialogOutcome::Confirmed`].
    Positive,
    /// Rejecting or destructive action (No / Cancel / Delete). Maps to
    /// [`DialogOutcome::Cancelled`].
    Negative,
    /// Neutral action with its own custom label (e.g. Help). Maps to
    /// [`DialogOutcome::Custom`].
    Other,
}

/// A button rendered in the frame button row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogButton {
    /// Localized button label shown verbatim.
    pub label: String,
    /// Role used for outcome mapping and emphasis.
    pub role: DialogButtonRole,
    /// Whether this button is the default (activated by `Enter`).
    pub is_default: bool,
}

impl DialogButton {
    /// Build a button with the given label and role; not the default button.
    pub fn new(label: impl Into<String>, role: DialogButtonRole) -> Self {
        Self {
            label: label.into(),
            role,
            is_default: false,
        }
    }

    /// Mark this button as the default (`Enter`) button.
    pub fn with_default(mut self, is_default: bool) -> Self {
        self.is_default = is_default;
        self
    }
}

/// Result of closing a modal dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogOutcome {
    /// The affirmative / default button was accepted.
    Confirmed,
    /// The dialog was cancelled (Cancel / No / Escape / mask close).
    Cancelled,
    /// A neutral custom button with its own label.
    Custom(String),
}

/// Layout and behaviour specification for a modal frame.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogFrameSpec {
    /// Window title shown in the title bar.
    pub title: String,
    /// Panel width in px; clamped to fit the 1280×800 window.
    pub width: f32,
    /// Maximum panel height in px; the body scrolls past this limit.
    pub max_height: f32,
    /// Whether `Escape` may cancel the dialog.
    pub cancellable: bool,
    /// Index into [`Self::buttons`] of the default (`Enter`) button.
    pub default_button: Option<usize>,
    /// Button row entries, left to right.
    pub buttons: Vec<DialogButton>,
}

impl DialogFrameSpec {
    /// Build a specification with the standard 520×600 constraint and no
    /// buttons yet.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            width: DEFAULT_DIALOG_WIDTH,
            max_height: DEFAULT_DIALOG_MAX_HEIGHT,
            cancellable: true,
            default_button: None,
            buttons: Vec::new(),
        }
    }

    /// The default-button index, rejected if it points past the button row.
    #[must_use]
    pub fn default_button_index(&self) -> Option<usize> {
        self.default_button
            .filter(|index| *index < self.buttons.len())
    }

    /// Resolve the outcome for a button, from its role.
    #[must_use]
    pub fn outcome_for(button: &DialogButton) -> DialogOutcome {
        match button.role {
            DialogButtonRole::Positive => DialogOutcome::Confirmed,
            DialogButtonRole::Negative => DialogOutcome::Cancelled,
            DialogButtonRole::Other => DialogOutcome::Custom(button.label.clone()),
        }
    }
}

/// Display-free keyboard descriptor for the frame router.
///
/// Kept GPUI-free so the routing table can be exercised headless; views
/// translate the GPUI keystroke into this shape before forwarding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogKey {
    /// Logical key name (`escape`, `enter`, `tab`, `up`, …).
    pub key: String,
    /// Printed character for a plain typing key, if any.
    pub key_char: Option<char>,
    /// Shift modifier held.
    pub shift: bool,
    /// Control modifier held.
    pub control: bool,
    /// Alt modifier held.
    pub alt: bool,
    /// Platform (Super/Command) modifier held.
    pub platform: bool,
}

impl DialogKey {
    /// Build a descriptor from a logical key and optional printed character.
    pub fn new(key: impl Into<String>, key_char: Option<char>) -> Self {
        Self {
            key: key.into(),
            key_char,
            shift: false,
            control: false,
            alt: false,
            platform: false,
        }
    }

    /// Translate a GPUI keystroke: the printed character keeps only its first
    /// Unicode scalar value, matching the single-character editing gestures
    /// the state machines implement.
    pub fn from_parts(
        key: impl Into<String>,
        key_char: Option<&str>,
        shift: bool,
        control: bool,
        alt: bool,
        platform: bool,
    ) -> Self {
        Self {
            key: key.into(),
            key_char: key_char.and_then(|value| value.chars().next()),
            shift,
            control,
            alt,
            platform,
        }
    }

    /// Attach the modifier flags to the descriptor.
    pub fn with_modifiers(mut self, shift: bool, control: bool, alt: bool, platform: bool) -> Self {
        self.shift = shift;
        self.control = control;
        self.alt = alt;
        self.platform = platform;
        self
    }
}

/// Action resolved by the frame keyboard router.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameAction {
    /// Accept the default / affirmative button.
    Confirm,
    /// Cancel the dialog.
    Cancel,
    /// Move focus to the next control.
    FocusNext,
    /// Move focus to the previous control.
    FocusPrev,
    /// Key handled by the dialog itself, or left for the shell.
    None,
}

/// Route a keystroke through the frame-level table.
///
/// Chord bindings (Control / Alt / Platform / Function) never reach the frame
/// table: they belong to the shell or to the dialog's own editing gestures.
#[must_use]
pub fn classify_frame_key(key: &DialogKey) -> FrameAction {
    if key.control || key.alt || key.platform {
        return FrameAction::None;
    }
    match key.key.as_str() {
        "escape" => FrameAction::Cancel,
        "enter" => FrameAction::Confirm,
        "tab" => FrameAction::FocusNext,
        "iso_left_tab" => FrameAction::FocusPrev,
        _ => FrameAction::None,
    }
}

/// Display-free focus cycle: wraps around over the dialog's controls.
///
/// The view renders the focused control; `Tab` / `Shift+Tab` advance through
/// [`FocusCycle::next`] / [`FocusCycle::prev`]. An empty control count keeps
/// the index at zero without panicking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusCycle {
    count: usize,
    index: usize,
}

impl FocusCycle {
    /// Build a cycle over `count` controls, starting at the first one.
    pub fn new(count: usize) -> Self {
        Self { count, index: 0 }
    }

    /// Update the control count, clamping the current index into range.
    pub fn set_count(&mut self, count: usize) {
        self.count = count;
        self.index = self.index.min(count.saturating_sub(1));
    }

    /// Advance to the next control, wrapping around.
    pub fn next(&mut self) {
        if self.count > 0 {
            self.index = (self.index + 1) % self.count;
        }
    }

    /// Move to the previous control, wrapping around.
    pub fn prev(&mut self) {
        if self.count > 0 {
            self.index = (self.index + self.count - 1) % self.count;
        }
    }

    /// Current focused control index.
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }
}

/// Outcome callback: the shell hands the resolved [`DialogOutcome`] to the
/// owning view, which applies it to its state machine.
pub type FrameOutcomeCallback = Arc<dyn Fn(DialogOutcome, &mut Window, &mut App) + 'static>;

fn rgba(color: Color, alpha: f32) -> Rgba {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: alpha,
    }
}

/// GPUI modal shell: mask + centered panel + title bar + body slot + button row.
///
/// Constructed from a [`DialogFrameSpec`]; the concrete view attaches its body
/// element with [`DialogFrameShell::set_body`] and its outcome callback with
/// [`DialogFrameShell::set_on_outcome`], then renders the shell. The shell is a
/// pure projection: it holds no state machine of its own and never dispatches
/// an action beyond forwarding the clicked button's outcome.
pub struct DialogFrameShell {
    spec: DialogFrameSpec,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<FrameOutcomeCallback>,
}

impl DialogFrameShell {
    /// Build the shell from a frame specification, theme colors and catalog.
    pub fn new(spec: DialogFrameSpec, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            spec,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Attach the outcome callback invoked when a button is clicked.
    pub fn set_on_outcome(&mut self, callback: FrameOutcomeCallback) {
        self.on_outcome = Some(callback);
    }

    /// Read-only access to the frame specification (views / tests).
    #[must_use]
    pub fn spec(&self) -> &DialogFrameSpec {
        &self.spec
    }

    fn render_button(&self, button: &DialogButton, index: usize) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let border = rgba(self.colors.foreground, 0.30);
        let label = self.i18n.tr(&button.label);
        let outcome = DialogFrameSpec::outcome_for(button);
        let callback = self.on_outcome.clone();

        let mut element = clickable(
            div()
                .px(px(10.0))
                .py(px(5.0))
                .border_1()
                .border_color(border)
                .text_color(fg)
                .child(label),
            ("dialog-frame-button", index),
        );
        if button.is_default {
            element = element.bg(rgba(self.colors.foreground, DEFAULT_BG_ALPHA));
        }
        element.interactivity().on_click(move |_event, window, cx| {
            if let Some(callback) = &callback {
                callback(outcome.clone(), window, cx);
            }
        });
        element
    }

    fn render_button_row(&self) -> Div {
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_end()
            .gap(px(8.0))
            .px(px(BODY_PADDING_X))
            .py(px(BODY_PADDING_Y));
        for (index, button) in self.spec.buttons.iter().enumerate() {
            row = row.child(self.render_button(button, index));
        }
        row
    }

    /// Render the complete modal shell: mask, centered panel, title bar,
    /// body slot and button row. The dialog body element is supplied by the
    /// concrete view on each render.
    #[must_use]
    pub fn render(&self, body: Div) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let bg = rgba(self.colors.background, 1.0);
        let border = rgba(self.colors.foreground, 0.25);
        let mask = rgba(self.colors.foreground, MASK_ALPHA);

        let title = self.i18n.tr(&self.spec.title);
        let title_bar = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(px(BODY_PADDING_X))
            .py(px(BODY_PADDING_Y))
            .child(div().child(title).text_color(fg));

        let body_slot = div()
            .flex()
            .flex_col()
            .px(px(BODY_PADDING_X))
            .py(px(BODY_PADDING_Y))
            .max_h(px((self.spec.max_height - CHROME_HEIGHT).max(120.0)))
            .child(body);

        let panel = div()
            .flex()
            .flex_col()
            .w(px(self.spec.width))
            .max_h(px(self.spec.max_height))
            .bg(bg)
            .border_1()
            .border_color(border)
            .occlude()
            .child(title_bar)
            .child(body_slot)
            .child(self.render_button_row());

        div()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .right(px(0.0))
            .bottom(px(0.0))
            .bg(mask)
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .child(panel)
    }
}
