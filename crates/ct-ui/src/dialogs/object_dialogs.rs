//! T11.5 object property dialogs (link / anchor / embedded file / LaTeX /
//! image / code box / table).
//!
//! Each dialog follows the T11.2 framework split:
//!
//! * a display-free state machine (`XxxPropsState`) owning the buffers,
//!   validation errors and the recorded close result; no GPUI `Window` /
//!   `Entity` / `Context` type is held here, so the machines are headless
//!   testable;
//! * a GPUI projection (`XxxPropsDialog`) built on [`DialogFrameShell`] with
//!   the standard `Escape` = cancel / `Enter` = confirm / `Tab` focus routing.
//!
//! The dialogs only collect and validate values; applying them to the document
//! goes through the existing `ct-editor` object / codebox / table edit services
//! and the `EditablePane` adapter, wired by T11.7. No matching or document
//! mutation lives in this module.
//!
//! Degraded fields (recorded in `docs/rust/plan/handoff/T11.5.md`): image
//! rotation / flip / crop, LaTeX compilation, embedded-file open / save
//! execution, code-box font-size application and table row/column structural
//! edits are not expressed by a v1 control; the retained fields keep their
//! round-trip values.

#![forbid(unsafe_code)]
// The view projections and the T11.7-facing accessors are wired into the
// shell by the T11.7 registration; the T11.5 headless tests exercise only the
// state machines, so keep the deferred surface from tripping dead_code here.
#![allow(dead_code)]

use std::sync::Arc;

use ct_core::{AnchorExpandedState, Justification};
use ct_format::LinkTarget;
use gpui_kit::{
    App, Context, Div, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Rgba,
    Styled, Window, div, px,
};

use crate::dialogs::frame::{
    DialogButton, DialogButtonRole, DialogFrameShell, DialogFrameSpec, DialogKey, DialogOutcome,
    FrameAction, classify_frame_key,
};
use crate::i18n::I18n;
use crate::theme::{Color, ShellColors};

/// Outcome callback handed to a GPUI dialog view; mirrors the T11.2
/// `FrameOutcomeCallback` shape for the per-dialog outcome enum.
type OutcomeCallback<T> = Arc<dyn Fn(Option<T>, &mut Window, &mut App) + 'static>;

// ---------------------------------------------------------------------------
// Shared validation plumbing
// ---------------------------------------------------------------------------

/// A single field-level validation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    /// Stable field identifier (also used as the i18n label key).
    pub field: String,
    /// Human readable validation message.
    pub message: String,
}

impl FieldError {
    /// Build a field error.
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

/// Parse a trimmed integer within `min..=max`; `Err` carries the shown message.
fn parse_int_in_range(raw: &str, min: i64, max: i64) -> Result<i64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Value is required.".to_owned());
    }
    let value = trimmed
        .parse::<i64>()
        .map_err(|_| "Value must be a whole number.".to_owned())?;
    if value < min || value > max {
        return Err(format!("Value must be between {min} and {max}."));
    }
    Ok(value)
}

fn rgba(color: Color, alpha: f32) -> Rgba {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: alpha,
    }
}

/// One labeled body row: label column followed by the control column.
fn labeled_row(label: &str, body: Div, fg: Rgba) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .w(px(120.0))
                .child(div().child(label.to_owned()).text_color(fg)),
        )
        .child(body)
}

/// A read-only text row (used for file metadata / degraded notices).
fn info_row(label: &str, value: &str, fg: Rgba, dimmed: Rgba) -> Div {
    labeled_row(
        label,
        div().child(div().child(value.to_owned()).text_color(dimmed)),
        fg,
    )
}

/// Render the collected field errors as one error line per failure.
fn error_line(errors: &[FieldError]) -> Div {
    let mut col = div().flex().flex_col().gap(px(2.0));
    for error in errors {
        col = col.child(
            div()
                .child(format!("{}: {}", error.field, error.message))
                .text_color(rgba(
                    Color {
                        r: 0xc6,
                        g: 0x28,
                        b: 0x28,
                    },
                    1.0,
                )),
        );
    }
    col
}

/// Text entry box body (no shell): shows the buffer or a placeholder.
fn entry_box(buffer: &str, placeholder: &str, fg: Rgba, dimmed: Rgba) -> Div {
    let shown = if buffer.is_empty() {
        placeholder
    } else {
        buffer
    };
    let color = if buffer.is_empty() { dimmed } else { fg };
    div()
        .flex()
        .flex_row()
        .items_center()
        .px(px(6.0))
        .py(px(4.0))
        .border_1()
        .border_color(rgba(Color { r: 0, g: 0, b: 0 }, 0.25))
        .child(div().child(shown.to_owned()).text_color(color))
}

/// Standard OK / Cancel button row specification.
fn ok_cancel_spec(title: &str) -> DialogFrameSpec {
    let mut spec = DialogFrameSpec::new(title);
    spec.buttons = vec![
        DialogButton::new("OK", DialogButtonRole::Positive).with_default(true),
        DialogButton::new("Cancel", DialogButtonRole::Negative),
    ];
    spec.default_button = Some(0);
    spec
}

// ---------------------------------------------------------------------------
// Link property dialog
// ---------------------------------------------------------------------------

/// Link target category, mirroring the four `ct_format::LinkTarget` prefixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkTargetKind {
    /// Web URL (`webs <url>`).
    Web,
    /// Internal node link (`node <id> [anchor]`).
    Node,
    /// Embedded file link (`file <base64>`).
    File,
    /// Folder link (`fold <base64>`).
    Fold,
}

impl LinkTargetKind {
    /// All categories in dialog order.
    #[must_use]
    pub fn all() -> [Self; 4] {
        [Self::Web, Self::Node, Self::File, Self::Fold]
    }

    /// Upstream-facing label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Web => "Web",
            Self::Node => "Node",
            Self::File => "File",
            Self::Fold => "Folder",
        }
    }
}

/// Character style applied to the link label. Upstream inherits the selection
/// formatting; v1 exposes the four coarse weights/italics plus underline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LinkStyle {
    /// Plain label.
    #[default]
    Normal,
    /// Bold weight.
    Bold,
    /// Italic oblique.
    Italic,
    /// Bold + italic.
    BoldItalic,
    /// Underlined.
    Underline,
}

impl LinkStyle {
    /// All styles in dialog order.
    #[must_use]
    pub fn all() -> [Self; 5] {
        [
            Self::Normal,
            Self::Bold,
            Self::Italic,
            Self::BoldItalic,
            Self::Underline,
        ]
    }

    /// Upstream-facing label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Bold => "Bold",
            Self::Italic => "Italic",
            Self::BoldItalic => "Bold Italic",
            Self::Underline => "Underline",
        }
    }
}

