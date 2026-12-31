//! Preferences dialog (T11.3): display-free state + GPUI view over the
//! existing `prefs` pure-logic layer.
//!
//! The dialog mirrors the upstream `CtPrefDlg` notebook: 12 static pages,
//! controls generated from the `prefs::registry` descriptors, dirty
//! tracking, OK / Apply / Cancel, restart-reason accumulation, a special
//! character set selector and preference import / export entry states.
//!
//! Layering follows the T11.2 dialog precedent:
//!
//! * [`PrefsDialogState`] / [`PrefTransferState`] are display-free state
//!   machines. They never hold a GPUI window, entity or context; validation,
//!   dirty marks and restart bits are delegated to [`PrefController`].
//! * [`PrefsDialog`] / [`PrefTransferView`] are the GPUI projections mounted
//!   behind the `Render` implementations. Real-window mounting, focus
//!   ownership and 1280×800 screenshots are collected by T11.7.
//!
//! Boundaries: this module only reads the `prefs` layer; persistence, the
//! immediate-effect broadcast and the real file system access for import /
//! export are handed to T11.7 through the outcome types below. No `unsafe`,
//! no new third-party dependency.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{
    Context, Div, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    Rgba, Styled, Window, div, px,
};

use crate::click_id::clickable;
use crate::dialogs::frame::{
    DialogButton, DialogButtonRole, DialogFrameShell, DialogFrameSpec, DialogKey, DialogOutcome,
    FocusCycle, FrameAction, FrameOutcomeCallback, classify_frame_key,
};
use crate::dialogs::input::{EntryOutcome, TextEntryState, TextValidator};
use crate::dialogs::message::{MessageButton, MessageState};
use crate::i18n::I18n;
use crate::prefs::{
    PAGES, PrefController, PrefError, PrefItem, PrefKind, PrefModel, PrefPage, PrefValue,
    RestartFlags,
};
use crate::theme::{Color, ShellColors};
use ct_storage::config::ConfigFile;

/// Width of the preferences panel; stays well inside the 1280×800 window.
const PREFS_DIALOG_WIDTH: f32 = 760.0;
/// Panel maximum height; the control area clips past this limit.
const PREFS_DIALOG_MAX_HEIGHT: f32 = 600.0;

// ---------------------------------------------------------------------------
// Outcomes
// ---------------------------------------------------------------------------

/// Close result of the preferences dialog.
///
/// The adapter (T11.7) persists [`ConfigFile`] to disk, broadcasts immediate
/// effects to the current window and decides whether to show the restart
/// prompt from [`PrefsOutcome::Applied::restart_flags`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrefsOutcome {
    /// Changes accepted: working copy carrying the dirty delta plus the
    /// accumulated restart-reason mask.
    Applied {
        /// Working config copy; persist via `ConfigFile::save_atomic`.
        config: ConfigFile,
        /// Restart-reason bits accumulated from restart-class items.
        restart_flags: RestartFlags,
    },
    /// Dialog dismissed without persisting anything.
    Cancelled,
}

/// Direction of a preference import / export transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefTransferDirection {
    /// Load preferences from a file.
    Import,
    /// Write preferences to a file.
    Export,
}

/// Close result of the preference import / export dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrefTransferOutcome {
    /// Import preferences from the given path.
    Import {
        /// Destination file path supplied by the user.
        path: String,
    },
    /// Export preferences to the given path.
    Export {
        /// Destination file path supplied by the user.
        path: String,
    },
    /// Dialog dismissed without touching the file system.
    Cancelled,
}

// ---------------------------------------------------------------------------
// Restart reason labels (display projection of the bit mask)
// ---------------------------------------------------------------------------

