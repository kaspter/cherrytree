//! T11.5 modal find / replace dialog, all-matches list and no-matches notice.
//!
//! The dialogs project the existing editor find session semantics
//! (`crate::find_dialog` / `crate::find_bar` / `ct_editor`) into modal UI
//! state. Matching, iteration, replacement and read-only skipping stay in
//! the existing `ct-editor` service; this module only owns the buffers,
//! option snapshot, action mapping and the all-matches selection model.
//!
//! * [`FindDialogState`] — mode (find / replace), scope, option toggles,
//!   query / replacement buffers, projected counter, empty-query guards and
//!   the action set handed to the host.
//! * [`AllMatchesState`] — filterable match list with bounded selection;
//!   confirm jumps to the selected match.
//! * [`NoMatchesState`] — the "No Matches" info notice, reusing the T11.2
//!   message state machine.
//!
//! The GPUI projections (`FindDialog`, `AllMatchesDialog`, `NoMatchesDialog`)
//! build on the [`DialogFrameShell`] framework. Real host dispatch, focus
//! ownership and session wiring land in T11.7.

#![forbid(unsafe_code)]
// The view projections and the T11.7-facing accessors are wired into the
// shell by the T11.7 registration; the T11.5 headless tests exercise only the
// state machines, so keep the deferred surface from tripping dead_code here.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use ct_editor::{MatchField, SearchMatch};
use gpui_kit::{
    App, Context, Div, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Rgba,
    Styled, Window, div, px,
};

use crate::dialogs::frame::{
    DialogButton, DialogButtonRole, DialogFrameShell, DialogFrameSpec, DialogKey, DialogOutcome,
    FrameAction, classify_frame_key,
};
use crate::dialogs::message::{MessageButton, MessageOutcome, MessageState};
use crate::find_bar::{FindBarFocus, FindBarMode, FindBarStatus, FindScope};
use crate::i18n::I18n;
use crate::navigation::UiMessage;
use crate::theme::{Color, ShellColors};

/// Outcome callback handed to a GPUI dialog view; mirrors the T11.2
/// `FrameOutcomeCallback` shape for the per-dialog outcome enum.
type OutcomeCallback<T> = Arc<dyn Fn(Option<T>, &mut Window, &mut App) + 'static>;

// ---------------------------------------------------------------------------
// Find / replace modal state
// ---------------------------------------------------------------------------

/// v1 search option snapshot (projection of `ct_search::SearchOptions`).
///
/// Regular expression, accent-insensitive and multi-word AND/OR search remain
/// deferred (KD-S1); they are deliberately absent from this struct and the
/// dialog renders them as unsupported rather than faking a working toggle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FindModalOptions {
    /// Match case sensitivity.
    pub match_case: bool,
    /// Require a word boundary on both sides.
    pub whole_word: bool,
    /// Require a word boundary on the left side only.
    pub start_word: bool,
    /// Ignore the exclude-from-search bitfields.
    pub override_exclusions: bool,
    /// Allow replacement inside link targets (replace flow only).
    pub replace_in_link_targets: bool,
}

/// Action the modal dialog hands to the host / find session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindDialogAction {
    /// Locate the next match (F3 / Enter in Find mode).
    FindNext,
    /// Locate the previous match (F4 / Shift+Enter).
    FindPrev,
    /// Run a fresh search and show all matches.
    FindAll,
    /// Replace the current match and advance (F6 / Enter in Replace mode).
    Replace,
    /// Replace every match in the current scope.
    ReplaceAll,
    /// Replace again (explicit "Replace Again" button).
    ReplaceAgain,
    /// Close the dialog.
    Close,
}

/// Recorded close outcome of the find dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FindDialogOutcome {
    /// An action was dispatched to the host with the current buffers.
    Dispatched(FindDialogAction),
    /// The dialog closed without dispatching an action.
    Closed,
}

/// Display-free modal find / replace state machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindDialogState {
    open: bool,
    mode: FindBarMode,
    scope: FindScope,
    focus: FindBarFocus,
    query: String,
    replacement: String,
    options: FindModalOptions,
    status: FindBarStatus,
    error: Option<UiMessage>,
    searched: bool,
    outcome: Option<FindDialogOutcome>,
}