/// Confirmed link property result handed to the edit service / T11.7 wiring.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkPropsResult {
    /// Resolved structured target.
    pub target: LinkTarget,
    /// Visible link label.
    pub label: String,
    /// Selected label style.
    pub style: LinkStyle,
}

/// Close outcome of the link dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkPropsOutcome {
    /// Affirmative close carrying the validated result.
    Confirmed(LinkPropsResult),
    /// Dismissive close (Cancel / Escape).
    Cancelled,
}

/// Display-free link dialog state machine.
#[derive(Debug, Clone)]
pub struct LinkPropsState {
    kind: LinkTargetKind,
    address: String,
    label: String,
    style: LinkStyle,
    errors: Vec<FieldError>,
    outcome: Option<LinkPropsOutcome>,
}

impl LinkPropsState {
    /// Build the state from an existing link target (empty strings for a new
    /// link).
    pub fn new(kind: LinkTargetKind, address: &str, label: &str, style: LinkStyle) -> Self {
        Self {
            kind,
            address: address.to_owned(),
            label: label.to_owned(),
            style,
            errors: Vec::new(),
            outcome: None,
        }
    }

    /// Current target category.
    #[must_use]
    pub fn kind(&self) -> LinkTargetKind {
        self.kind
    }

    /// Current address buffer.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Current label buffer.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Current label style.
    #[must_use]
    pub fn style(&self) -> LinkStyle {
        self.style
    }

    /// Recorded validation errors.
    #[must_use]
    pub fn errors(&self) -> &[FieldError] {
        &self.errors
    }

    /// Recorded close outcome, if closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&LinkPropsOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Switch the target category; the address buffer is retained.
    pub fn set_kind(&mut self, kind: LinkTargetKind) {
        self.kind = kind;
        self.errors.clear();
    }

    /// Replace the address buffer.
    pub fn set_address(&mut self, raw: &str) {
        self.address = raw.to_owned();
        self.errors.clear();
    }

    /// Append one typed character to the address buffer.
    pub fn push_address(&mut self, ch: char) {
        self.address.push(ch);
    }

    /// Remove the last address character.
    pub fn backspace_address(&mut self) {
        self.address.pop();
    }

    /// Replace the label buffer.
    pub fn set_label(&mut self, raw: &str) {
        self.label = raw.to_owned();
    }

    /// Append one typed character to the label buffer.
    pub fn push_label(&mut self, ch: char) {
        self.label.push(ch);
    }

    /// Remove the last label character.
    pub fn backspace_label(&mut self) {
        self.label.pop();
    }

    /// Set the label style.
    pub fn set_style(&mut self, style: LinkStyle) {
        self.style = style;
    }

    /// Validate the buffers against the selected category.
    ///
    /// * `Web` — the URL must be non-empty;
    /// * `Node` — the address starts with a signed integer node id, an optional
    ///   anchor may follow;
    /// * `File` / `Fold` — the path must be non-empty.
    pub fn validate(&self) -> Vec<FieldError> {
        let mut errors = Vec::new();
        let trimmed = self.address.trim();
        match self.kind {
            LinkTargetKind::Web => {
                if trimmed.is_empty() {
                    errors.push(FieldError::new("Address", "Web URL is required."));
                }
            }
            LinkTargetKind::Node => {
                let mut fields = trimmed.splitn(2, ' ');
                let id_field = fields.next().unwrap_or("");
                if id_field.parse::<i64>().is_err() {
                    errors.push(FieldError::new(
                        "Address",
                        "Node link requires a numeric node id, e.g. \"42\" or \"42 anchor\".",
                    ));
                }
            }
            LinkTargetKind::File | LinkTargetKind::Fold => {
                if trimmed.is_empty() {
                    errors.push(FieldError::new("Address", "Path is required."));
                }
            }
        }
        errors
    }

    /// Resolve the validated structured target; `None` when validation fails.
    fn resolve_target(&self) -> Option<LinkTarget> {
        let trimmed = self.address.trim().to_owned();
        match self.kind {
            LinkTargetKind::Web => {
                if trimmed.is_empty() {
                    return None;
                }
                let cleaned: String = trimmed.chars().filter(|ch| *ch >= '\u{20}').collect();
                if cleaned.is_empty() {
                    None
                } else {
                    Some(LinkTarget::Webs { url: cleaned })
                }
            }
            LinkTargetKind::Node => {
                let mut fields = trimmed.splitn(2, ' ');
                let id_field = fields.next().unwrap_or("");
                let node_id = id_field.parse::<i64>().ok()?;
                let anchor = fields
                    .next()
                    .filter(|anchor| !anchor.is_empty())
                    .map(str::to_owned);
                Some(LinkTarget::Node { node_id, anchor })
            }
            LinkTargetKind::File => {
                if trimmed.is_empty() {
                    return None;
                }
                Some(LinkTarget::File {
                    path: trimmed.into_bytes(),
                })
            }
            LinkTargetKind::Fold => {
                if trimmed.is_empty() {
                    return None;
                }
                Some(LinkTarget::Fold {
                    path: trimmed.into_bytes(),
                })
            }
        }
    }

    /// Confirm the dialog; a failed validation keeps it open and records the
    /// field errors.
    pub fn confirm(&mut self) -> Option<&LinkPropsOutcome> {
        let errors = self.validate();
        if !errors.is_empty() {
            self.errors = errors;
            return None;
        }
        let target = self.resolve_target()?;
        let label = if self.label.trim().is_empty() {
            trimmed_address_display(&self.address)
        } else {
            self.label.trim().to_owned()
        };
        let result = LinkPropsResult {
            target,
            label,
            style: self.style,
        };
        self.outcome = Some(LinkPropsOutcome::Confirmed(result));
        self.outcome.as_ref()
    }

    /// Dismiss the dialog without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(LinkPropsOutcome::Cancelled);
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<&LinkPropsOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                self.outcome.as_ref()
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "backspace" | "delete" => {
                    self.backspace_address();
                    None
                }
                _ => {
                    if let Some(ch) = key.key_char {
                        self.push_address(ch);
                    }
                    None
                }
            },
        }
    }
}

fn trimmed_address_display(address: &str) -> String {
    address.trim().to_owned()
}

/// GPUI projection of [`LinkPropsState`].
pub struct LinkPropsDialog {
    state: LinkPropsState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<OutcomeCallback<LinkPropsOutcome>>,
}

