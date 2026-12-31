//! Input dialogs: text entry, item chooser, color picker, date picker.
//!
//! Each state machine here is display-free and headless-testable:
//!
//! * [`TextEntryState`] — single / multi-line text with an optional validator;
//!   a failed validation keeps the dialog open and records the error message.
//! * [`ChooseItemState`] — filterable item list with bounded up/down
//!   selection; an empty list never panics.
//! * [`ColorPickState`] — hex entry with palette shortcuts; the hex value is
//!   parsed on confirm and rejected when invalid.
//! * [`DateSelectState`] — year / month / day with leap-year aware validation
//!   and quick-day shortcuts.
//!
//! The matching `*View` types are the GPUI projections mounted by the shell
//! (T11.7). Views forward root key events to their state machine; the state
//! machines never touch a window or entity.

use std::sync::Arc;

use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Rgba,
    Styled, Window, div, px,
};

use crate::dialogs::frame::{
    DialogButton, DialogButtonRole, DialogFrameShell, DialogFrameSpec, DialogKey, DialogOutcome,
    FrameAction, classify_frame_key,
};
use crate::i18n::I18n;
use crate::theme::{Color, ShellColors};

/// Shared close result for the input dialogs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryOutcome {
    /// Affirmative close carrying the confirmed value.
    Confirmed(String),
    /// Dismissive close (Cancel / Escape).
    Cancelled,
}

/// Outcome callback for input views: `None` while the dialog stays open.
pub type InputOutcomeCallback = Arc<dyn Fn(Option<EntryOutcome>, &mut Window) + 'static>;

fn rgba(color: Color, alpha: f32) -> Rgba {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: alpha,
    }
}

fn input_frame_spec(title: &str) -> DialogFrameSpec {
    let mut spec = DialogFrameSpec::new(title);
    spec.buttons = vec![
        DialogButton::new("OK", DialogButtonRole::Positive).with_default(true),
        DialogButton::new("Cancel", DialogButtonRole::Negative),
    ];
    spec.default_button = Some(0);
    spec
}

// ---------------------------------------------------------------------------
// Text entry
// ---------------------------------------------------------------------------

/// Validator injected into a text entry: `Ok(())` accepts, `Err(message)`
/// rejects with the shown error text.
pub type TextValidator = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

/// Single / multi-line text entry state machine.
#[derive(Clone)]
pub struct TextEntryState {
    value: String,
    multiline: bool,
    validator: Option<TextValidator>,
    error: Option<String>,
    outcome: Option<EntryOutcome>,
}

impl std::fmt::Debug for TextEntryState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextEntryState")
            .field("value", &self.value)
            .field("multiline", &self.multiline)
            .field("has_validator", &self.validator.is_some())
            .field("error", &self.error)
            .field("outcome", &self.outcome)
            .finish()
    }
}

impl TextEntryState {
    /// Build an entry from the initial text, the multi-line flag and an
    /// optional validator.
    pub fn new(initial: &str, multiline: bool, validator: Option<TextValidator>) -> Self {
        Self {
            value: initial.to_owned(),
            multiline,
            validator,
            error: None,
            outcome: None,
        }
    }

    /// Current text.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Whether the entry accepts multiple lines.
    #[must_use]
    pub fn multiline(&self) -> bool {
        self.multiline
    }

    /// Recorded validation error, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Recorded close result, if the dialog was closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&EntryOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Replace the whole text (e.g. programmatic set).
    pub fn set_value(&mut self, raw: &str) {
        self.value = raw.to_owned();
        self.error = None;
    }

    /// Append one typed character.
    pub fn push_char(&mut self, ch: char) {
        self.value.push(ch);
    }

    /// Remove the last character, if any.
    pub fn backspace(&mut self) {
        self.value.pop();
    }

    /// Run the validator over the current text.
    pub fn validate(&self) -> Result<(), String> {
        match &self.validator {
            Some(validator) => validator(&self.value),
            None => Ok(()),
        }
    }

    /// Confirm the entry. A failed validation keeps the dialog open, records
    /// the error and returns `None`.
    pub fn confirm(&mut self) -> Option<EntryOutcome> {
        match self.validate() {
            Ok(()) => {
                let outcome = EntryOutcome::Confirmed(self.value.clone());
                self.outcome = Some(outcome.clone());
                Some(outcome)
            }
            Err(message) => {
                self.error = Some(message);
                None
            }
        }
    }