/// Human-readable labels for the restart-reason bits, aligned with the
/// upstream `RESTART_REASON` table (`ct_pref_dlg.h:56-64`).
#[must_use]
pub fn restart_reason_labels(flags: RestartFlags) -> Vec<&'static str> {
    let bits = flags.bits();
    let mut labels: Vec<&'static str> = Vec::new();
    let mut push = |flag: RestartFlags, label: &'static str| {
        if bits & flag.bits() != 0 {
            labels.push(label);
        }
    };
    push(RestartFlags::MONOSPACE, "Monospace font");
    push(RestartFlags::EMBFILE_SIZE, "Embedded file size");
    push(RestartFlags::SHOW_EMBFILE_NAME, "Embedded file name");
    push(RestartFlags::LINKS, "Link styling");
    push(RestartFlags::ANCHOR_SIZE, "Anchor size");
    push(RestartFlags::COLOR, "Colors");
    push(RestartFlags::SCALABLE_TAGS, "Scalable tags");
    push(RestartFlags::LANG, "Spell check language");
    push(RestartFlags::SHORTCUT, "Keyboard shortcuts");
    push(RestartFlags::CODEBOX_AUTORESIZE, "Codebox auto resize");
    push(RestartFlags::TREE_NODE_WRAP, "Tree node wrap");
    push(RestartFlags::DEBUG_LOG, "Debug log");
    push(RestartFlags::CURSOR_BLINK, "Cursor blink");
    push(RestartFlags::MENUBAR_IN_TITLEBAR, "Menubar in titlebar");
    push(RestartFlags::OVERLAY_SCROLL, "Overlay scrollbar");
    push(RestartFlags::MENUS_TOOLTIPS, "Tooltips");
    push(RestartFlags::TEXT_MARGIN, "Text margins");
    labels
}

// ---------------------------------------------------------------------------
// Preferences dialog state
// ---------------------------------------------------------------------------

/// Display-free state machine for the 12-page preferences dialog.
///
/// Wraps a [`PrefController`]: page navigation, validation, dirty marks and
/// restart bits stay in the pure-logic layer; this state adds the dialog-level
/// concerns: field errors, the active tab, the special character selector and
/// the applied / cancelled outcome.
pub struct PrefsDialogState {
    controller: Option<PrefController>,
    current_page: usize,
    field_errors: HashMap<String, String>,
    charset_index: usize,
    closed: Option<PrefsOutcome>,
}

impl PrefsDialogState {
    /// Build the state over a fresh working config copy.
    pub fn new(model: PrefModel) -> Self {
        Self::from_controller(PrefController::new(model))
    }

    /// Build the state over an existing controller (tests / adapter injection).
    pub fn from_controller(controller: PrefController) -> Self {
        Self {
            controller: Some(controller),
            current_page: 0,
            field_errors: HashMap::new(),
            charset_index: 0,
            closed: None,
        }
    }