impl LinkPropsDialog {
    /// Construct the view over a state machine.
    pub fn new(state: LinkPropsState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &LinkPropsState {
        &self.state
    }

    /// Attach the outcome callback invoked after the state machine decides.
    pub fn set_on_outcome(&mut self, callback: OutcomeCallback<LinkPropsOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(&mut self, outcome: DialogOutcome) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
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
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.65);
        let kind_label = self.state.kind().label();
        let address_placeholder = match self.state.kind() {
            LinkTargetKind::Web => "https://example.com",
            LinkTargetKind::Node => "42 [anchor]",
            LinkTargetKind::File => "/path/to/file",
            LinkTargetKind::Fold => "/path/to/folder",
        };

        let kind_row = info_row("Target", kind_label, fg, dimmed);
        let address_row = labeled_row(
            "Address",
            entry_box(&self.state.address, address_placeholder, fg, dimmed),
            fg,
        );
        let label_row = labeled_row(
            "Label",
            entry_box(&self.state.label, "Link label", fg, dimmed),
            fg,
        );
        let style_row = info_row("Style", self.state.style().label(), fg, dimmed);

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(kind_row)
            .child(address_row)
            .child(label_row)
            .child(style_row)
            .child(error_line(&self.state.errors))
    }
}

impl Render for LinkPropsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = ok_cancel_spec("Link");
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome);
                if let Some(callback) = &view.on_outcome {
                    callback(view.state.outcome().cloned(), window, cx);
                }
                cx.notify();
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// Anchor property dialog
// ---------------------------------------------------------------------------

/// Confirmed anchor property result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorPropsResult {
    /// Anchor name.
    pub name: String,
    /// Expansion / collapse state.
    pub state: AnchorExpandedState,
}

/// Close outcome of the anchor dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnchorPropsOutcome {
    /// Affirmative close carrying the validated result.
    Confirmed(AnchorPropsResult),
    /// Dismissive close.
    Cancelled,
}

/// Display-free anchor dialog state machine.
#[derive(Debug, Clone)]
pub struct AnchorPropsState {
    name: String,
    state: AnchorExpandedState,
    errors: Vec<FieldError>,
    outcome: Option<AnchorPropsOutcome>,
}

impl AnchorPropsState {
    /// Build the state from an existing anchor name and state.
    pub fn new(name: &str, state: AnchorExpandedState) -> Self {
        Self {
            name: name.to_owned(),
            state,
            errors: Vec::new(),
            outcome: None,
        }
    }

    /// Current anchor name buffer.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Current expansion state.
    #[must_use]
    pub fn state(&self) -> AnchorExpandedState {
        self.state
    }

    /// Recorded validation errors.
    #[must_use]
    pub fn errors(&self) -> &[FieldError] {
        &self.errors
    }

    /// Recorded close outcome, if closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&AnchorPropsOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Replace the anchor name buffer.
    pub fn set_name(&mut self, raw: &str) {
        self.name = raw.to_owned();
        self.errors.clear();
    }

    /// Append one typed character to the name buffer.
    pub fn push_name(&mut self, ch: char) {
        self.name.push(ch);
    }

    /// Remove the last name character.
    pub fn backspace_name(&mut self) {
        self.name.pop();
    }

    /// Set the expansion state.
    pub fn set_state(&mut self, state: AnchorExpandedState) {
        self.state = state;
    }

    /// Validate: the anchor name must be non-empty.
    pub fn validate(&self) -> Vec<FieldError> {
        let mut errors = Vec::new();
        if self.name.trim().is_empty() {
            errors.push(FieldError::new("Name", "Anchor name is required."));
        }
        errors
    }

    /// Confirm the dialog; a failed validation keeps it open.
    pub fn confirm(&mut self) -> Option<&AnchorPropsOutcome> {
        let errors = self.validate();
        if !errors.is_empty() {
            self.errors = errors;
            return None;
        }
        let result = AnchorPropsResult {
            name: self.name.trim().to_owned(),
            state: self.state,
        };
        self.outcome = Some(AnchorPropsOutcome::Confirmed(result));
        self.outcome.as_ref()
    }

    /// Dismiss the dialog without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(AnchorPropsOutcome::Cancelled);
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<&AnchorPropsOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                self.outcome.as_ref()
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "backspace" | "delete" => {
                    self.backspace_name();
                    None
                }
                _ => {
                    if let Some(ch) = key.key_char {
                        self.push_name(ch);
                    }
                    None
                }
            },
        }
    }
}

/// GPUI projection of [`AnchorPropsState`].
pub struct AnchorPropsDialog {
    state: AnchorPropsState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<OutcomeCallback<AnchorPropsOutcome>>,
}

impl AnchorPropsDialog {
    /// Construct the view over a state machine.
    pub fn new(state: AnchorPropsState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &AnchorPropsState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: OutcomeCallback<AnchorPropsOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(&mut self, outcome: DialogOutcome) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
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
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.65);
        let state_label = match self.state.state() {
            AnchorExpandedState::None => "Normal",
            AnchorExpandedState::Expanded => "Expanded",
            AnchorExpandedState::Collapsed => "Collapsed",
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(labeled_row(
                "Name",
                entry_box(&self.state.name, "Anchor name", fg, dimmed),
                fg,
            ))
            .child(info_row("State", state_label, fg, dimmed))
            .child(error_line(&self.state.errors))
    }
}

impl Render for AnchorPropsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = ok_cancel_spec("Anchor");
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome);
                if let Some(callback) = &view.on_outcome {
                    callback(view.state.outcome().cloned(), window, cx);
                }
                cx.notify();
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// Embedded file property dialog
// ---------------------------------------------------------------------------

/// Confirmed embedded-file property result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbFilePropsResult {
    /// Display name (renamed through this dialog).
    pub name: String,
    /// Optional "Save As" target path; the actual file IO is executed by the
    /// T11.7 / service layer (B9: no external opener in v1).
    pub save_as: Option<String>,
}

/// Close outcome of the embedded-file dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbFilePropsOutcome {
    /// Affirmative close carrying the validated result.
    Confirmed(EmbFilePropsResult),
    /// Dismissive close.
    Cancelled,
}

/// Display-free embedded-file dialog state machine.
#[derive(Debug, Clone)]
pub struct EmbFilePropsState {
    name: String,
    file_path: String,
    file_size: Option<u64>,
    save_as: Option<String>,
    errors: Vec<FieldError>,
    outcome: Option<EmbFilePropsOutcome>,
}

impl EmbFilePropsState {
    /// Build the state from the existing file metadata; `file_path` /
    /// `file_size` are read-only display values.
    pub fn new(name: &str, file_path: &str, file_size: Option<u64>) -> Self {
        Self {
            name: name.to_owned(),
            file_path: file_path.to_owned(),
            file_size,
            save_as: None,
            errors: Vec::new(),
            outcome: None,
        }
    }

    /// Current display name buffer.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Read-only originating path.
    #[must_use]
    pub fn file_path(&self) -> &str {
        &self.file_path
    }

    /// Read-only size in bytes, when known.
    #[must_use]
    pub fn file_size(&self) -> Option<u64> {
        self.file_size
    }

    /// Current "Save As" target path, if entered.
    #[must_use]
    pub fn save_as(&self) -> Option<&str> {
        self.save_as.as_deref()
    }