    /// Dismiss the entry without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(EntryOutcome::Cancelled);
    }

    /// Route a frame keystroke. `Enter` confirms in single-line mode and
    /// inserts a newline in multi-line mode; `Escape` cancels.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<EntryOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                Some(EntryOutcome::Cancelled)
            }
            FrameAction::Confirm => {
                if self.multiline {
                    self.push_char('\n');
                    None
                } else {
                    self.confirm()
                }
            }
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "backspace" | "delete" => {
                    self.backspace();
                    None
                }
                _ => {
                    if let Some(ch) = key.key_char {
                        self.push_char(ch);
                    }
                    None
                }
            },
        }
    }
}

/// GPUI projection of [`TextEntryState`].
pub struct TextEntryView {
    state: TextEntryState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<InputOutcomeCallback>,
}

impl TextEntryView {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: TextEntryState,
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
    pub fn state(&self) -> &TextEntryState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: InputOutcomeCallback) {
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
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
        self.fire_callback(window);
        cx.notify();
    }

    fn fire_callback(&self, window: &mut Window) {
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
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
        self.fire_callback(window);
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let error = self.state.error().unwrap_or_default();
        let value = self.state.value();
        let shown = if value.is_empty() {
            self.i18n.tr("Enter text…")
        } else {
            value.to_owned()
        };
        let entry = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .px(px(8.0))
            .py(px(6.0))
            .border_1()
            .border_color(rgba(self.colors.foreground, 0.25))
            .child(
                div()
                    .child(shown)
                    .text_color(if value.is_empty() { dimmed } else { fg }),
            );
        let error_line = if error.is_empty() {
            div()
        } else {
            div()
                .child(error.to_owned())
                .text_color(rgba(self.colors.foreground, 0.85))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(entry)
            .child(error_line)
    }
}

impl Render for TextEntryView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut shell = DialogFrameShell::new(
            input_frame_spec(&self.title),
            self.colors,
            self.i18n.clone(),
        );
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
// Item chooser
// ---------------------------------------------------------------------------

/// A selectable chooser entry: visible label plus the carried value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChooseItemEntry {
    /// Visible row label.
    pub label: String,
    /// Value returned on confirm.
    pub value: String,
}

impl ChooseItemEntry {
    /// Build a chooser entry.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// Filterable item list state machine with bounded selection.
#[derive(Debug, Clone)]
pub struct ChooseItemState {
    entries: Vec<ChooseItemEntry>,
    filter: String,
    selected: usize,
    outcome: Option<EntryOutcome>,
}

impl ChooseItemState {
    /// Build the chooser from its full entry list.
    pub fn new(entries: Vec<ChooseItemEntry>) -> Self {
        Self {
            entries,
            filter: String::new(),
            selected: 0,
            outcome: None,
        }
    }