    /// The 12 static pages in upstream notebook order.
    #[must_use]
    pub fn tabs() -> &'static [PrefPage] {
        PAGES
    }

    /// The 12 static pages in upstream notebook order (instance delegate).
    #[must_use]
    pub fn pages(&self) -> &'static [PrefPage] {
        PAGES
    }

    /// Number of notebook pages.
    #[must_use]
    pub fn tab_count(&self) -> usize {
        PAGES.len()
    }

    /// Active tab index.
    #[must_use]
    pub fn current_tab_index(&self) -> usize {
        self.current_page
    }

    /// Active tab descriptor.
    #[must_use]
    pub fn current_tab(&self) -> &PrefPage {
        &PAGES[self.current_page]
    }

    /// Switch to a page by index; out-of-range returns an error.
    pub fn select_tab(&mut self, index: usize) -> Result<(), PrefError> {
        let controller = self.controller_mut()?;
        controller.goto_page(index)?;
        self.current_page = index;
        self.charset_index = 0;
        Ok(())
    }

    /// Switch to a page by its stable id.
    pub fn select_tab_by_id(&mut self, id: &str) -> Result<(), PrefError> {
        let index = PAGES
            .iter()
            .position(|page| page.id == id)
            .ok_or_else(|| PrefError::UnknownItem(id.to_string()))?;
        self.select_tab(index)
    }

    /// Read an item through the dependency visibility gate.
    pub fn get(&self, item_id: &str) -> Result<PrefValue, PrefError> {
        self.controller()?.get(item_id)
    }

    /// Whether the item is currently visible (its dependency gate is active).
    #[must_use]
    pub fn is_visible(&self, item_id: &str) -> bool {
        match self.get(item_id) {
            Ok(_) => true,
            Err(PrefError::HiddenByDependency(_)) => false,
            Err(_) => true,
        }
    }

    /// Validate and write an item; a rejected edit keeps the previous value
    /// and records the error message under the item id.
    pub fn edit(&mut self, item_id: &str, value: PrefValue) -> Result<(), PrefError> {
        let controller = self.controller_mut()?;
        match controller.set(item_id, value) {
            Ok(()) => {
                self.field_errors.remove(item_id);
                Ok(())
            }
            Err(error) => {
                self.field_errors
                    .insert(item_id.to_string(), error.to_string());
                Err(error)
            }
        }
    }

    /// Parse a raw string into the descriptor's value type and write it.
    ///
    /// Used by the text-entry projections; parse failures and validation
    /// errors keep the previous value.
    pub fn edit_raw(&mut self, item_id: &str, raw: &str) -> Result<(), PrefError> {
        let item = crate::prefs::lookup(item_id)
            .ok_or_else(|| PrefError::UnknownItem(item_id.to_string()))?;
        let value = parse_raw(item, raw)?;
        self.edit(item_id, value)
    }

    /// Recorded validation error for an item, if any.
    #[must_use]
    pub fn field_error(&self, item_id: &str) -> Option<&str> {
        self.field_errors.get(item_id).map(String::as_str)
    }

    /// Whether any item changed since the last commit.
    #[must_use]
    pub fn dirty(&self) -> bool {
        self.controller()
            .map(|controller| !controller.dirty_items().is_empty())
            .unwrap_or(false)
    }

    /// Ids of items changed since the last commit, sorted.
    #[must_use]
    pub fn dirty_items(&self) -> Vec<&'static str> {
        self.controller()
            .map(|controller| controller.dirty_items())
            .unwrap_or_default()
    }

    /// Whether any accumulated change requires a restart.
    #[must_use]
    pub fn needs_restart(&self) -> bool {
        self.controller()
            .map(|controller| controller.needs_restart())
            .unwrap_or(false)
    }

    /// Accumulated restart-reason mask.
    #[must_use]
    pub fn restart_flags(&self) -> RestartFlags {
        self.controller()
            .map(|controller| controller.restart_reasons())
            .unwrap_or(RestartFlags::NONE)
    }

    /// Restart-reason labels for the accumulated mask (display projection).
    #[must_use]
    pub fn restart_reasons(&self) -> Vec<&'static str> {
        restart_reason_labels(self.restart_flags())
    }

    /// Human-readable restart notice shown in the banner / prompt.
    #[must_use]
    pub fn restart_message(&self) -> String {
        let labels = self.restart_reasons();
        let base = "Some changed preferences require a restart to take effect.";
        if labels.is_empty() {
            base.to_string()
        } else {
            format!("{base} Reasons: {}.", labels.join(", "))
        }
    }

    /// Commit the working copy; the state is consumed and the outcome carries
    /// the config delta for the adapter to persist.
    pub fn apply(&mut self) -> Result<PrefsOutcome, PrefError> {
        let controller = self.take_controller()?;
        let restart_flags = controller.restart_reasons();
        let config = controller.commit()?;
        let outcome = PrefsOutcome::Applied {
            config,
            restart_flags,
        };
        self.closed = Some(outcome.clone());
        Ok(outcome)
    }

    /// Affirmative close: same commit as [`Self::apply`].
    pub fn ok(&mut self) -> Result<PrefsOutcome, PrefError> {
        self.apply()
    }

    /// Discard the working copy without persisting anything.
    pub fn cancel(&mut self) -> PrefsOutcome {
        if let Ok(controller) = self.take_controller() {
            controller.cancel();
        }
        let outcome = PrefsOutcome::Cancelled;
        self.closed = Some(outcome.clone());
        outcome
    }

    /// Recorded close outcome, if the dialog was closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&PrefsOutcome> {
        self.closed.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.closed.is_none()
    }

    /// Build the restart confirmation prompt when the applied changes carry
    /// restart bits; `None` when immediate-only or the dialog is closed.
    #[must_use]
    pub fn build_restart_prompt(&self) -> Option<MessageState> {
        if !self.needs_restart() {
            return None;
        }
        Some(MessageState::question(
            "Restart Required",
            self.restart_message(),
        ))
    }

    // -- Special character set selector -------------------------------------

    /// CharSet items offered by the selector: the ones on the active page,
    /// falling back to every CharSet item when the page has none.
    #[must_use]
    pub fn charset_items(&self) -> Vec<PrefItem> {
        let on_page: Vec<PrefItem> = self
            .current_tab()
            .groups
            .iter()
            .flat_map(|group| group.items.iter())
            .filter(|item| matches!(item.kind, PrefKind::CharSet))
            .copied()
            .collect();
        if !on_page.is_empty() {
            return on_page;
        }
        PAGES
            .iter()
            .flat_map(|page| page.groups.iter())
            .flat_map(|group| group.items.iter())
            .filter(|item| matches!(item.kind, PrefKind::CharSet))
            .copied()
            .collect()
    }

    /// Active selector index into [`Self::charset_items`].
    #[must_use]
    pub fn charset_selection(&self) -> usize {
        self.charset_index
    }

    /// Select a CharSet by index; out-of-range is clamped to the last entry.
    pub fn select_charset(&mut self, index: usize) {
        let count = self.charset_items().len();
        self.charset_index = if count == 0 { 0 } else { index.min(count - 1) };
    }

    /// The currently selected CharSet descriptor, if any.
    #[must_use]
    pub fn charset_selected(&self) -> Option<PrefItem> {
        self.charset_items().get(self.charset_index).copied()
    }

    /// Characters of the selected CharSet, decoded as Unicode scalars.
    #[must_use]
    pub fn charset_chars(&self) -> Vec<char> {
        let Some(item) = self.charset_selected() else {
            return Vec::new();
        };
        self.get(item.id)
            .ok()
            .and_then(|value| value.as_str().map(|raw| raw.chars().collect()))
            .unwrap_or_default()
    }

    /// Add a character to the selected CharSet; duplicates are ignored.
    pub fn charset_add(&mut self, ch: char) -> Result<(), PrefError> {
        let Some(item) = self.charset_selected() else {
            return Err(PrefError::UnknownItem("charset".to_string()));
        };
        let mut chars = self.charset_chars();
        if !chars.contains(&ch) {
            chars.push(ch);
        }
        let raw: String = chars.into_iter().collect();
        self.edit(item.id, PrefValue::String(raw))
    }

    /// Remove the character at the given index from the selected CharSet.
    pub fn charset_remove(&mut self, index: usize) -> Result<(), PrefError> {
        let Some(item) = self.charset_selected() else {
            return Err(PrefError::UnknownItem("charset".to_string()));
        };
        let mut chars = self.charset_chars();
        if index >= chars.len() {
            return Err(PrefError::OutOfRange {
                item: item.id.to_string(),
                min: "0".to_string(),
                max: (chars.len().saturating_sub(1)).to_string(),
            });
        }
        chars.remove(index);
        let raw: String = chars.into_iter().collect();
        self.edit(item.id, PrefValue::String(raw))
    }

    fn controller(&self) -> Result<&PrefController, PrefError> {
        self.controller
            .as_ref()
            .ok_or_else(|| PrefError::UnknownItem("preferences dialog closed".to_string()))
    }

    fn controller_mut(&mut self) -> Result<&mut PrefController, PrefError> {
        self.controller
            .as_mut()
            .ok_or_else(|| PrefError::UnknownItem("preferences dialog closed".to_string()))
    }

    fn take_controller(&mut self) -> Result<PrefController, PrefError> {
        self.controller
            .take()
            .ok_or_else(|| PrefError::UnknownItem("preferences dialog closed".to_string()))
    }
}