    /// Recorded validation errors.
    #[must_use]
    pub fn errors(&self) -> &[FieldError] {
        &self.errors
    }

    /// Recorded close outcome, if closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&EmbFilePropsOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Replace the display name buffer.
    pub fn set_name(&mut self, raw: &str) {
        self.name = raw.to_owned();
        self.errors.clear();
    }

    /// Append one typed character to the name buffer.
    pub fn push_name(&mut self, ch: char) {
        self.name.push(ch);
    }

    /// Remove the last name character.
    pub fn backspace_name(&mut self) {
        self.name.pop();
    }

    /// Set / clear the "Save As" target path.
    pub fn set_save_as(&mut self, raw: Option<&str>) {
        self.save_as = raw.map(str::to_owned);
        self.errors.clear();
    }

    /// Append one typed character to the save-as buffer (creating it if empty).
    pub fn push_save_as(&mut self, ch: char) {
        match &mut self.save_as {
            Some(buffer) => buffer.push(ch),
            None => self.save_as = Some(ch.to_string()),
        }
    }

    /// Remove the last save-as character; an empty buffer clears the field.
    pub fn backspace_save_as(&mut self) {
        if let Some(buffer) = &mut self.save_as {
            buffer.pop();
            if buffer.is_empty() {
                self.save_as = None;
            }
        }
    }

    /// Validate: display name required; a non-empty save-as path required when
    /// the field is set.
    pub fn validate(&self) -> Vec<FieldError> {
        let mut errors = Vec::new();
        if self.name.trim().is_empty() {
            errors.push(FieldError::new("Name", "File name is required."));
        }
        if let Some(save_as) = &self.save_as
            && save_as.trim().is_empty()
        {
            errors.push(FieldError::new(
                "Save As",
                "Save As path cannot be empty; clear it to skip saving.",
            ));
        }
        errors
    }

    /// Confirm the dialog; a failed validation keeps it open.
    pub fn confirm(&mut self) -> Option<&EmbFilePropsOutcome> {
        let errors = self.validate();
        if !errors.is_empty() {
            self.errors = errors;
            return None;
        }
        let result = EmbFilePropsResult {
            name: self.name.trim().to_owned(),
            save_as: self
                .save_as
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
        };
        self.outcome = Some(EmbFilePropsOutcome::Confirmed(result));
        self.outcome.as_ref()
    }

    /// Dismiss the dialog without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(EmbFilePropsOutcome::Cancelled);
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<&EmbFilePropsOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                self.outcome.as_ref()
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "backspace" | "delete" => {
                    self.backspace_name();
                    None
                }
                _ => {
                    if let Some(ch) = key.key_char {
                        self.push_name(ch);
                    }
                    None
                }
            },
        }
    }
}

/// GPUI projection of [`EmbFilePropsState`].
pub struct EmbFilePropsDialog {
    state: EmbFilePropsState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<OutcomeCallback<EmbFilePropsOutcome>>,
}

impl EmbFilePropsDialog {
    /// Construct the view over a state machine.
    pub fn new(state: EmbFilePropsState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &EmbFilePropsState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: OutcomeCallback<EmbFilePropsOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(&mut self, outcome: DialogOutcome) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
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
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.65);
        let size_label = self
            .state
            .file_size()
            .map(|size| format!("{size} bytes"))
            .unwrap_or_else(|| "unknown".to_owned());
        let save_as = self.state.save_as().unwrap_or("");
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(labeled_row(
                "Name",
                entry_box(&self.state.name, "File name", fg, dimmed),
                fg,
            ))
            .child(info_row("Path", &self.state.file_path, fg, dimmed))
            .child(info_row("Size", &size_label, fg, dimmed))
            .child(labeled_row(
                "Save As",
                entry_box(save_as, "Optional target path", fg, dimmed),
                fg,
            ))
            .child(error_line(&self.state.errors))
    }
}

impl Render for EmbFilePropsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = ok_cancel_spec("Embedded File");
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome);
                if let Some(callback) = &view.on_outcome {
                    callback(view.state.outcome().cloned(), window, cx);
                }
                cx.notify();
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// LaTeX property dialog
// ---------------------------------------------------------------------------

/// Confirmed LaTeX property result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatexPropsResult {
    /// LaTeX source verbatim; v1 does not compile or rasterize it (B6).
    pub source: String,
}

/// Close outcome of the LaTeX dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LatexPropsOutcome {
    /// Affirmative close carrying the validated result.
    Confirmed(LatexPropsResult),
    /// Dismissive close.
    Cancelled,
}

/// Display-free LaTeX dialog state machine (multi-line source editor).
#[derive(Debug, Clone)]
pub struct LatexPropsState {
    source: String,
    errors: Vec<FieldError>,
    outcome: Option<LatexPropsOutcome>,
}

impl LatexPropsState {
    /// Build the state from the existing source.
    pub fn new(source: &str) -> Self {
        Self {
            source: source.to_owned(),
            errors: Vec::new(),
            outcome: None,
        }
    }

    /// Current source buffer.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Recorded validation errors.
    #[must_use]
    pub fn errors(&self) -> &[FieldError] {
        &self.errors
    }

    /// Recorded close outcome, if closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&LatexPropsOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Replace the whole source buffer.
    pub fn set_source(&mut self, raw: &str) {
        self.source = raw.to_owned();
        self.errors.clear();
    }

    /// Append one typed character (newline included) to the source buffer.
    pub fn push_source(&mut self, ch: char) {
        self.source.push(ch);
    }

    /// Remove the last source character.
    pub fn backspace_source(&mut self) {
        self.source.pop();
    }

    /// Validate: the source must be non-empty.
    pub fn validate(&self) -> Vec<FieldError> {
        let mut errors = Vec::new();
        if self.source.trim().is_empty() {
            errors.push(FieldError::new("Source", "LaTeX source is required."));
        }
        errors
    }

    /// Confirm the dialog; a failed validation keeps it open.
    pub fn confirm(&mut self) -> Option<&LatexPropsOutcome> {
        let errors = self.validate();
        if !errors.is_empty() {
            self.errors = errors;
            return None;
        }
        let result = LatexPropsResult {
            source: self.source.clone(),
        };
        self.outcome = Some(LatexPropsOutcome::Confirmed(result));
        self.outcome.as_ref()
    }

    /// Dismiss the dialog without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(LatexPropsOutcome::Cancelled);
    }

    /// Route a frame keystroke. `Enter` inserts a newline (multi-line buffer);
    /// `Escape` cancels; confirmation goes through the OK button.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<&LatexPropsOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                self.outcome.as_ref()
            }
            FrameAction::Confirm => {
                self.push_source('\n');
                None
            }
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "backspace" | "delete" => {
                    self.backspace_source();
                    None
                }
                _ => {
                    if let Some(ch) = key.key_char {
                        self.push_source(ch);
                    }
                    None
                }
            },
        }
    }
}

