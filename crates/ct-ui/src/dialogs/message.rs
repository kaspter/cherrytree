//! Message / confirmation dialog: state machine + GPUI view.
//!
//! Mirrors the upstream `CtDialogs::question_dialog` / `message_dialog`
//! widgets (`ct_dialogs_msgbox.cc`): a level icon, the message text and a
//! button set per [`MessageKind`]. The state machine is display-free and can
//! be driven headless; [`MessageDialog`] is the GPUI projection mounted by
//! the shell (T11.7).
//!
//! Button sets and defaults follow the upstream conventions:
//!
//! * `Question` — `Yes` / `No`, default `Yes`;
//! * `Info` / `Warning` / `Error` — `OK`, default `OK`.
//!
//! `Escape` cancels when a `Cancel` button is present; otherwise it closes
//! through the shell as cancelled without accepting the default.

use std::sync::Arc;

use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Rgba,
    Styled, Window, div, px,
};

use crate::dialogs::frame::{
    DialogButton, DialogButtonRole, DialogFrameShell, DialogFrameSpec, DialogKey, DialogOutcome,
    FrameAction, FrameOutcomeCallback, classify_frame_key,
};
use crate::i18n::I18n;
use crate::theme::{Color, ShellColors};

/// Message box severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// Yes / No confirmation question.
    Question,
    /// Neutral information notice.
    Info,
    /// Recoverable warning.
    Warning,
    /// Blocking error.
    Error,
}

/// Button offered by a message dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageButton {
    /// Affirmative "OK".
    Ok,
    /// Affirmative "Yes".
    Yes,
    /// Rejecting "No".
    No,
    /// Dismissive "Cancel".
    Cancel,
}

impl MessageButton {
    /// Upstream-facing button label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Yes => "Yes",
            Self::No => "No",
            Self::Cancel => "Cancel",
        }
    }

    /// Role used for frame button emphasis and outcome mapping.
    #[must_use]
    pub fn role(self) -> DialogButtonRole {
        match self {
            Self::Ok | Self::Yes => DialogButtonRole::Positive,
            Self::No | Self::Cancel => DialogButtonRole::Negative,
        }
    }

    /// Whether this button counts as accepting the message.
    #[must_use]
    pub fn is_confirmed(self) -> bool {
        matches!(self, Self::Ok | Self::Yes)
    }

    /// Resolve a button from its label; `None` for an unknown label.
    #[must_use]
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "OK" => Some(Self::Ok),
            "Yes" => Some(Self::Yes),
            "No" => Some(Self::No),
            "Cancel" => Some(Self::Cancel),
            _ => None,
        }
    }
}

/// Recorded close result: which button was pressed and whether it accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageOutcome {
    /// Pressed button.
    pub button: MessageButton,
    /// Convenience mirror of [`MessageButton::is_confirmed`].
    pub confirmed: bool,
}

/// Message dialog state machine: level, text, button set, default button and
/// the recorded outcome. No GPUI type is held here.
#[derive(Debug, Clone)]
pub struct MessageState {
    kind: MessageKind,
    title: String,
    body: String,
    buttons: Vec<MessageButton>,
    default: MessageButton,
    outcome: Option<MessageOutcome>,
}

impl MessageState {
    /// Build a dialog from an explicit button set and default button.
    pub fn new(
        kind: MessageKind,
        title: impl Into<String>,
        body: impl Into<String>,
        buttons: Vec<MessageButton>,
        default: MessageButton,
    ) -> Self {
        Self {
            kind,
            title: title.into(),
            body: body.into(),
            buttons,
            default,
            outcome: None,
        }
    }

    /// `Question` dialog: `Yes` / `No`, default `Yes`.
    pub fn question(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self::new(
            MessageKind::Question,
            title,
            body,
            vec![MessageButton::Yes, MessageButton::No],
            MessageButton::Yes,
        )
    }

    /// `Info` dialog: `OK`, default `OK`.
    pub fn info(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self::new(
            MessageKind::Info,
            title,
            body,
            vec![MessageButton::Ok],
            MessageButton::Ok,
        )
    }

    /// `Warning` dialog: `OK`, default `OK`.
    pub fn warning(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self::new(
            MessageKind::Warning,
            title,
            body,
            vec![MessageButton::Ok],
            MessageButton::Ok,
        )
    }

    /// `Error` dialog: `OK`, default `OK`.
    pub fn error(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self::new(
            MessageKind::Error,
            title,
            body,
            vec![MessageButton::Ok],
            MessageButton::Ok,
        )
    }

    /// Severity level.
    #[must_use]
    pub fn kind(&self) -> MessageKind {
        self.kind
    }

    /// Title shown in the frame title bar.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Message text shown in the body.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// Offered buttons, left to right.
    #[must_use]
    pub fn buttons(&self) -> &[MessageButton] {
        &self.buttons
    }

    /// Default (`Enter`) button.
    #[must_use]
    pub fn default_button(&self) -> MessageButton {
        self.default
    }

    /// Recorded outcome, if the dialog was closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&MessageOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog was closed through an affirmative button.
    #[must_use]
    pub fn is_confirmed(&self) -> bool {
        self.outcome
            .as_ref()
            .map(|outcome| outcome.confirmed)
            .unwrap_or(false)
    }