/// Parse a raw string into the [`PrefValue`] matching the descriptor kind.
fn parse_raw(item: &PrefItem, raw: &str) -> Result<PrefValue, PrefError> {
    let raw = raw.trim();
    match item.kind {
        PrefKind::Bool => parse_bool(raw).map(PrefValue::Bool),
        PrefKind::Int { .. } => raw
            .parse::<i64>()
            .map(PrefValue::Int)
            .map_err(|error| PrefError::Parse(item.id.to_string(), error.to_string())),
        PrefKind::Double { .. } => raw
            .parse::<f64>()
            .map(PrefValue::Double)
            .map_err(|error| PrefError::Parse(item.id.to_string(), error.to_string())),
        PrefKind::Enum { .. } => Ok(PrefValue::String(raw.to_string())),
        PrefKind::String { .. }
        | PrefKind::CharSet
        | PrefKind::ActionTemplate
        | PrefKind::ScalableTag => Ok(PrefValue::String(raw.to_string())),
        PrefKind::Font | PrefKind::DirPath | PrefKind::ExecPath => {
            Ok(PrefValue::Font(raw.to_string()))
        }
        PrefKind::Color => Color::parse(raw)
            .map(PrefValue::Color)
            .ok_or_else(|| PrefError::Parse(item.id.to_string(), "invalid color".to_string())),
        PrefKind::StringMap => {
            let entries: Result<Vec<(String, String)>, PrefError> = raw
                .lines()
                .filter(|line| !line.trim().is_empty())
                .map(|line| {
                    let (key, value) = line.split_once('=').ok_or_else(|| {
                        PrefError::Parse(item.id.to_string(), "expected key=value".to_string())
                    })?;
                    Ok((key.trim().to_string(), value.trim().to_string()))
                })
                .collect();
            entries.map(PrefValue::Map)
        }
        PrefKind::ToolbarList => Ok(PrefValue::List(
            raw.split(',')
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
                .map(str::to_string)
                .collect(),
        )),
    }
}