/// GPUI projection of [`LatexPropsState`].
pub struct LatexPropsDialog {
    state: LatexPropsState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<OutcomeCallback<LatexPropsOutcome>>,
}

impl LatexPropsDialog {
    /// Construct the view over a state machine.
    pub fn new(state: LatexPropsState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &LatexPropsState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: OutcomeCallback<LatexPropsOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(&mut self, outcome: DialogOutcome) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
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
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.65);
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(div().child(
                "LaTeX source (compilation is not available in this version; the source is stored verbatim).",
            ).text_color(dimmed))
            .child(entry_box(&self.state.source, "\\frac{a}{b}", fg, dimmed))
            .child(error_line(&self.state.errors))
    }
}

impl Render for LatexPropsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = ok_cancel_spec("LatexBox");
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome);
                if let Some(callback) = &view.on_outcome {
                    callback(view.state.outcome().cloned(), window, cx);
                }
                cx.notify();
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// Image property dialog
// ---------------------------------------------------------------------------

/// Upper bound for an image side in px≈pt (upstream spinbutton 1..10000).
pub const MAX_IMAGE_SIDE: i64 = 10_000;
/// Lower bound for an image side in px≈pt.
pub const MIN_IMAGE_SIDE: i64 = 1;

/// Confirmed image property result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagePropsResult {
    /// Requested width in px≈pt.
    pub width_pt: u32,
    /// Requested height in px≈pt.
    pub height_pt: u32,
    /// Whether width/height ratio linkage is on.
    pub keep_ratio: bool,
    /// Horizontal alignment.
    pub alignment: Justification,
    /// Optional link target raw string; `None` clears the link.
    pub link: Option<String>,
    /// Alt / description text (v1: derived from file name / free text).
    pub alt: String,
}

/// Close outcome of the image dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImagePropsOutcome {
    /// Affirmative close carrying the validated result.
    Confirmed(ImagePropsResult),
    /// Dismissive close.
    Cancelled,
}

/// Display-free image dialog state machine.
#[derive(Debug, Clone)]
pub struct ImagePropsState {
    width_raw: String,
    height_raw: String,
    keep_ratio: bool,
    alignment: Justification,
    link: String,
    alt: String,
    errors: Vec<FieldError>,
    outcome: Option<ImagePropsOutcome>,
}

impl ImagePropsState {
    /// Build the state from existing values; `width` / `height` are passed as
    /// raw strings to mirror the upstream spinbuttons.
    pub fn new(
        width: &str,
        height: &str,
        keep_ratio: bool,
        alignment: Justification,
        link: &str,
        alt: &str,
    ) -> Self {
        Self {
            width_raw: width.to_owned(),
            height_raw: height.to_owned(),
            keep_ratio,
            alignment,
            link: link.to_owned(),
            alt: alt.to_owned(),
            errors: Vec::new(),
            outcome: None,
        }
    }

    /// Width raw buffer.
    #[must_use]
    pub fn width_raw(&self) -> &str {
        &self.width_raw
    }

    /// Height raw buffer.
    #[must_use]
    pub fn height_raw(&self) -> &str {
        &self.height_raw
    }

    /// Ratio linkage flag.
    #[must_use]
    pub fn keep_ratio(&self) -> bool {
        self.keep_ratio
    }

    /// Horizontal alignment.
    #[must_use]
    pub fn alignment(&self) -> Justification {
        self.alignment
    }

    /// Link buffer.
    #[must_use]
    pub fn link(&self) -> &str {
        &self.link
    }

    /// Alt / description buffer.
    #[must_use]
    pub fn alt(&self) -> &str {
        &self.alt
    }

    /// Recorded validation errors.
    #[must_use]
    pub fn errors(&self) -> &[FieldError] {
        &self.errors
    }

    /// Recorded close outcome, if closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&ImagePropsOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Replace the width buffer.
    pub fn set_width(&mut self, raw: &str) {
        self.width_raw = raw.to_owned();
        self.errors.clear();
    }

    /// Replace the height buffer.
    pub fn set_height(&mut self, raw: &str) {
        self.height_raw = raw.to_owned();
        self.errors.clear();
    }

    /// Toggle ratio linkage.
    pub fn toggle_keep_ratio(&mut self) {
        self.keep_ratio = !self.keep_ratio;
    }

    /// Set the horizontal alignment.
    pub fn set_alignment(&mut self, alignment: Justification) {
        self.alignment = alignment;
    }

    /// Replace the link buffer.
    pub fn set_link(&mut self, raw: &str) {
        self.link = raw.to_owned();
    }

    /// Replace the alt buffer.
    pub fn set_alt(&mut self, raw: &str) {
        self.alt = raw.to_owned();
    }

    /// Validate both sides against `MIN_IMAGE_SIDE..=MAX_IMAGE_SIDE`.
    pub fn validate(&self) -> Vec<FieldError> {
        let mut errors = Vec::new();
        if parse_int_in_range(&self.width_raw, MIN_IMAGE_SIDE, MAX_IMAGE_SIDE).is_err() {
            errors.push(FieldError::new(
                "Width",
                format!("Width must be between {MIN_IMAGE_SIDE} and {MAX_IMAGE_SIDE}."),
            ));
        }
        if parse_int_in_range(&self.height_raw, MIN_IMAGE_SIDE, MAX_IMAGE_SIDE).is_err() {
            errors.push(FieldError::new(
                "Height",
                format!("Height must be between {MIN_IMAGE_SIDE} and {MAX_IMAGE_SIDE}."),
            ));
        }
        errors
    }

    /// Confirm the dialog; a failed validation keeps it open.
    pub fn confirm(&mut self) -> Option<&ImagePropsOutcome> {
        let errors = self.validate();
        if !errors.is_empty() {
            self.errors = errors;
            return None;
        }
        let width =
            parse_int_in_range(&self.width_raw, MIN_IMAGE_SIDE, MAX_IMAGE_SIDE).ok()? as u32;
        let height =
            parse_int_in_range(&self.height_raw, MIN_IMAGE_SIDE, MAX_IMAGE_SIDE).ok()? as u32;
        let link = (!self.link.trim().is_empty()).then(|| self.link.trim().to_owned());
        let result = ImagePropsResult {
            width_pt: width,
            height_pt: height,
            keep_ratio: self.keep_ratio,
            alignment: self.alignment,
            link,
            alt: self.alt.trim().to_owned(),
        };
        self.outcome = Some(ImagePropsOutcome::Confirmed(result));
        self.outcome.as_ref()
    }

    /// Dismiss the dialog without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(ImagePropsOutcome::Cancelled);
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<&ImagePropsOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                self.outcome.as_ref()
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => None,
        }
    }
}