    /// Filter text currently applied.
    #[must_use]
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Entries matching the current filter (case-insensitive substring).
    #[must_use]
    pub fn filtered(&self) -> Vec<&ChooseItemEntry> {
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

    /// Move the selection up, staying at the first row when already there.
    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    /// Move the selection down, staying at the last row when already there.
    pub fn move_down(&mut self) {
        let len = self.filtered().len();
        if self.selected + 1 < len {
            self.selected += 1;
        }
    }

    /// Currently selected filtered entry, if any.
    #[must_use]
    pub fn selected(&self) -> Option<&ChooseItemEntry> {
        self.filtered().get(self.selected).copied()
    }

    /// Confirm the selected entry; `None` when the list is empty.
    pub fn confirm(&mut self) -> Option<EntryOutcome> {
        match self.selected() {
            Some(entry) => {
                let outcome = EntryOutcome::Confirmed(entry.value.clone());
                self.outcome = Some(outcome.clone());
                Some(outcome)
            }
            None => None,
        }
    }

    /// Dismiss without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(EntryOutcome::Cancelled);
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<&EntryOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Route a frame keystroke: `Up` / `Down` move, `Enter` confirms,
    /// `Escape` cancels, other printable keys refine the filter.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<EntryOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                Some(EntryOutcome::Cancelled)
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

/// GPUI projection of [`ChooseItemState`].
pub struct ChooseItemView {
    state: ChooseItemState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<InputOutcomeCallback>,
}

impl ChooseItemView {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: ChooseItemState,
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
    pub fn state(&self) -> &ChooseItemState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: InputOutcomeCallback) {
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

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let selected = self.state.selected().map(|entry| entry.value.clone());

        let filter = self.state.filter();
        let filter_text = if filter.is_empty() {
            self.i18n.tr("Filter items…")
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
            .border_color(rgba(self.colors.foreground, 0.25))
            .child(div().child(filter_text).text_color(if filter.is_empty() {
                dimmed
            } else {
                fg
            }));

        let mut rows = Vec::new();
        for entry in self.state.filtered() {
            let is_selected = selected.as_deref() == Some(entry.value.as_str());
            let mut row = div()
                .flex()
                .flex_row()
                .items_center()
                .px(px(8.0))
                .py(px(5.0))
                .text_color(fg)
                .child(div().child(entry.label.clone()));
            if is_selected {
                row = row.bg(rgba(self.colors.foreground, 0.12));
            }
            rows.push(row);
        }
        if rows.is_empty() {
            rows.push(
                div().px(px(8.0)).py(px(5.0)).child(
                    div()
                        .child(self.i18n.tr("No items match."))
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

impl Render for ChooseItemView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut shell = DialogFrameShell::new(
            input_frame_spec(&self.title),
            self.colors,
            self.i18n.clone(),
        );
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
// Color picker
// ---------------------------------------------------------------------------

/// Default palette offered when no custom palette is supplied.
fn default_palette() -> Vec<Color> {
    vec![
        Color {
            r: 0x00,
            g: 0x00,
            b: 0x00,
        },
        Color {
            r: 0xff,
            g: 0xff,
            b: 0xff,
        },
        Color {
            r: 0xc6,
            g: 0x28,
            b: 0x28,
        },
        Color {
            r: 0xc8,
            g: 0x7a,
            b: 0x00,
        },
        Color {
            r: 0x2e,
            g: 0x7d,
            b: 0x32,
        },
        Color {
            r: 0x2b,
            g: 0x6c,
            b: 0xb8,
        },
        Color {
            r: 0x6a,
            g: 0x1b,
            b: 0x9a,
        },
        Color {
            r: 0x75,
            g: 0x75,
            b: 0x75,
        },
    ]
}

/// Hex color entry plus palette shortcuts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorPickState {
    hex: String,
    palette: Vec<Color>,
    selected: Option<Color>,
    error: Option<String>,
    outcome: Option<EntryOutcome>,
}

impl ColorPickState {
    /// Build the picker from an initial color and the default palette.
    pub fn new(initial: Color) -> Self {
        Self::with_palette(initial, default_palette())
    }

    /// Build the picker with an explicit palette.
    pub fn with_palette(initial: Color, palette: Vec<Color>) -> Self {
        Self {
            hex: initial.to_hex(),
            palette,
            selected: Some(initial),
            error: None,
            outcome: None,
        }
    }

    /// Current hex text.
    #[must_use]
    pub fn hex(&self) -> &str {
        &self.hex
    }

    /// Palette entries.
    #[must_use]
    pub fn palette(&self) -> &[Color] {
        &self.palette
    }

    /// Currently selected color, if the hex parses.
    #[must_use]
    pub fn selected(&self) -> Option<Color> {
        self.selected
    }

    /// Parsed preview of the current hex text.
    #[must_use]
    pub fn preview(&self) -> Option<Color> {
        Color::parse(&self.hex)
    }

    /// Recorded validation error, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<&EntryOutcome> {
        self.outcome.as_ref()
    }

    /// Replace the hex text; the preview is re-parsed on confirm.
    pub fn set_hex(&mut self, raw: &str) {
        self.hex = raw.to_owned();
        self.error = None;
    }

    /// Pick a palette color by index; `None` for an out-of-range index.
    pub fn choose_palette(&mut self, index: usize) -> Option<Color> {
        let color = self.palette.get(index).copied();
        if let Some(color) = color {
            self.hex = color.to_hex();
            self.selected = Some(color);
            self.error = None;
        }
        color
    }

    /// Confirm the current hex; invalid input keeps the dialog open and
    /// records the error.
    pub fn confirm(&mut self) -> Option<EntryOutcome> {
        match self.preview() {
            Some(color) => {
                self.selected = Some(color);
                let outcome = EntryOutcome::Confirmed(color.to_hex());
                self.outcome = Some(outcome.clone());
                Some(outcome)
            }
            None => {
                self.error = Some("Invalid color hex value.".to_owned());
                None
            }
        }
    }

    /// Dismiss without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(EntryOutcome::Cancelled);
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels, other
    /// printable keys edit the hex text.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<EntryOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                Some(EntryOutcome::Cancelled)
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "backspace" | "delete" => {
                    self.hex.pop();
                    None
                }
                _ => {
                    if let Some(ch) = key.key_char {
                        self.hex.push(ch);
                    }
                    None
                }
            },
        }
    }
}

/// GPUI projection of [`ColorPickState`].
pub struct ColorPickView {
    state: ColorPickState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<InputOutcomeCallback>,
}

impl ColorPickView {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: ColorPickState,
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
    pub fn state(&self) -> &ColorPickState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: InputOutcomeCallback) {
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

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let preview = self.state.preview().unwrap_or(Color { r: 0, g: 0, b: 0 });
        let error = self.state.error().unwrap_or_default();

        let hex_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .w(px(44.0))
                    .h(px(28.0))
                    .bg(rgba(preview, 1.0))
                    .border_1()
                    .border_color(rgba(self.colors.foreground, 0.25)),
            )
            .child(
                div()
                    .px(px(8.0))
                    .py(px(6.0))
                    .border_1()
                    .border_color(rgba(self.colors.foreground, 0.25))
                    .child(div().child(self.state.hex().to_owned()).text_color(fg)),
            );

        let mut swatches = Vec::new();
        for color in self.state.palette() {
            swatches.push(
                div()
                    .w(px(24.0))
                    .h(px(24.0))
                    .bg(rgba(*color, 1.0))
                    .border_1()
                    .border_color(rgba(self.colors.foreground, 0.25)),
            );
        }
        let palette_row = div().flex().flex_row().gap(px(6.0)).children(swatches);
        let error_line = if error.is_empty() {
            div()
        } else {
            div().child(error.to_owned()).text_color(dimmed)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(hex_row)
            .child(palette_row)
            .child(error_line)
    }
}

impl Render for ColorPickView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut shell = DialogFrameShell::new(
            input_frame_spec(&self.title),
            self.colors,
            self.i18n.clone(),
        );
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
// Date picker
// ---------------------------------------------------------------------------

/// Quick-day shortcut resolved against an injected "today" date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateQuick {
    /// Today.
    Today,
    /// Yesterday.
    Yesterday,
    /// Tomorrow.
    Tomorrow,
}

/// Calendar date carried by the date picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateValue {
    /// Gregorian year.
    pub year: i32,
    /// Month, 1–12.
    pub month: u8,
    /// Day, 1..=days in month.
    pub day: u8,
}