fn parse_bool(raw: &str) -> Result<bool, PrefError> {
    match raw {
        "true" | "1" | "on" | "yes" => Ok(true),
        "false" | "0" | "off" | "no" => Ok(false),
        other => Err(PrefError::Parse(
            "bool".to_string(),
            format!("invalid boolean: {other:?}"),
        )),
    }
}

/// Render a [`PrefValue`] as a short read-only summary for the control row.
#[must_use]
fn value_summary(value: &PrefValue) -> String {
    match value {
        PrefValue::Bool(true) => "On".to_string(),
        PrefValue::Bool(false) => "Off".to_string(),
        PrefValue::Int(v) => v.to_string(),
        PrefValue::Double(v) => v.to_string(),
        PrefValue::String(v) | PrefValue::Font(v) => v.clone(),
        PrefValue::Color(color) => color.to_hex(),
        PrefValue::List(items) => items.join(", "),
        PrefValue::Map(entries) => entries
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

// ---------------------------------------------------------------------------
// Preference import / transfer state
// ---------------------------------------------------------------------------

/// Phase of the preference import / export dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransferPhase {
    /// Entering the file path.
    EnterPath,
    /// Confirming overwrite of an existing file.
    ConfirmOverwrite,
}

/// Display-free state machine for the preference import / export entry dialog.
///
/// The path field reuses [`TextEntryState`] validation; the overwrite
/// confirmation reuses [`MessageState::question`]. The file system access
/// (existence check, read / write) is performed by T11.7 after the outcome.
#[derive(Debug)]
pub struct PrefTransferState {
    direction: PrefTransferDirection,
    entry: TextEntryState,
    confirm: MessageState,
    phase: TransferPhase,
    outcome: Option<PrefTransferOutcome>,
}

impl PrefTransferState {
    /// Build an import dialog seeded with the given initial path.
    pub fn import(initial_path: &str) -> Self {
        Self::new(PrefTransferDirection::Import, initial_path)
    }

    /// Build an export dialog seeded with the given initial path.
    pub fn export(initial_path: &str) -> Self {
        Self::new(PrefTransferDirection::Export, initial_path)
    }

    fn new(direction: PrefTransferDirection, initial_path: &str) -> Self {
        let validator: TextValidator = Arc::new(|raw: &str| {
            if raw.trim().is_empty() {
                Err("Path must not be empty".to_string())
            } else {
                Ok(())
            }
        });
        Self {
            direction,
            entry: TextEntryState::new(initial_path, false, Some(validator)),
            confirm: MessageState::question("Overwrite?", ""),
            phase: TransferPhase::EnterPath,
            outcome: None,
        }
    }

    /// Transfer direction.
    #[must_use]
    pub fn direction(&self) -> PrefTransferDirection {
        self.direction
    }

    /// Path entry state machine.
    #[must_use]
    pub fn entry(&self) -> &TextEntryState {
        &self.entry
    }

    /// Overwrite confirmation state machine.
    #[must_use]
    pub fn confirm(&self) -> &MessageState {
        &self.confirm
    }

    /// Current phase label (view projection).
    #[must_use]
    pub fn phase_label(&self) -> &'static str {
        match self.phase {
            TransferPhase::EnterPath => "path",
            TransferPhase::ConfirmOverwrite => "confirm",
        }
    }

    /// Replace the path text.
    pub fn set_path(&mut self, raw: &str) {
        self.entry.set_value(raw);
    }

    /// Validate the path and move to the overwrite confirmation phase.
    ///
    /// A failed validation keeps the entry open with its recorded error.
    pub fn confirm_path(&mut self) -> Option<&PrefTransferOutcome> {
        let Some(EntryOutcome::Confirmed(path)) = self.entry.confirm() else {
            return None;
        };
        let body = format!("The file {path} already exists. Overwrite it?");
        self.confirm = MessageState::question(self.confirm_title(), body);
        self.phase = TransferPhase::ConfirmOverwrite;
        self.outcome()
    }

    /// Decide the overwrite question. `Yes` finalizes the transfer; `No`
    /// returns to the path entry phase.
    pub fn decide_overwrite(&mut self, button: MessageButton) -> Option<&PrefTransferOutcome> {
        let Some(recorded) = self.confirm.decide(button) else {
            return self.outcome();
        };
        if recorded.confirmed {
            let path = self.entry.value().to_string();
            let outcome = match self.direction {
                PrefTransferDirection::Import => PrefTransferOutcome::Import { path },
                PrefTransferDirection::Export => PrefTransferOutcome::Export { path },
            };
            self.outcome = Some(outcome);
        } else {
            self.phase = TransferPhase::EnterPath;
        }
        self.outcome()
    }

    /// Dismiss the dialog without touching the file system.
    pub fn cancel(&mut self) {
        self.entry.cancel();
        self.outcome = Some(PrefTransferOutcome::Cancelled);
    }

    /// Recorded close outcome, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<&PrefTransferOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    fn confirm_title(&self) -> &'static str {
        match self.direction {
            PrefTransferDirection::Import => "Import Preferences",
            PrefTransferDirection::Export => "Export Preferences",
        }
    }
}