/// GPUI projection of [`ImagePropsState`].
pub struct ImagePropsDialog {
    state: ImagePropsState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<OutcomeCallback<ImagePropsOutcome>>,
}

impl ImagePropsDialog {
    /// Construct the view over a state machine.
    pub fn new(state: ImagePropsState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &ImagePropsState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: OutcomeCallback<ImagePropsOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(&mut self, outcome: DialogOutcome) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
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
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.65);
        let alignment_label = self.state.alignment().as_str();
        let ratio_label = if self.state.keep_ratio() { "On" } else { "Off" };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(labeled_row(
                "Width",
                entry_box(&self.state.width_raw, "1..10000", fg, dimmed),
                fg,
            ))
            .child(labeled_row(
                "Height",
                entry_box(&self.state.height_raw, "1..10000", fg, dimmed),
                fg,
            ))
            .child(info_row("Keep Ratio", ratio_label, fg, dimmed))
            .child(info_row("Alignment", alignment_label, fg, dimmed))
            .child(labeled_row(
                "Link",
                entry_box(&self.state.link, "Optional link target", fg, dimmed),
                fg,
            ))
            .child(labeled_row(
                "Alt",
                entry_box(&self.state.alt, "Description", fg, dimmed),
                fg,
            ))
            .child(
                div()
                    .child("Rotation, flip and crop are not available in this version.")
                    .text_color(dimmed),
            )
            .child(error_line(&self.state.errors))
    }
}

impl Render for ImagePropsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = ok_cancel_spec("Image");
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome);
                if let Some(callback) = &view.on_outcome {
                    callback(view.state.outcome().cloned(), window, cx);
                }
                cx.notify();
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// Code box property dialog
// ---------------------------------------------------------------------------

/// Width unit: pixels or percentage of the parent text width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CodeBoxWidthUnit {
    /// Pixel width.
    #[default]
    Pixels,
    /// Percentage width.
    Percent,
}

impl CodeBoxWidthUnit {
    /// Upstream-facing label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Pixels => "Pixels",
            Self::Percent => "Percent",
        }
    }
}

/// Lower bound for a code-box pixel width (upstream `MIN_WIDTH`).
pub const CODEBOX_MIN_PIXEL_WIDTH: i64 = 40;
/// Lower bound for a code-box percent width (upstream `PERCENT_MIN`).
pub const CODEBOX_MIN_PERCENT_WIDTH: i64 = 9;
/// Upper bound for a code-box percent width (upstream `PERCENT_MAX`).
pub const CODEBOX_MAX_PERCENT_WIDTH: i64 = 100;
/// Lower bound for a code-box height (upstream `MIN_HEIGHT`).
pub const CODEBOX_MIN_HEIGHT: i64 = 30;
/// Upper bound for a code-box width / height.
pub const CODEBOX_MAX_SIDE: i64 = 10_000;
/// Accepted font-size range when the field is set.
pub const CODEBOX_FONT_SIZE_MIN: i64 = 8;
/// Accepted font-size upper bound.
pub const CODEBOX_FONT_SIZE_MAX: i64 = 72;

/// Confirmed code-box property result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBoxPropsResult {
    /// Syntax language id (label only; no highlight engine in v1, B4).
    pub syntax: String,
    /// Frame width in the selected unit.
    pub width: i32,
    /// Frame height in pixels.
    pub height: i32,
    /// Whether [`Self::width`] is pixels.
    pub width_in_pixels: bool,
    /// Line-number gutter switch (retained; gutter not rendered in v1).
    pub show_line_numbers: bool,
    /// Bracket matching highlight switch (retained; not rendered in v1).
    pub highlight_brackets: bool,
    /// Optional requested font size; application to the rich block is deferred
    /// (degraded, recorded in the handoff).
    pub font_size: Option<u32>,
    /// Optional load-from-text-file path; IO executed by the service layer.
    pub load_path: Option<String>,
    /// Optional save-to-text-file path; IO executed by the service layer.
    pub save_path: Option<String>,
}

/// Close outcome of the code-box dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeBoxPropsOutcome {
    /// Affirmative close carrying the validated result.
    Confirmed(CodeBoxPropsResult),
    /// Dismissive close.
    Cancelled,
}

/// Display-free code-box dialog state machine.
#[derive(Debug, Clone)]
pub struct CodeBoxPropsState {
    syntax: String,
    width_raw: String,
    height_raw: String,
    unit: CodeBoxWidthUnit,
    show_line_numbers: bool,
    highlight_brackets: bool,
    font_size_raw: Option<String>,
    load_path: Option<String>,
    save_path: Option<String>,
    errors: Vec<FieldError>,
    outcome: Option<CodeBoxPropsOutcome>,
}