impl DateValue {
    /// Build a date value without validation.
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// Whether the year is a Gregorian leap year.
    #[must_use]
    pub fn is_leap(year: i32) -> bool {
        (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
    }

    /// Days in the given month; `None` for an out-of-range month.
    #[must_use]
    pub fn days_in_month(year: i32, month: u8) -> Option<u8> {
        if !(1..=12).contains(&month) {
            return None;
        }
        let feb = if Self::is_leap(year) { 29 } else { 28 };
        let days = match month {
            1 => 31,
            2 => feb,
            3 => 31,
            4 => 30,
            5 => 31,
            6 => 30,
            7 => 31,
            8 => 31,
            9 => 30,
            10 => 31,
            11 => 30,
            12 => 31,
            _ => return None,
        };
        Some(days)
    }

    /// Advance one day forward, rolling month and year over.
    fn next_day(mut self) -> Self {
        let limit = Self::days_in_month(self.year, self.month).unwrap_or(28);
        self.day += 1;
        if self.day > limit {
            self.day = 1;
            self.month += 1;
            if self.month > 12 {
                self.month = 1;
                self.year += 1;
            }
        }
        self
    }

    /// Step one day back, rolling month and year over.
    fn prev_day(mut self) -> Self {
        self.day -= 1;
        if self.day < 1 {
            self.month -= 1;
            if self.month < 1 {
                self.month = 12;
                self.year -= 1;
            }
            self.day = Self::days_in_month(self.year, self.month).unwrap_or(28);
        }
        self
    }

    /// Add a signed number of days to the date.
    #[must_use]
    pub fn add_days(self, days: i32) -> Self {
        let mut date = self;
        let remaining = days.unsigned_abs();
        if days >= 0 {
            for _ in 0..remaining {
                date = date.next_day();
            }
        } else {
            for _ in 0..remaining {
                date = date.prev_day();
            }
        }
        date
    }
}

/// Year / month / day state machine with leap-year aware validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateSelectState {
    date: DateValue,
    error: Option<String>,
    outcome: Option<EntryOutcome>,
}