impl Default for FindDialogState {
    fn default() -> Self {
        Self {
            open: false,
            mode: FindBarMode::Find,
            scope: FindScope::Node,
            focus: FindBarFocus::Query,
            query: String::new(),
            replacement: String::new(),
            options: FindModalOptions::default(),
            status: FindBarStatus::default(),
            error: None,
            searched: false,
            outcome: None,
        }
    }
}

impl FindDialogState {
    /// Build an open dialog with the requested mode and scope.
    #[must_use]
    pub fn new(mode: FindBarMode, scope: FindScope) -> Self {
        Self {
            open: true,
            mode,
            scope,
            ..Self::default()
        }
    }

    /// Open the dialog in `mode` / `scope`, focusing the query entry. A
    /// non-empty initial query replaces the retained buffer.
    pub fn open_in(&mut self, mode: FindBarMode, scope: FindScope, initial_query: &str) {
        self.open = true;
        self.mode = mode;
        self.scope = scope;
        self.focus = FindBarFocus::Query;
        if !initial_query.is_empty() {
            self.query = initial_query.to_owned();
        }
        self.error = None;
        self.status = FindBarStatus::default();
        self.searched = false;
        self.outcome = None;
    }

    /// Close the dialog; buffers and options survive.
    pub fn close(&mut self) {
        self.open = false;
        self.error = None;
        self.status = FindBarStatus::default();
        self.searched = false;
    }

    /// Whether the dialog is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Current panel mode (Find / Replace).
    #[must_use]
    pub fn mode(&self) -> FindBarMode {
        self.mode
    }

    /// Current search scope.
    #[must_use]
    pub fn scope(&self) -> FindScope {
        self.scope
    }

    /// Focused entry.
    #[must_use]
    pub fn focus(&self) -> FindBarFocus {
        self.focus
    }

    /// Query buffer.
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Replacement buffer.
    #[must_use]
    pub fn replacement(&self) -> &str {
        &self.replacement
    }

    /// Option snapshot.
    #[must_use]
    pub fn options(&self) -> FindModalOptions {
        self.options
    }

    /// Projected counter.
    #[must_use]
    pub fn status(&self) -> FindBarStatus {
        self.status
    }

    /// Last recorded host / session error.
    #[must_use]
    pub fn error(&self) -> Option<&UiMessage> {
        self.error.as_ref()
    }

    /// Recorded close outcome, if closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&FindDialogOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the last search ran and produced no matches.
    #[must_use]
    pub fn is_no_matches(&self) -> bool {
        self.searched && self.status.total == 0
    }