impl CodeBoxPropsState {
    /// Build the state from existing code-box properties.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        syntax: &str,
        width: &str,
        height: &str,
        unit: CodeBoxWidthUnit,
        show_line_numbers: bool,
        highlight_brackets: bool,
    ) -> Self {
        Self {
            syntax: syntax.to_owned(),
            width_raw: width.to_owned(),
            height_raw: height.to_owned(),
            unit,
            show_line_numbers,
            highlight_brackets,
            font_size_raw: None,
            load_path: None,
            save_path: None,
            errors: Vec::new(),
            outcome: None,
        }
    }

    /// Syntax language buffer.
    #[must_use]
    pub fn syntax(&self) -> &str {
        &self.syntax
    }

    /// Width raw buffer.
    #[must_use]
    pub fn width_raw(&self) -> &str {
        &self.width_raw
    }

    /// Height raw buffer.
    #[must_use]
    pub fn height_raw(&self) -> &str {
        &self.height_raw
    }

    /// Current width unit.
    #[must_use]
    pub fn unit(&self) -> CodeBoxWidthUnit {
        self.unit
    }

    /// Line-number gutter switch.
    #[must_use]
    pub fn show_line_numbers(&self) -> bool {
        self.show_line_numbers
    }

    /// Bracket highlight switch.
    #[must_use]
    pub fn highlight_brackets(&self) -> bool {
        self.highlight_brackets
    }

    /// Optional font-size raw buffer.
    #[must_use]
    pub fn font_size_raw(&self) -> Option<&str> {
        self.font_size_raw.as_deref()
    }

    /// Optional load-file path.
    #[must_use]
    pub fn load_path(&self) -> Option<&str> {
        self.load_path.as_deref()
    }

    /// Optional save-file path.
    #[must_use]
    pub fn save_path(&self) -> Option<&str> {
        self.save_path.as_deref()
    }

    /// Recorded validation errors.
    #[must_use]
    pub fn errors(&self) -> &[FieldError] {
        &self.errors
    }

    /// Recorded close outcome, if closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&CodeBoxPropsOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Replace the syntax buffer.
    pub fn set_syntax(&mut self, raw: &str) {
        self.syntax = raw.to_owned();
    }

    /// Replace the width buffer.
    pub fn set_width(&mut self, raw: &str) {
        self.width_raw = raw.to_owned();
        self.errors.clear();
    }

    /// Replace the height buffer.
    pub fn set_height(&mut self, raw: &str) {
        self.height_raw = raw.to_owned();
        self.errors.clear();
    }

    /// Switch the width unit.
    pub fn set_unit(&mut self, unit: CodeBoxWidthUnit) {
        self.unit = unit;
        self.errors.clear();
    }

    /// Toggle the line-number gutter switch.
    pub fn toggle_line_numbers(&mut self) {
        self.show_line_numbers = !self.show_line_numbers;
    }

    /// Toggle the bracket highlight switch.
    pub fn toggle_highlight_brackets(&mut self) {
        self.highlight_brackets = !self.highlight_brackets;
    }

    /// Set / clear the optional font-size buffer.
    pub fn set_font_size(&mut self, raw: Option<&str>) {
        self.font_size_raw = raw.map(str::to_owned);
        self.errors.clear();
    }

    /// Set / clear the load-file path.
    pub fn set_load_path(&mut self, raw: Option<&str>) {
        self.load_path = raw.map(str::to_owned);
    }

    /// Set / clear the save-file path.
    pub fn set_save_path(&mut self, raw: Option<&str>) {
        self.save_path = raw.map(str::to_owned);
    }

    /// Validate width / height / optional font size and file paths.
    pub fn validate(&self) -> Vec<FieldError> {
        let mut errors = Vec::new();
        let (width_min, width_max) = match self.unit {
            CodeBoxWidthUnit::Pixels => (CODEBOX_MIN_PIXEL_WIDTH, CODEBOX_MAX_SIDE),
            CodeBoxWidthUnit::Percent => (CODEBOX_MIN_PERCENT_WIDTH, CODEBOX_MAX_PERCENT_WIDTH),
        };
        if parse_int_in_range(&self.width_raw, width_min, width_max).is_err() {
            errors.push(FieldError::new(
                "Width",
                format!(
                    "Width must be between {width_min} and {width_max} ({}).",
                    self.unit.label()
                ),
            ));
        }
        if parse_int_in_range(&self.height_raw, CODEBOX_MIN_HEIGHT, CODEBOX_MAX_SIDE).is_err() {
            errors.push(FieldError::new(
                "Height",
                format!("Height must be between {CODEBOX_MIN_HEIGHT} and {CODEBOX_MAX_SIDE}."),
            ));
        }
        if let Some(font_size) = &self.font_size_raw
            && parse_int_in_range(font_size, CODEBOX_FONT_SIZE_MIN, CODEBOX_FONT_SIZE_MAX).is_err()
        {
            errors.push(FieldError::new(
                "Font Size",
                format!(
                    "Font size must be between {CODEBOX_FONT_SIZE_MIN} and {CODEBOX_FONT_SIZE_MAX}."
                ),
            ));
        }
        if let Some(load) = &self.load_path
            && load.trim().is_empty()
        {
            errors.push(FieldError::new(
                "Load File",
                "Load path cannot be empty; clear it to skip.",
            ));
        }
        if let Some(save) = &self.save_path
            && save.trim().is_empty()
        {
            errors.push(FieldError::new(
                "Save File",
                "Save path cannot be empty; clear it to skip.",
            ));
        }
        errors
    }

    /// Confirm the dialog; a failed validation keeps it open.
    pub fn confirm(&mut self) -> Option<&CodeBoxPropsOutcome> {
        let errors = self.validate();
        if !errors.is_empty() {
            self.errors = errors;
            return None;
        }
        let width = parse_int_in_range(&self.width_raw, CODEBOX_MIN_PIXEL_WIDTH, CODEBOX_MAX_SIDE)
            .ok()? as i32;
        let height =
            parse_int_in_range(&self.height_raw, CODEBOX_MIN_HEIGHT, CODEBOX_MAX_SIDE).ok()? as i32;
        let font_size = self
            .font_size_raw
            .as_deref()
            .and_then(|raw| {
                parse_int_in_range(raw, CODEBOX_FONT_SIZE_MIN, CODEBOX_FONT_SIZE_MAX).ok()
            })
            .map(|value| value as u32);
        let result = CodeBoxPropsResult {
            syntax: self.syntax.trim().to_owned(),
            width,
            height,
            width_in_pixels: self.unit == CodeBoxWidthUnit::Pixels,
            show_line_numbers: self.show_line_numbers,
            highlight_brackets: self.highlight_brackets,
            font_size,
            load_path: self
                .load_path
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
            save_path: self
                .save_path
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
        };
        self.outcome = Some(CodeBoxPropsOutcome::Confirmed(result));
        self.outcome.as_ref()
    }

    /// Dismiss the dialog without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(CodeBoxPropsOutcome::Cancelled);
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<&CodeBoxPropsOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                self.outcome.as_ref()
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => None,
        }
    }
}

/// GPUI projection of [`CodeBoxPropsState`].
pub struct CodeBoxPropsDialog {
    state: CodeBoxPropsState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<OutcomeCallback<CodeBoxPropsOutcome>>,
}

impl CodeBoxPropsDialog {
    /// Construct the view over a state machine.
    pub fn new(state: CodeBoxPropsState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &CodeBoxPropsState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: OutcomeCallback<CodeBoxPropsOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(&mut self, outcome: DialogOutcome) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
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
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.65);
        let unit_label = self.state.unit().label();
        let line_numbers = if self.state.show_line_numbers() {
            "On"
        } else {
            "Off"
        };
        let brackets = if self.state.highlight_brackets() {
            "On"
        } else {
            "Off"
        };
        let font_size = self.state.font_size_raw().unwrap_or("");
        let load_path = self.state.load_path().unwrap_or("");
        let save_path = self.state.save_path().unwrap_or("");
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(labeled_row(
                "Language",
                entry_box(&self.state.syntax, "plain-text", fg, dimmed),
                fg,
            ))
            .child(labeled_row(
                "Width",
                entry_box(&self.state.width_raw, "40..10000", fg, dimmed),
                fg,
            ))
            .child(labeled_row(
                "Height",
                entry_box(&self.state.height_raw, "30..10000", fg, dimmed),
                fg,
            ))
            .child(info_row("Width Unit", unit_label, fg, dimmed))
            .child(info_row("Line Numbers", line_numbers, fg, dimmed))
            .child(info_row("Highlight Brackets", brackets, fg, dimmed))
            .child(labeled_row(
                "Font Size",
                entry_box(font_size, "Optional 8..72", fg, dimmed),
                fg,
            ))
            .child(labeled_row(
                "Load File",
                entry_box(load_path, "Optional path", fg, dimmed),
                fg,
            ))
            .child(labeled_row(
                "Save File",
                entry_box(save_path, "Optional path", fg, dimmed),
                fg,
            ))
            .child(error_line(&self.state.errors))
    }
}