// ---------------------------------------------------------------------------
// GPUI projections
// ---------------------------------------------------------------------------

fn rgba(color: Color, alpha: f32) -> Rgba {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: alpha,
    }
}

/// GPUI projection of [`PrefsDialogState`]: tab column + control area +
/// Apply / OK / Cancel button row, restart banner and dirty marker.
pub struct PrefsDialog {
    state: PrefsDialogState,
    colors: ShellColors,
    i18n: I18n,
    focus: FocusCycle,
    on_outcome: Option<FrameOutcomeCallback>,
}

impl PrefsDialog {
    /// Construct the view over a state machine, theme colors and catalog.
    pub fn new(state: PrefsDialogState, colors: ShellColors, i18n: I18n) -> Self {
        let focus = FocusCycle::new(count_visible(&state));
        Self {
            state,
            colors,
            i18n,
            focus,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &PrefsDialogState {
        &self.state
    }

    /// Attach the outcome callback invoked after OK / Apply / Cancel.
    pub fn set_on_outcome(&mut self, callback: FrameOutcomeCallback) {
        self.on_outcome = Some(callback);
    }

    fn frame_spec(&self) -> DialogFrameSpec {
        let mut spec = DialogFrameSpec::new(self.i18n.tr("Preferences"));
        spec.width = PREFS_DIALOG_WIDTH;
        spec.max_height = PREFS_DIALOG_MAX_HEIGHT;
        spec.buttons = vec![
            DialogButton::new("Apply", DialogButtonRole::Other),
            DialogButton::new("OK", DialogButtonRole::Positive).with_default(true),
            DialogButton::new("Cancel", DialogButtonRole::Negative),
        ];
        spec.default_button = Some(1);
        spec
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed => {
                let _ = self.state.ok();
            }
            DialogOutcome::Cancelled => {
                self.state.cancel();
            }
            DialogOutcome::Custom(label) if label == "Apply" => {
                let _ = self.state.apply();
            }
            DialogOutcome::Custom(_) => {}
        }
        self.fire_callback(window, cx);
        cx.notify();
    }

    fn fire_callback(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(callback) = &self.on_outcome {
            let resolved = match self.state.outcome() {
                Some(PrefsOutcome::Applied { .. }) => DialogOutcome::Confirmed,
                Some(PrefsOutcome::Cancelled) => DialogOutcome::Cancelled,
                None => DialogOutcome::Custom("Apply".to_string()),
            };
            callback(resolved, window, cx);
        }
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
        match classify_frame_key(&key) {
            FrameAction::Confirm => {
                let _ = self.state.ok();
            }
            FrameAction::Cancel => {
                self.state.cancel();
            }
            FrameAction::FocusNext => self.focus.next(),
            FrameAction::FocusPrev => self.focus.prev(),
            FrameAction::None => {}
        }
        self.fire_callback(window, cx);
        cx.notify();
    }

    fn render_restart_banner(&self) -> Div {
        if !self.state.needs_restart() {
            return div();
        }
        let fg = rgba(self.colors.foreground, 1.0);
        let body = self.state.restart_message();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .px(px(8.0))
            .py(px(6.0))
            .child(div().child("!").text_color(fg))
            .child(div().child(body).text_color(fg))
    }

    fn render_tabs(&self, entity: &Entity<Self>) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.65);
        let active = self.state.current_tab_index();
        let mut column = div().flex().flex_col().gap(px(2.0)).w(px(180.0));
        for (index, page) in PrefsDialogState::tabs().iter().enumerate() {
            let label = self.i18n.tr(page.label);
            let is_active = index == active;
            let entity_clone = entity.clone();
            let mut row = clickable(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .px(px(8.0))
                    .py(px(5.0))
                    .child(
                        div()
                            .child(label)
                            .text_color(if is_active { fg } else { dimmed }),
                    ),
                ("prefs-tab", index),
            );
            row.interactivity().on_click(move |_event, _window, cx| {
                entity_clone.update(cx, |view, cx| {
                    let _ = view.state.select_tab(index);
                    view.focus = FocusCycle::new(count_visible(&view.state));
                    cx.notify();
                });
            });
            column = column.child(row);
        }
        column
    }

    fn render_control_area(&self, entity: &Entity<Self>) -> Div {
        let mut area = div().flex().flex_col().gap(px(10.0));
        for group in self.state.current_tab().groups {
            let header = div()
                .child(self.i18n.tr(group.label))
                .text_color(rgba(self.colors.foreground, 0.85));
            let mut rows = div().flex().flex_col().gap(px(6.0));
            for item in group.items {
                if !self.state.is_visible(item.id) {
                    continue;
                }
                rows = rows.child(self.render_item_row(entity, item));
            }
            area = area.child(header).child(rows);
        }
        area
    }

    fn render_item_row(&self, entity: &Entity<Self>, item: &PrefItem) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let value = self.state.get(item.id).ok();
        let label = self.i18n.tr(item.label);
        let summary = value_summary(value.as_ref().unwrap_or(&PrefValue::String(String::new())));
        let control = match item.kind {
            PrefKind::Bool => {
                self.render_bool_control(entity, item, value.as_ref().and_then(|v| v.as_bool()))
            }
            PrefKind::Enum { options } => {
                self.render_enum_control(entity, item, options, value.as_ref())
            }
            _ => div()
                .flex()
                .flex_row()
                .items_center()
                .child(div().child(summary).text_color(fg)),
        };
        let hint = if item.hint.is_empty() {
            div()
        } else {
            div()
                .child(self.i18n.tr(item.hint))
                .text_color(rgba(self.colors.foreground, 0.55))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .child(div().child(label).text_color(fg))
                    .child(control),
            )
            .child(hint)
    }

    fn render_bool_control(
        &self,
        entity: &Entity<Self>,
        item: &PrefItem,
        current: Option<bool>,
    ) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let checked = current.unwrap_or(false);
        let glyph = if checked { "☑" } else { "☐" };
        let entity_clone = entity.clone();
        let item_id = item.id.to_string();
        let mut inner = clickable(
            div().child(glyph).text_color(fg),
            format!("prefs-bool:{item_id}"),
        );
        inner.interactivity().on_click(move |_event, _window, cx| {
            entity_clone.update(cx, |view, cx| {
                let next = !current.unwrap_or(false);
                let _ = view.state.edit(&item_id, PrefValue::Bool(next));
                cx.notify();
            });
        });
        div().flex().flex_row().items_center().child(inner)
    }

    fn render_enum_control(
        &self,
        entity: &Entity<Self>,
        item: &PrefItem,
        options: &'static [(&'static str, &'static str)],
        current: Option<&PrefValue>,
    ) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.65);
        let current = current.and_then(|value| value.as_str());
        let mut row = div().flex().flex_row().items_center().gap(px(6.0));
        for (value, label) in options {
            let selected = current == Some(*value);
            let entity_clone = entity.clone();
            let item_id = item.id.to_string();
            let value_owned = (*value).to_string();
            let label_text = self.i18n.tr(label);
            let mut option = clickable(
                div().px(px(6.0)).py(px(3.0)).child(
                    div()
                        .child(label_text)
                        .text_color(if selected { fg } else { dimmed }),
                ),
                format!("prefs-enum:{item_id}:{value}"),
            );
            option.interactivity().on_click(move |_event, _window, cx| {
                entity_clone.update(cx, |view, cx| {
                    let _ = view
                        .state
                        .edit(&item_id, PrefValue::String(value_owned.clone()));
                    cx.notify();
                });
            });
            row = row.child(option);
        }
        row
    }
}