    /// Whether the query may be submitted (empty query disables OK, aligned
    /// `ct_dialogs_find.cc:137`).
    #[must_use]
    pub fn can_submit(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// Whether a replace action may submit; the replacement entry itself may
    /// be empty.
    #[must_use]
    pub fn can_replace(&self) -> bool {
        self.can_submit()
    }

    /// Replace the query buffer.
    pub fn set_query(&mut self, raw: &str) {
        self.query = raw.to_owned();
    }

    /// Replace the replacement buffer.
    pub fn set_replacement(&mut self, raw: &str) {
        self.replacement = raw.to_owned();
    }

    /// Toggle case sensitivity.
    pub fn toggle_case(&mut self) {
        self.options.match_case = !self.options.match_case;
    }

    /// Toggle whole-word matching.
    pub fn toggle_whole_word(&mut self) {
        self.options.whole_word = !self.options.whole_word;
    }

    /// Toggle start-word matching.
    pub fn toggle_start_word(&mut self) {
        self.options.start_word = !self.options.start_word;
    }

    /// Toggle exclusion override.
    pub fn toggle_override_exclusions(&mut self) {
        self.options.override_exclusions = !self.options.override_exclusions;
    }

    /// Toggle replacement inside link targets.
    pub fn toggle_replace_in_links(&mut self) {
        self.options.replace_in_link_targets = !self.options.replace_in_link_targets;
    }

    /// Record a host-reported counter; clears a previous error on success.
    pub fn set_status(&mut self, status: FindBarStatus) {
        self.status = status;
        self.searched = true;
        self.error = None;
    }

    /// Record a host / session error shown in the dialog.
    pub fn set_error(&mut self, message: UiMessage) {
        self.error = Some(message);
    }

    /// Clear the recorded error.
    pub fn clear_error(&mut self) {
        self.error = None;
    }

    /// Rendered `current / total` counter label.
    #[must_use]
    pub fn status_text(&self) -> String {
        self.status.status_text()
    }

    /// Switch focus between query and replacement entries; no-op in Find mode.
    pub fn switch_focus(&mut self) {
        if self.mode == FindBarMode::Replace {
            self.focus = match self.focus {
                FindBarFocus::Query => FindBarFocus::Replacement,
                FindBarFocus::Replacement => FindBarFocus::Query,
            };
        }
    }

    /// Insert a character into the focused entry.
    pub fn insert_char(&mut self, ch: char) {
        if self.focus == FindBarFocus::Replacement && self.mode == FindBarMode::Replace {
            self.replacement.push(ch);
        } else {
            self.focus = FindBarFocus::Query;
            self.query.push(ch);
        }
    }

    /// Remove the last character from the focused entry.
    pub fn backspace(&mut self) {
        if self.focus == FindBarFocus::Replacement && self.mode == FindBarMode::Replace {
            self.replacement.pop();
        } else {
            self.focus = FindBarFocus::Query;
            self.query.pop();
        }
    }

    /// Request a host action. Empty-query guards reject find / replace actions
    /// and leave the dialog open; `Close` is always allowed.
    pub fn request(&mut self, action: FindDialogAction) -> Option<FindDialogAction> {
        let allowed = match action {
            FindDialogAction::Close => true,
            FindDialogAction::FindNext | FindDialogAction::FindPrev | FindDialogAction::FindAll => {
                self.can_submit()
            }
            FindDialogAction::Replace
            | FindDialogAction::ReplaceAll
            | FindDialogAction::ReplaceAgain => self.can_replace(),
        };
        if !allowed {
            return None;
        }
        let outcome = match action {
            FindDialogAction::Close => {
                self.close();
                FindDialogOutcome::Closed
            }
            other => FindDialogOutcome::Dispatched(other),
        };
        self.outcome = Some(outcome);
        Some(action)
    }

    /// Route a frame keystroke to an action or an entry edit.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<FindDialogOutcome> {
        if !self.open {
            return None;
        }
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.request(FindDialogAction::Close);
                self.outcome.clone()
            }
            FrameAction::Confirm => {
                let action = match self.mode {
                    FindBarMode::Find => FindDialogAction::FindNext,
                    FindBarMode::Replace => FindDialogAction::Replace,
                };
                self.request(action);
                self.outcome.clone()
            }
            FrameAction::FocusNext => {
                self.switch_focus();
                None
            }
            FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "tab" => {
                    self.switch_focus();
                    None
                }
                "f3" => {
                    self.request(FindDialogAction::FindNext);
                    self.outcome.clone()
                }
                "f4" => {
                    self.request(FindDialogAction::FindPrev);
                    self.outcome.clone()
                }
                "f6" => {
                    self.request(FindDialogAction::ReplaceAgain);
                    self.outcome.clone()
                }
                "backspace" | "delete" => {
                    self.backspace();
                    None
                }
                _ => {
                    if key.shift && key.key == "enter" {
                        self.request(FindDialogAction::FindPrev);
                        self.outcome.clone()
                    } else if let Some(ch) = key.key_char {
                        self.insert_char(ch);
                        None
                    } else {
                        None
                    }
                }
            },
        }
    }
}

// ---------------------------------------------------------------------------
// All matches list
// ---------------------------------------------------------------------------

/// One match row shown in the All Matches dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchEntry {
    /// Owning node id (diagnostic / jump target).
    pub node_id: String,
    /// Which upstream field produced the match.
    pub field_label: String,
    /// 1-based line number when available.
    pub line: Option<u32>,
    /// Match summary (matched substring, truncated for display).
    pub summary: String,
}

impl MatchEntry {
    /// Build a row from an engine [`SearchMatch`]; optional node-name map
    /// substitutes the node title when available.
    #[must_use]
    pub fn from_match(match_: &SearchMatch, node_names: &BTreeMap<String, String>) -> Self {
        let node_id = match_.node_id.raw().to_string();
        let field_label = field_label(match_.field);
        let summary = truncate_summary(&match_.matched_text);
        let display_node = node_names.get(&node_id).cloned().unwrap_or(node_id);
        Self {
            node_id: display_node,
            field_label: field_label.to_owned(),
            line: match_.line,
            summary,
        }
    }
}