impl Render for CodeBoxPropsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = ok_cancel_spec("CodeBox");
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome);
                if let Some(callback) = &view.on_outcome {
                    callback(view.state.outcome().cloned(), window, cx);
                }
                cx.notify();
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

// ---------------------------------------------------------------------------
// Table property dialog
// ---------------------------------------------------------------------------

/// Lower bound for table rows / columns in the property dialog.
pub const TABLE_MIN_DIM: usize = 1;
/// Upper bound for table rows / columns in the property dialog.
pub const TABLE_MAX_DIM: usize = 1_000;

/// Confirmed table property result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TablePropsResult {
    /// Row count.
    pub rows: usize,
    /// Column count.
    pub cols: usize,
    /// Whether the first row is a header row.
    pub header: bool,
    /// Whether the light table variant is selected.
    pub light_table: bool,
    /// Per-column widths in px; `0` = default width.
    pub col_widths: Vec<i32>,
}

/// Close outcome of the table dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TablePropsOutcome {
    /// Affirmative close carrying the validated result.
    Confirmed(TablePropsResult),
    /// Dismissive close.
    Cancelled,
}

/// Display-free table dialog state machine.
#[derive(Debug, Clone)]
pub struct TablePropsState {
    rows: usize,
    cols: usize,
    header: bool,
    light_table: bool,
    col_widths: Vec<i32>,
    errors: Vec<FieldError>,
    outcome: Option<TablePropsOutcome>,
}

impl TablePropsState {
    /// Build the state from existing table dimensions and column widths.
    pub fn new(
        rows: usize,
        cols: usize,
        header: bool,
        light_table: bool,
        col_widths: Vec<i32>,
    ) -> Self {
        let mut state = Self {
            rows,
            cols,
            header,
            light_table,
            col_widths,
            errors: Vec::new(),
            outcome: None,
        };
        state.sync_widths();
        state
    }

    /// Current row count.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Current column count.
    #[must_use]
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Header row switch.
    #[must_use]
    pub fn header(&self) -> bool {
        self.header
    }

    /// Light table variant switch.
    #[must_use]
    pub fn light_table(&self) -> bool {
        self.light_table
    }

    /// Per-column widths.
    #[must_use]
    pub fn col_widths(&self) -> &[i32] {
        &self.col_widths
    }

    /// Recorded validation errors.
    #[must_use]
    pub fn errors(&self) -> &[FieldError] {
        &self.errors
    }

    /// Recorded close outcome, if closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&TablePropsOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Keep the width vector aligned with the column count: missing entries
    /// pad with `0` (default width), surplus entries are dropped.
    fn sync_widths(&mut self) {
        self.col_widths.resize(self.cols, 0);
    }

    /// Set the row count (validated on confirm).
    pub fn set_rows(&mut self, rows: usize) {
        self.rows = rows;
        self.errors.clear();
    }

    /// Set the column count and realign the width vector.
    pub fn set_cols(&mut self, cols: usize) {
        self.cols = cols;
        self.sync_widths();
        self.errors.clear();
    }

    /// Toggle the header row switch.
    pub fn toggle_header(&mut self) {
        self.header = !self.header;
    }

    /// Toggle the light table variant switch.
    pub fn toggle_light_table(&mut self) {
        self.light_table = !self.light_table;
    }

    /// Set one column width; out-of-range column indices are ignored.
    pub fn set_col_width(&mut self, index: usize, width: i32) {
        if index < self.col_widths.len() {
            self.col_widths[index] = width;
        }
    }

    /// Validate dimensions and column widths.
    pub fn validate(&self) -> Vec<FieldError> {
        let mut errors = Vec::new();
        if !(TABLE_MIN_DIM..=TABLE_MAX_DIM).contains(&self.rows) {
            errors.push(FieldError::new(
                "Rows",
                format!("Rows must be between {TABLE_MIN_DIM} and {TABLE_MAX_DIM}."),
            ));
        }
        if !(TABLE_MIN_DIM..=TABLE_MAX_DIM).contains(&self.cols) {
            errors.push(FieldError::new(
                "Columns",
                format!("Columns must be between {TABLE_MIN_DIM} and {TABLE_MAX_DIM}."),
            ));
        }
        if self.col_widths.len() != self.cols {
            errors.push(FieldError::new(
                "Column Widths",
                "Column widths must match the column count.",
            ));
        }
        if self.col_widths.iter().any(|width| *width < 0) {
            errors.push(FieldError::new(
                "Column Widths",
                "Column widths cannot be negative.",
            ));
        }
        errors
    }

    /// Confirm the dialog; a failed validation keeps it open.
    pub fn confirm(&mut self) -> Option<&TablePropsOutcome> {
        let errors = self.validate();
        if !errors.is_empty() {
            self.errors = errors;
            return None;
        }
        let result = TablePropsResult {
            rows: self.rows,
            cols: self.cols,
            header: self.header,
            light_table: self.light_table,
            col_widths: self.col_widths.clone(),
        };
        self.outcome = Some(TablePropsOutcome::Confirmed(result));
        self.outcome.as_ref()
    }

    /// Dismiss the dialog without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(TablePropsOutcome::Cancelled);
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<&TablePropsOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                self.outcome.as_ref()
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => None,
        }
    }
}

/// GPUI projection of [`TablePropsState`].
pub struct TablePropsDialog {
    state: TablePropsState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<OutcomeCallback<TablePropsOutcome>>,
}

impl TablePropsDialog {
    /// Construct the view over a state machine.
    pub fn new(state: TablePropsState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &TablePropsState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: OutcomeCallback<TablePropsOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(&mut self, outcome: DialogOutcome) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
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
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.65);
        let header_label = if self.state.header() { "On" } else { "Off" };
        let light_label = if self.state.light_table() {
            "Light"
        } else {
            "Heavy"
        };
        let widths = self
            .state
            .col_widths()
            .iter()
            .map(|width| width.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let widths_label = if widths.is_empty() {
            "—".to_owned()
        } else {
            widths
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(info_row("Rows", &self.state.rows().to_string(), fg, dimmed))
            .child(info_row(
                "Columns",
                &self.state.cols().to_string(),
                fg,
                dimmed,
            ))
            .child(info_row("Header Row", header_label, fg, dimmed))
            .child(info_row("Table Type", light_label, fg, dimmed))
            .child(info_row("Column Widths", &widths_label, fg, dimmed))
            .child(error_line(&self.state.errors))
    }
}

impl Render for TablePropsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = ok_cancel_spec("Table");
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome);
                if let Some(callback) = &view.on_outcome {
                    callback(view.state.outcome().cloned(), window, cx);
                }
                cx.notify();
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}