    /// Whether the dialog was closed through a rejecting / cancelling button.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.outcome
            .as_ref()
            .map(|outcome| !outcome.confirmed)
            .unwrap_or(false)
    }

    /// Decide on a button. The button must be part of the offered set; an
    /// unknown button leaves the state untouched and returns `None`.
    pub fn decide(&mut self, button: MessageButton) -> Option<&MessageOutcome> {
        if !self.buttons.contains(&button) {
            return None;
        }
        let outcome = MessageOutcome {
            button,
            confirmed: button.is_confirmed(),
        };
        self.outcome = Some(outcome);
        self.outcome.as_ref()
    }

    /// Route a frame keystroke: `Enter` decides the default button, `Escape`
    /// cancels when a `Cancel` button is offered.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<&MessageOutcome> {
        match classify_frame_key(key) {
            FrameAction::Confirm => self.decide(self.default),
            FrameAction::Cancel => {
                if self.buttons.contains(&MessageButton::Cancel) {
                    self.decide(MessageButton::Cancel)
                } else {
                    None
                }
            }
            FrameAction::FocusNext | FrameAction::FocusPrev | FrameAction::None => None,
        }
    }
}

fn level_color(kind: MessageKind) -> Color {
    match kind {
        MessageKind::Question => Color {
            r: 0x2b,
            g: 0x6c,
            b: 0xb8,
        },
        MessageKind::Info => Color {
            r: 0x2e,
            g: 0x7d,
            b: 0x32,
        },
        MessageKind::Warning => Color {
            r: 0xc8,
            g: 0x7a,
            b: 0x00,
        },
        MessageKind::Error => Color {
            r: 0xc6,
            g: 0x28,
            b: 0x28,
        },
    }
}

fn level_glyph(kind: MessageKind) -> &'static str {
    match kind {
        MessageKind::Question => "?",
        MessageKind::Info => "i",
        MessageKind::Warning => "!",
        MessageKind::Error => "×",
    }
}

fn rgba(color: Color, alpha: f32) -> Rgba {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: alpha,
    }
}

const ICON_SIZE: f32 = 44.0;

/// GPUI projection of [`MessageState`].
pub struct MessageDialog {
    state: MessageState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<FrameOutcomeCallback>,
}

impl MessageDialog {
    /// Construct the view over a state machine, theme colors and catalog.
    pub fn new(state: MessageState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine (tests / shell inspection).
    #[must_use]
    pub fn state(&self) -> &MessageState {
        &self.state
    }

    /// Attach the outcome callback invoked after the state machine decides.
    pub fn set_on_outcome(&mut self, callback: FrameOutcomeCallback) {
        self.on_outcome = Some(callback);
    }

    fn frame_spec(&self) -> DialogFrameSpec {
        let buttons = self
            .state
            .buttons()
            .iter()
            .map(|button| {
                DialogButton::new(button.label(), button.role())
                    .with_default(*button == self.state.default_button())
            })
            .collect();
        let mut spec = DialogFrameSpec::new(self.state.title());
        spec.buttons = buttons;
        spec.default_button = self
            .state
            .buttons()
            .iter()
            .position(|button| *button == self.state.default_button());
        spec
    }

    fn decide_outcome(&mut self, outcome: DialogOutcome) {
        let button = match outcome {
            DialogOutcome::Confirmed => Some(self.state.default_button()),
            DialogOutcome::Cancelled => self
                .state
                .buttons()
                .iter()
                .copied()
                .find(|button| *button == MessageButton::Cancel)
                .or_else(|| {
                    self.state
                        .buttons()
                        .iter()
                        .copied()
                        .find(|button| button.role() == DialogButtonRole::Negative)
                })
                .or(Some(self.state.default_button())),
            DialogOutcome::Custom(label) => MessageButton::from_label(&label),
        };
        if let Some(button) = button {
            self.state.decide(button);
        }
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.decide_outcome(outcome);
        if let Some(callback) = &self.on_outcome {
            let resolved = self
                .state
                .outcome()
                .map(|value| {
                    if value.confirmed {
                        DialogOutcome::Confirmed
                    } else {
                        DialogOutcome::Cancelled
                    }
                })
                .unwrap_or(DialogOutcome::Cancelled);
            callback(resolved, _window, cx);
        }
        cx.notify();
    }

    /// Public root key forward entry (shell forwards keystrokes while open).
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
            let resolved = self
                .state
                .outcome()
                .map(|value| {
                    if value.confirmed {
                        DialogOutcome::Confirmed
                    } else {
                        DialogOutcome::Cancelled
                    }
                })
                .unwrap_or(DialogOutcome::Cancelled);
            callback(resolved, window, cx);
        }
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.65);
        let icon_color = level_color(self.state.kind());
        let glyph = level_glyph(self.state.kind());

        let swatch = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .w(px(ICON_SIZE))
            .h(px(ICON_SIZE))
            .bg(rgba(icon_color, 0.16))
            .child(div().child(glyph).text_color(rgba(icon_color, 1.0)));

        let title = self.i18n.tr(self.state.title());
        let body = self.i18n.tr(self.state.body());
        let text = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(div().child(title).text_color(fg))
            .child(div().child(body).text_color(dimmed));

        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .child(swatch)
            .child(text)
    }
}

impl Render for MessageDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = self.frame_spec();
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx)
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}