fn field_label(field: MatchField) -> &'static str {
    match field {
        MatchField::NodeName => "Node Name",
        MatchField::Tags => "Tags",
        MatchField::Content => "Text",
        MatchField::CodeBoxText => "Code Box",
        MatchField::TableRawText => "Table",
        MatchField::LinkTarget => "Link",
        MatchField::ImagePngLinkTarget => "Image Link",
        MatchField::EmbeddedFileName => "File",
        MatchField::ImageAnchorName => "Anchor",
    }
}

fn truncate_summary(text: &str) -> String {
    const MAX: usize = 60;
    let mut chars = text.chars();
    let collected: String = chars.by_ref().take(MAX).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

/// Close outcome of the All Matches dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllMatchesOutcome {
    /// Jump to the selected match (original snapshot index).
    Jump(usize),
    /// Dialog closed without jumping.
    Close,
}

/// Display-free all-matches list state machine with optional substring filter.
#[derive(Debug, Clone)]
pub struct AllMatchesState {
    entries: Vec<MatchEntry>,
    filter: String,
    selected: usize,
    outcome: Option<AllMatchesOutcome>,
}

impl AllMatchesState {
    /// Build the list from its match entries.
    pub fn new(entries: Vec<MatchEntry>) -> Self {
        Self {
            entries,
            filter: String::new(),
            selected: 0,
            outcome: None,
        }
    }

    /// All unfiltered entries.
    #[must_use]
    pub fn entries(&self) -> &[MatchEntry] {
        &self.entries
    }

    /// Filter text currently applied.
    #[must_use]
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Indices into [`Self::entries`] matching the current filter
    /// (case-insensitive substring over node, field and summary).
    #[must_use]
    pub fn filtered_indices(&self) -> Vec<usize> {
        let needle = self.filter.trim().to_lowercase();
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                needle.is_empty()
                    || entry.node_id.to_lowercase().contains(&needle)
                    || entry.field_label.to_lowercase().contains(&needle)
                    || entry.summary.to_lowercase().contains(&needle)
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Currently selected filtered position.
    #[must_use]
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Selected original snapshot index, if the list is non-empty.
    #[must_use]
    pub fn selected_index(&self) -> Option<usize> {
        self.filtered_indices().get(self.selected).copied()
    }

    /// Recorded close outcome, if closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&AllMatchesOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the list has no matches at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Apply a new filter; selection resets to the first match.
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
        let len = self.filtered_indices().len();
        if self.selected + 1 < len {
            self.selected += 1;
        }
    }

    /// Confirm the selection; `None` when the filtered list is empty.
    pub fn confirm(&mut self) -> Option<&AllMatchesOutcome> {
        let index = self.selected_index()?;
        self.outcome = Some(AllMatchesOutcome::Jump(index));
        self.outcome.as_ref()
    }

    /// Dismiss the dialog without jumping.
    pub fn cancel(&mut self) {
        self.outcome = Some(AllMatchesOutcome::Close);
    }

    /// Route a frame keystroke: `Up` / `Down` move, `Enter` jumps, `Escape`
    /// closes; printable keys refine the filter.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<&AllMatchesOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                self.outcome.as_ref()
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

// ---------------------------------------------------------------------------
// No matches notice (reuses the T11.2 message state machine)
// ---------------------------------------------------------------------------

/// "No Matches" notice state, wrapping an info [`MessageState`].
#[derive(Debug, Clone)]
pub struct NoMatchesState {
    inner: MessageState,
}

impl NoMatchesState {
    /// Build the notice for the rejected query.
    pub fn new(query: &str) -> Self {
        let body = if query.trim().is_empty() {
            "The search query is empty.".to_owned()
        } else {
            format!("No matches found for \"{}\".", query.trim())
        };
        Self {
            inner: MessageState::info("No Matches", body),
        }
    }

    /// Underlying message state (view projection).
    #[must_use]
    pub fn inner(&self) -> &MessageState {
        &self.inner
    }

    /// Recorded close outcome, if closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&MessageOutcome> {
        self.inner.outcome()
    }

    /// Affirmatively dismiss the notice (OK button).
    pub fn confirm(&mut self) {
        let _ = self.inner.decide(MessageButton::Ok);
    }