fn count_visible(state: &PrefsDialogState) -> usize {
    state
        .current_tab()
        .groups
        .iter()
        .flat_map(|group| group.items.iter())
        .filter(|item| state.is_visible(item.id))
        .count()
}

impl Render for PrefsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = self.frame_spec();
        let entity = cx.entity().clone();
        let body = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(self.render_restart_banner())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .child(self.render_tabs(&entity))
                    .child(self.render_control_area(&entity)),
            );

        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx);
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

/// GPUI projection of [`PrefTransferState`]: path entry or overwrite question.
pub struct PrefTransferView {
    state: PrefTransferState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<FrameOutcomeCallback>,
}

impl PrefTransferView {
    /// Construct the view over a transfer state machine.
    pub fn new(state: PrefTransferState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &PrefTransferState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: FrameOutcomeCallback) {
        self.on_outcome = Some(callback);
    }

    fn frame_spec(&self) -> DialogFrameSpec {
        let title = match self.state.direction() {
            PrefTransferDirection::Import => "Import Preferences",
            PrefTransferDirection::Export => "Export Preferences",
        };
        let mut spec = DialogFrameSpec::new(self.i18n.tr(title));
        spec.width = crate::dialogs::frame::DEFAULT_DIALOG_WIDTH;
        match self.state.phase_label() {
            "confirm" => {
                spec.buttons = vec![
                    DialogButton::new("Yes", DialogButtonRole::Positive).with_default(true),
                    DialogButton::new("No", DialogButtonRole::Negative),
                ];
                spec.default_button = Some(0);
            }
            _ => {
                spec.buttons = vec![
                    DialogButton::new("OK", DialogButtonRole::Positive).with_default(true),
                    DialogButton::new("Cancel", DialogButtonRole::Negative),
                ];
                spec.default_button = Some(0);
            }
        }
        spec
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed => match self.state.phase_label() {
                "confirm" => {
                    self.state.decide_overwrite(MessageButton::Yes);
                }
                _ => {
                    self.state.confirm_path();
                }
            },
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
        self.fire_callback(window, cx);
        cx.notify();
    }