impl DateSelectState {
    /// Build the picker from an initial date.
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        Self {
            date: DateValue::new(year, month, day),
            error: None,
            outcome: None,
        }
    }

    /// Current date value.
    #[must_use]
    pub fn date(&self) -> DateValue {
        self.date
    }

    /// Recorded validation error, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<&EntryOutcome> {
        self.outcome.as_ref()
    }

    /// Validate month range and day range against the month's real length.
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=12).contains(&self.date.month) {
            return Err("Month must be between 1 and 12.".to_owned());
        }
        let limit = DateValue::days_in_month(self.date.year, self.date.month)
            .ok_or_else(|| "Invalid month.".to_owned())?;
        if self.date.day < 1 || self.date.day > limit {
            return Err(format!(
                "Day {} is not valid for {}/{} (1–{}).",
                self.date.day, self.date.month, self.date.year, limit
            ));
        }
        Ok(())
    }

    /// Replace the date fields; validation runs on confirm.
    pub fn set_date(&mut self, year: i32, month: u8, day: u8) {
        self.date = DateValue::new(year, month, day);
        self.error = None;
    }

    /// Resolve a quick-day shortcut against the injected today date.
    pub fn apply_quick(&mut self, quick: DateQuick, today: DateValue) {
        let offset = match quick {
            DateQuick::Today => 0,
            DateQuick::Yesterday => -1,
            DateQuick::Tomorrow => 1,
        };
        self.date = today.add_days(offset);
        self.error = None;
    }

    /// Confirm the date; an invalid date keeps the dialog open with an error.
    pub fn confirm(&mut self) -> Option<EntryOutcome> {
        match self.validate() {
            Ok(()) => {
                let outcome = EntryOutcome::Confirmed(format!(
                    "{:04}-{:02}-{:02}",
                    self.date.year, self.date.month, self.date.day
                ));
                self.outcome = Some(outcome.clone());
                Some(outcome)
            }
            Err(message) => {
                self.error = Some(message);
                None
            }
        }
    }

    /// Dismiss without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(EntryOutcome::Cancelled);
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<EntryOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                Some(EntryOutcome::Cancelled)
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev | FrameAction::None => None,
        }
    }
}

/// GPUI projection of [`DateSelectState`].
pub struct DateSelectView {
    state: DateSelectState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<InputOutcomeCallback>,
}

impl DateSelectView {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: DateSelectState,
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
    pub fn state(&self) -> &DateSelectState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: InputOutcomeCallback) {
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

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let date = self.state.date();
        let error = self.state.error().unwrap_or_default();
        let text = format!("{:04}-{:02}-{:02}", date.year, date.month, date.day);
        let fields = div().flex().flex_row().items_center().gap(px(8.0)).child(
            div()
                .px(px(8.0))
                .py(px(6.0))
                .border_1()
                .border_color(rgba(self.colors.foreground, 0.25))
                .child(div().child(text).text_color(fg)),
        );
        let quick = div()
            .flex()
            .flex_row()
            .gap(px(6.0))
            .child(div().child(self.i18n.tr("Today")).text_color(dimmed))
            .child(div().child(self.i18n.tr("Yesterday")).text_color(dimmed))
            .child(div().child(self.i18n.tr("Tomorrow")).text_color(dimmed));
        let error_line = if error.is_empty() {
            div()
        } else {
            div().child(error.to_owned()).text_color(dimmed)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(fields)
            .child(quick)
            .child(error_line)
    }
}

impl Render for DateSelectView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut shell = DialogFrameShell::new(
            input_frame_spec(&self.title),
            self.colors,
            self.i18n.clone(),
        );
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