    /// Route a frame keystroke through the message state machine.
    pub fn apply_key(&mut self, key: &DialogKey) {
        let _ = self.inner.apply_key(key);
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

/// A read-only text row (scope / counter projection).
fn info_row(label: &str, value: &str, fg: Rgba, dimmed: Rgba) -> Div {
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
        .child(div().child(div().child(value.to_owned()).text_color(dimmed)))
}

fn option_row(label: &str, on: bool, fg: Rgba, dimmed: Rgba) -> Div {
    let marker = if on { "✓" } else { "☐" };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(div().child(marker).text_color(fg))
        .child(
            div()
                .child(label.to_owned())
                .text_color(if on { fg } else { dimmed }),
        )
}

/// GPUI projection of [`FindDialogState`].
pub struct FindDialog {
    state: FindDialogState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<OutcomeCallback<FindDialogOutcome>>,
}

impl FindDialog {
    /// Construct the view over a state machine.
    pub fn new(state: FindDialogState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &FindDialogState {
        &self.state
    }

    /// Attach the outcome callback invoked after the state machine decides.
    pub fn set_on_outcome(&mut self, callback: OutcomeCallback<FindDialogOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn frame_spec(&self) -> DialogFrameSpec {
        let title = match self.state.mode() {
            FindBarMode::Find => "Find",
            FindBarMode::Replace => "Find / Replace",
        };
        let mut spec = DialogFrameSpec::new(title);
        spec.buttons = vec![
            DialogButton::new("Find Previous", DialogButtonRole::Other),
            DialogButton::new("Find Next", DialogButtonRole::Positive).with_default(true),
            DialogButton::new("Replace", DialogButtonRole::Other),
            DialogButton::new("Replace All", DialogButtonRole::Other),
            DialogButton::new("Close", DialogButtonRole::Negative),
        ];
        spec.default_button = Some(1);
        spec
    }

    fn dispatch(&mut self, action: FindDialogAction) {
        self.state.request(action);
    }

    fn apply_frame_outcome(&mut self, outcome: DialogOutcome) {
        match outcome {
            DialogOutcome::Confirmed => {
                let action = match self.state.mode() {
                    FindBarMode::Find => FindDialogAction::FindNext,
                    FindBarMode::Replace => FindDialogAction::Replace,
                };
                self.dispatch(action);
            }
            DialogOutcome::Cancelled => {
                self.dispatch(FindDialogAction::Close);
            }
            DialogOutcome::Custom(label) => {
                let action = match label.as_str() {
                    "Find Previous" => FindDialogAction::FindPrev,
                    "Replace" => FindDialogAction::Replace,
                    "Replace All" => FindDialogAction::ReplaceAll,
                    "Close" => FindDialogAction::Close,
                    _ => FindDialogAction::FindAll,
                };
                self.dispatch(action);
            }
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
        let options = self.state.options();

        let query_entry = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .child(div().w(px(120.0)).child(div().child("Find").text_color(fg)))
            .child(div().child(div().child(self.state.query().to_owned()).text_color(fg)));

        let replacement_entry = if self.state.mode() == FindBarMode::Replace {
            Some(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(120.0))
                            .child(div().child("Replace").text_color(fg)),
                    )
                    .child(
                        div().child(
                            div()
                                .child(self.state.replacement().to_owned())
                                .text_color(fg),
                        ),
                    ),
            )
        } else {
            None
        };

        let scope_label = match self.state.scope() {
            FindScope::Node => "Selected Node",
            FindScope::AllNodes => "All Nodes",
            FindScope::NodeNames => "Node Names",
        };

        let mut options_col = div().flex().flex_col().gap(px(4.0));
        options_col = options_col.child(option_row("Match Case", options.match_case, fg, dimmed));
        options_col = options_col.child(option_row("Whole Word", options.whole_word, fg, dimmed));
        options_col = options_col.child(option_row("Start Word", options.start_word, fg, dimmed));
        options_col = options_col.child(option_row(
            "Override Exclusions",
            options.override_exclusions,
            fg,
            dimmed,
        ));
        if self.state.mode() == FindBarMode::Replace {
            options_col = options_col.child(option_row(
                "Replace in Link Targets",
                options.replace_in_link_targets,
                fg,
                dimmed,
            ));
        }

        let status_label = match &self.state.error() {
            Some(message) => message.text.clone(),
            None => self.state.status_text(),
        };
        let status_color = if self.state.error().is_some() {
            rgba(
                Color {
                    r: 0xc6,
                    g: 0x28,
                    b: 0x28,
                },
                1.0,
            )
        } else {
            dimmed
        };

        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(query_entry)
            .child(info_row("Scope", scope_label, fg, dimmed))
            .child(options_col)
            .child(div().child(status_label).text_color(status_color))
            .child(
                div()
                    .child("Regular expression, accent-insensitive and multi-word search are not supported in this version.")
                    .text_color(dimmed),
            );
        if let Some(replacement) = replacement_entry {
            body = body.child(replacement);
        }
        body
    }
}

impl Render for FindDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = self.frame_spec();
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

/// GPUI projection of [`AllMatchesState`].
pub struct AllMatchesDialog {
    state: AllMatchesState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<OutcomeCallback<AllMatchesOutcome>>,
}

impl AllMatchesDialog {
    /// Construct the view over a state machine.
    pub fn new(state: AllMatchesState, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state,
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &AllMatchesState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: OutcomeCallback<AllMatchesOutcome>) {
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
        let indices = self.state.filtered_indices();

        if self.state.is_empty() {
            return div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(div().child("No matches found.").text_color(dimmed));
        }

        let mut rows = Vec::new();
        for (position, &index) in indices.iter().enumerate() {
            let Some(entry) = self.state.entries().get(index) else {
                continue;
            };
            let selected = position == self.state.selected();
            let line_label = entry
                .line
                .map(|line| format!("L{line}"))
                .unwrap_or_default();
            let row_text = format!(
                "{} [{}] {}{}",
                entry.node_id,
                entry.field_label,
                entry.summary,
                if line_label.is_empty() {
                    String::new()
                } else {
                    format!(" ({line_label})")
                },
            );
            let row = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(div().child(if selected { "•" } else { " " }).text_color(fg))
                .child(
                    div()
                        .child(row_text)
                        .text_color(if selected { fg } else { dimmed }),
                );
            rows.push(row);
        }

        let filter_text = self.state.filter().to_owned();
        let filter_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .w(px(120.0))
                    .child(div().child("Filter").text_color(fg)),
            )
            .child(
                div().child(
                    div()
                        .child(if filter_text.is_empty() {
                            "Filter matches…".to_owned()
                        } else {
                            filter_text.clone()
                        })
                        .text_color(if filter_text.is_empty() { dimmed } else { fg }),
                ),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(filter_row)
            .child(div().flex().flex_col().children(rows))
    }
}

impl Render for AllMatchesDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut spec = DialogFrameSpec::new("All Matches");
        spec.buttons = vec![
            DialogButton::new("Jump", DialogButtonRole::Positive).with_default(true),
            DialogButton::new("Close", DialogButtonRole::Negative),
        ];
        spec.default_button = Some(0);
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

/// GPUI projection of [`NoMatchesState`], reusing the T11.2 info message
/// semantics behind the standard frame shell.
pub struct NoMatchesDialog {
    state: NoMatchesState,
    colors: ShellColors,
    i18n: I18n,
    on_outcome: Option<OutcomeCallback<FindDialogOutcome>>,
}

impl NoMatchesDialog {
    /// Construct the notice for the rejected query.
    pub fn new(query: &str, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state: NoMatchesState::new(query),
            colors,
            i18n,
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &NoMatchesState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: OutcomeCallback<FindDialogOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(&mut self, outcome: DialogOutcome) {
        match outcome {
            DialogOutcome::Confirmed | DialogOutcome::Custom(_) => self.state.confirm(),
            DialogOutcome::Cancelled => self.state.confirm(),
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
        let body = self.state.inner().body().to_owned();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .child(div().child("i").text_color(rgba(
                Color {
                    r: 0x2e,
                    g: 0x7d,
                    b: 0x32,
                },
                1.0,
            )))
            .child(
                div()
                    .child(div().child(body).text_color(dimmed))
                    .text_color(fg),
            )
    }
}

impl Render for NoMatchesDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut spec = DialogFrameSpec::new("No Matches");
        spec.buttons = vec![DialogButton::new("OK", DialogButtonRole::Positive).with_default(true)];
        spec.default_button = Some(0);
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome);
                if let Some(callback) = &view.on_outcome {
                    let resolved = view.state.outcome().map(|_| FindDialogOutcome::Closed);
                    callback(resolved, window, cx);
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