    fn fire_callback(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(callback) = &self.on_outcome {
            let resolved = match self.state.outcome() {
                Some(PrefTransferOutcome::Import { .. })
                | Some(PrefTransferOutcome::Export { .. }) => DialogOutcome::Confirmed,
                Some(PrefTransferOutcome::Cancelled) => DialogOutcome::Cancelled,
                None => DialogOutcome::Custom("Apply".to_string()),
            };
            callback(resolved, window, cx);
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
        match classify_frame_key(&key) {
            FrameAction::Confirm => match self.state.phase_label() {
                "confirm" => {
                    self.state.decide_overwrite(MessageButton::Yes);
                }
                _ => {
                    self.state.confirm_path();
                }
            },
            FrameAction::Cancel => self.state.cancel(),
            FrameAction::FocusNext | FrameAction::FocusPrev | FrameAction::None => {}
        }
        self.fire_callback(window, cx);
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.65);
        match self.state.phase_label() {
            "confirm" => {
                let body = self.state.confirm().body().to_string();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(div().child(body).text_color(fg))
            }
            _ => {
                let value = self.state.entry().value();
                let shown = if value.is_empty() {
                    self.i18n.tr("Enter path…")
                } else {
                    value.to_owned()
                };
                let error = self.state.entry().error().unwrap_or_default();
                let error_line = if error.is_empty() {
                    div()
                } else {
                    div().child(error.to_owned()).text_color(dimmed)
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .px(px(8.0))
                            .py(px(6.0))
                            .border_1()
                            .border_color(rgba(self.colors.foreground, 0.25))
                            .child(div().child(shown).text_color(if value.is_empty() {
                                dimmed
                            } else {
                                fg
                            })),
                    )
                    .child(error_line)
            }
        }
    }
}

impl Render for PrefTransferView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = self.frame_spec();
        let entity = cx.entity().clone();
        let body = self.render_body();

        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx);
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}
