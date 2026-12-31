//! T9.4 inline find/replace bar and tree locate bar (spec `m9-tree-edit.md` §4.3).
//!
//! This module owns the UI layer for the M9 find/replace flow: the display-free
//! [`FindBarState`] machine, the [`FindBarHost`] adapter trait the shell (T9.5)
//! implements over the editable view, the GPUI [`FindBarView`] inline bar, and
//! the [`TreeLocateBar`] pure state/key mapping for the node-name filter
//! (Ctrl+T).
//!
//! Boundaries:
//! * The bar never performs matching itself. Match sets, iteration, replacement
//!   and read-only skipping are delegated to the host (which wraps the editor
//!   search service); this module only projects the [`FindBarStatus`] counter.
//! * `ct-ui` does not depend on gpui-rich, so every DTO here is a ct-ui-owned
//!   type: [`FindBarOptions`], [`FindDirection`], [`FindBarStatus`],
//!   [`FindScope`]. T9.5 maps these onto the editable pane's search methods.
//! * No GPUI type leaks into the display-free state; the GPUI view sits in the
//!   same file behind [`FindBarView`]. Real-window interaction evidence is
//!   collected by T9.5; headless tests drive the state machine and the mock
//!   host through the public free functions.
//!
//! Reserved / not implemented here: the all-matches dialog (`ShowAllMatches`)
//! returns an explicit unsupported message; it is not faked as a working panel.
//!
//! The view-facing items ([`FindBarView`], `open`, `refresh_status`, ...) are
//! consumed by T9.5 once the module is exported from `lib.rs`; until that
//! wiring lands the crate-root build sees them as dead code, so the module
//! carries a scoped `dead_code` allowance (no public API is withheld).
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, Div, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    Rgba, Styled, Window, div, px,
};

use crate::click_id::clickable;
use crate::find_dialog::FindAction;
use crate::i18n::I18n;
use crate::navigation::UiMessage;
use crate::theme::{Color, ShellColors};

// ---------------------------------------------------------------------------
// Own DTOs
// ---------------------------------------------------------------------------

/// Which panel the inline bar shows: plain find, or find + replace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindBarMode {
    /// Find only (Ctrl+F / Ctrl+Shift+F).
    Find,
    /// Find with the replacement row (Ctrl+H / Ctrl+Shift+H).
    Replace,
}

/// Which entry of the bar holds the text caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindBarFocus {
    /// Query entry.
    Query,
    /// Replacement entry (only meaningful in [`FindBarMode::Replace`]).
    Replacement,
}

/// Search scope requested by the opening command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindScope {
    /// Selected node and its subtree.
    Node,
    /// Whole document.
    AllNodes,
    /// Node names and tags (routed to the tree locate bar).
    NodeNames,
}

/// Match iteration direction (mirrors the editor `Direction`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindDirection {
    /// Next match (F3).
    Forward,
    /// Previous match (F4).
    Backward,
}

/// Bar-owned search options. This is a ct-ui projection of the editor/search
/// option set; the host maps it onto the engine options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FindBarOptions {
    /// Match case sensitivity (upstream `Match Case`).
    pub case_sensitive: bool,
    /// Regular expression mode (upstream `Regular Expression`). v1 keeps the
    /// deferred-option branch guarded in the host; the bar exposes the toggle
    /// but does not construct a deferred engine path itself.
    pub regex: bool,
}

impl Default for FindBarOptions {
    /// Upstream v1 defaults: case-insensitive, literal (regex off).
    fn default() -> Self {
        Self {
            case_sensitive: false,
            regex: false,
        }
    }
}

/// Match counter projection returned by the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct FindBarStatus {
    /// Current match index into the match list; `None` = not located.
    pub current: Option<usize>,
    /// Total matches in the current snapshot.
    pub total: usize,
}

impl FindBarStatus {
    /// Render the `current / total` counter label.
    ///
    /// `total == 0` renders `0 / 0`; a located index renders `index + 1 / total`;
    /// an unlocated snapshot renders `0 / total`.
    #[must_use]
    pub fn status_text(&self) -> String {
        if self.total == 0 {
            return "0 / 0".to_string();
        }
        match self.current {
            Some(index) => format!("{} / {}", index + 1, self.total),
            None => format!("0 / {}", self.total),
        }
    }
}

// ---------------------------------------------------------------------------
// Recognized keys (GPUI-event-free)
// ---------------------------------------------------------------------------

/// Keys the inline bar understands. Derived from the GPUI keystroke by
/// [`classify_key`]; the state machine never touches a GPUI type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindBarKey {
    /// Printable character typed into the focused entry (may be non-ASCII).
    Character(char),
    /// Delete the last character of the focused entry.
    Backspace,
    /// Delete the last character of the focused entry (Delete key).
    Delete,
    /// Move focus between query and replacement entries.
    Tab,
    /// Close the bar.
    Escape,
    /// Activate: next match (Find mode) or replace current + advance (Replace
    /// mode).
    Enter,
    /// Activate in the previous direction.
    ShiftEnter,
    /// Next match (F3).
    F3,
    /// Previous match (F4).
    F4,
    /// Replace current match and advance (F6).
    F6,
    /// Chord the bar does not own (Ctrl/Alt/Super/Function): leave to the shell.
    Ignored,
}

/// Classify a GPUI keystroke into a [`FindBarKey`].
///
/// `key` is the keystroke key name; `key_char` the printable character if any.
/// Modifiers are split out so the pure state layer stays GPUI-free.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn classify_key(
    key: &str,
    key_char: &Option<String>,
    shift: bool,
    control: bool,
    alt: bool,
    platform: bool,
    function: bool,
) -> FindBarKey {
    if control || alt || platform || function {
        return FindBarKey::Ignored;
    }
    match key {
        "escape" => FindBarKey::Escape,
        "tab" | "iso_left_tab" => FindBarKey::Tab,
        "enter" | "kp_enter" => {
            if shift {
                FindBarKey::ShiftEnter
            } else {
                FindBarKey::Enter
            }
        }
        "backspace" => FindBarKey::Backspace,
        "delete" => FindBarKey::Delete,
        "f3" => FindBarKey::F3,
        "f4" => FindBarKey::F4,
        "f6" => FindBarKey::F6,
        _ => {
            if let Some(ch) = key_char.as_ref().and_then(|value| value.chars().next()) {
                FindBarKey::Character(ch)
            } else {
                FindBarKey::Ignored
            }
        }
    }
}

/// Host action produced by applying a key to the state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindBarEffect {
    /// Nothing to dispatch.
    None,
    /// A printable character was inserted into the focused entry.
    Insert(char),
    /// The last character was removed from the focused entry.
    Backspace,
    /// Focus moved between the two entries.
    SwitchFocus,
    /// The bar was closed.
    Close,
    /// Iterate to the next match.
    FindForward,
    /// Iterate to the previous match.
    FindBackward,
    /// Replace the current match and advance.
    ReplaceCurrent,
}

// ---------------------------------------------------------------------------
// FindBarState
// ---------------------------------------------------------------------------

/// Display-free inline bar state (spec §4.3).
///
/// The state owns buffers, focus, options, scope, the projected counter and
/// the last error; the host performs every real search/replace operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindBarState {
    /// Whether the bar is mounted/visible.
    pub open: bool,
    /// Find or Replace panel.
    pub mode: FindBarMode,
    /// Focused entry.
    pub focus: FindBarFocus,
    /// Opening command scope.
    pub scope: FindScope,
    /// Query entry text.
    pub query: String,
    /// Replacement entry text.
    pub replacement: String,
    /// Option snapshot.
    pub options: FindBarOptions,
    /// Last projected counter from the host.
    pub status: FindBarStatus,
    /// Last host/session error surfaced in the bar.
    pub error: Option<UiMessage>,
}

impl Default for FindBarState {
    fn default() -> Self {
        Self {
            open: false,
            mode: FindBarMode::Find,
            focus: FindBarFocus::Query,
            scope: FindScope::Node,
            query: String::new(),
            replacement: String::new(),
            options: FindBarOptions::default(),
            status: FindBarStatus::default(),
            error: None,
        }
    }
}

impl FindBarState {
    /// A closed bar with retained defaults.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Open the bar in `mode`/`scope`, focusing the query entry.
    ///
    /// The replacement buffer and option snapshot are retained across open /
    /// close cycles (FR-20). A non-empty `initial_query` replaces the query;
    /// an empty one keeps the retained query. The error and the previous
    /// counter are cleared until the host reports a fresh snapshot.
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
    }

    /// Close the bar. Buffers and options survive; the counter and error clear.
    pub fn close(&mut self) {
        self.open = false;
        self.error = None;
        self.status = FindBarStatus::default();
    }

    /// Replace the query buffer.
    pub fn set_query(&mut self, query: &str) {
        self.query = query.to_owned();
    }

    /// Replace the replacement buffer.
    pub fn set_replacement(&mut self, replacement: &str) {
        self.replacement = replacement.to_owned();
    }

    /// Toggle the case-sensitivity option.
    pub fn toggle_case(&mut self) {
        self.options.case_sensitive = !self.options.case_sensitive;
    }

    /// Toggle the regular-expression option.
    pub fn toggle_regex(&mut self) {
        self.options.regex = !self.options.regex;
    }

    /// Whether the query may be submitted (empty query disables OK, aligned
    /// `ct_dialogs_find.cc:137`).
    #[must_use]
    pub fn can_submit(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// Whether a replace action may submit. The replacement entry itself may
    /// be empty; the non-empty query guard applies identically.
    #[must_use]
    pub fn can_replace(&self) -> bool {
        self.can_submit()
    }

    /// Projected counter label.
    #[must_use]
    pub fn status_text(&self) -> String {
        self.status.status_text()
    }

    /// Record a host-reported counter; clears a previous error on success.
    pub fn set_status(&mut self, status: FindBarStatus) {
        self.status = status;
        self.error = None;
    }

    /// Record a host/session error shown inside the bar.
    pub fn set_error(&mut self, message: UiMessage) {
        self.error = Some(message);
    }

    /// Clear the recorded error.
    pub fn clear_error(&mut self) {
        self.error = None;
    }

    /// Insert a character into the focused entry. In Find mode the replacement
    /// entry is not reachable, so focus is forced back to the query.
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

    /// Toggle between query and replacement entries; no-op in Find mode.
    pub fn switch_focus(&mut self) {
        if self.mode != FindBarMode::Replace {
            return;
        }
        self.focus = match self.focus {
            FindBarFocus::Query => FindBarFocus::Replacement,
            FindBarFocus::Replacement => FindBarFocus::Query,
        };
    }

    /// Apply a recognized key to the state and return the host action the view
    /// must dispatch. Buffer mutations happen here; host calls happen in
    /// [`run_effect`] so tests can assert both.
    pub fn apply_key(&mut self, key: FindBarKey) -> FindBarEffect {
        if !self.open {
            return FindBarEffect::None;
        }
        match key {
            FindBarKey::Escape => {
                self.close();
                FindBarEffect::Close
            }
            FindBarKey::Tab => {
                self.switch_focus();
                FindBarEffect::SwitchFocus
            }
            FindBarKey::Enter => match self.mode {
                FindBarMode::Find => FindBarEffect::FindForward,
                FindBarMode::Replace => FindBarEffect::ReplaceCurrent,
            },
            FindBarKey::ShiftEnter => FindBarEffect::FindBackward,
            FindBarKey::F3 => FindBarEffect::FindForward,
            FindBarKey::F4 => FindBarEffect::FindBackward,
            FindBarKey::F6 => FindBarEffect::ReplaceCurrent,
            FindBarKey::Backspace | FindBarKey::Delete => {
                self.backspace();
                FindBarEffect::Backspace
            }
            FindBarKey::Character(ch) => {
                self.insert_char(ch);
                FindBarEffect::Insert(ch)
            }
            FindBarKey::Ignored => FindBarEffect::None,
        }
    }
}

// ---------------------------------------------------------------------------
// Host adapter
// ---------------------------------------------------------------------------

/// Adapter the shell (T9.5) implements over the current editable view.
///
/// All match semantics — snapshot, iteration, read-only skipping, replacement
/// accounting — live behind this trait; the bar only projects the returned
/// [`FindBarStatus`]. The trait returns [`UiMessage`] on failure and never
/// panics.
pub trait FindBarHost {
    /// Run a fresh search with the current query/options and locate the first
    /// match in the requested direction.
    fn find(
        &mut self,
        query: &str,
        options: FindBarOptions,
        direction: FindDirection,
    ) -> Result<FindBarStatus, UiMessage>;

    /// Iterate to the next match.
    fn find_next(&mut self) -> Result<FindBarStatus, UiMessage>;

    /// Iterate to the previous match.
    fn find_previous(&mut self) -> Result<FindBarStatus, UiMessage>;

    /// Replace the current match and advance to the following one.
    fn replace_current(&mut self, replacement: &str) -> Result<FindBarStatus, UiMessage>;

    /// Replace every match in the current scope.
    fn replace_all(&mut self, replacement: &str) -> Result<FindBarStatus, UiMessage>;

    /// Current counter snapshot kept by the host.
    fn status(&self) -> FindBarStatus;

    /// Notify the host the bar was closed (focus returns to the editor).
    fn close(&mut self);

    /// Route a node-name/tag search to the tree locate bar. Defaults to an
    /// unsupported message; hosts without a tree locate panel keep this outlet.
    fn open_tree_locate(&mut self, _query: &str) -> Result<(), UiMessage> {
        Err(UiMessage::warning(
            "Tree locate is not supported by this host.".to_owned(),
        ))
    }
}

/// Dispatch a state-derived effect to the host and project the result back into
/// the state. On success the host counter replaces the state counter and the
/// error clears; on failure the error is recorded and the previous counter
/// stays untouched.
///
/// Record a host failure in the bar state before propagating it to the shell.
fn record_err(state: &mut FindBarState, err: UiMessage) -> UiMessage {
    state.set_error(err.clone());
    err
}

/// The empty-query guard mirrors the disabled OK button: a find/iterate/replace
/// action with a blank query records a warning instead of reaching the host.
pub fn run_effect(
    state: &mut FindBarState,
    effect: FindBarEffect,
    host: &mut dyn FindBarHost,
) -> Result<FindBarStatus, UiMessage> {
    match effect {
        FindBarEffect::None => Ok(host.status()),
        FindBarEffect::Insert(_) | FindBarEffect::Backspace | FindBarEffect::SwitchFocus => {
            Ok(host.status())
        }
        FindBarEffect::Close => {
            state.close();
            host.close();
            Ok(FindBarStatus::default())
        }
        FindBarEffect::FindForward => {
            if !state.can_submit() {
                let msg = UiMessage::warning("The search query is empty.".to_owned());
                state.set_error(msg.clone());
                return Err(msg);
            }
            let status = host.find_next().map_err(|e| record_err(state, e))?;
            state.set_status(status);
            Ok(status)
        }
        FindBarEffect::FindBackward => {
            if !state.can_submit() {
                let msg = UiMessage::warning("The search query is empty.".to_owned());
                state.set_error(msg.clone());
                return Err(msg);
            }
            let status = host.find_previous().map_err(|e| record_err(state, e))?;
            state.set_status(status);
            Ok(status)
        }
        FindBarEffect::ReplaceCurrent => {
            if !state.can_replace() {
                let msg = UiMessage::warning("The search query is empty.".to_owned());
                state.set_error(msg.clone());
                return Err(msg);
            }
            let status = host
                .replace_current(&state.replacement)
                .map_err(|e| record_err(state, e))?;
            state.set_status(status);
            Ok(status)
        }
    }
}

/// Dispatch a registry-derived [`FindAction`] to the host.
///
/// Open actions set the bar state before invoking the host; iteration/replace
/// actions delegate to the current snapshot. `ShowAllMatches` is reserved for
/// the later all-matches dialog (M11) and returns an explicit unsupported
/// message rather than pretending the panel exists.
pub fn apply_action(
    state: &mut FindBarState,
    action: FindAction,
    host: &mut dyn FindBarHost,
) -> Result<FindBarStatus, UiMessage> {
    match action {
        FindAction::OpenInNode => {
            let query = state.query.clone();
            state.open_in(FindBarMode::Find, FindScope::Node, &query);
            run_open_search(state, host, FindDirection::Forward)
        }
        FindAction::OpenInAllNodes => {
            let query = state.query.clone();
            state.open_in(FindBarMode::Find, FindScope::AllNodes, &query);
            run_open_search(state, host, FindDirection::Forward)
        }
        FindAction::OpenInNodeNames => {
            let query = state.query.clone();
            state.open_in(FindBarMode::Find, FindScope::NodeNames, &query);
            host.open_tree_locate(&query)
                .map_err(|e| record_err(state, e))?;
            Ok(host.status())
        }
        FindAction::Next => {
            if !state.can_submit() {
                let msg = UiMessage::warning("The search query is empty.".to_owned());
                state.set_error(msg.clone());
                return Err(msg);
            }
            let status = host.find_next().map_err(|e| record_err(state, e))?;
            state.set_status(status);
            Ok(status)
        }
        FindAction::Previous => {
            if !state.can_submit() {
                let msg = UiMessage::warning("The search query is empty.".to_owned());
                state.set_error(msg.clone());
                return Err(msg);
            }
            let status = host.find_previous().map_err(|e| record_err(state, e))?;
            state.set_status(status);
            Ok(status)
        }
        FindAction::ReplaceInNode => {
            let query = state.query.clone();
            state.open_in(FindBarMode::Replace, FindScope::Node, &query);
            run_open_search(state, host, FindDirection::Forward)
        }
        FindAction::ReplaceInAllNodes => {
            let query = state.query.clone();
            state.open_in(FindBarMode::Replace, FindScope::AllNodes, &query);
            run_open_search(state, host, FindDirection::Forward)
        }
        FindAction::ReplaceAgain => {
            if !state.can_replace() {
                let msg = UiMessage::warning("The search query is empty.".to_owned());
                state.set_error(msg.clone());
                return Err(msg);
            }
            let status = host
                .replace_current(&state.replacement)
                .map_err(|e| record_err(state, e))?;
            state.set_status(status);
            Ok(status)
        }
        FindAction::ShowAllMatches => {
            let msg = UiMessage::error(
                "The all-matches dialog is not implemented in this version.".to_owned(),
            );
            state.set_error(msg.clone());
            Err(msg)
        }
    }
}

/// Fresh search after an open action; shared by the four open variants.
fn run_open_search(
    state: &mut FindBarState,
    host: &mut dyn FindBarHost,
    direction: FindDirection,
) -> Result<FindBarStatus, UiMessage> {
    if !state.can_submit() {
        let msg = UiMessage::warning("The search query is empty.".to_owned());
        state.set_error(msg.clone());
        return Err(msg);
    }
    let status = host
        .find(&state.query, state.options, direction)
        .map_err(|e| record_err(state, e))?;
    state.set_status(status);
    Ok(status)
}

// ---------------------------------------------------------------------------
// Tree locate bar (Ctrl+T): pure state + key mapping
// ---------------------------------------------------------------------------

/// Adapter for the tree sidebar filter/locate (T9.2 `TreeFilter` + reveal).
///
/// Matching and ancestor-chain projection live in the tree layer; this trait
/// only exposes the filter/locate outlets the locate bar drives.
pub trait TreeLocateHost {
    /// Push the current locate buffer as the tree filter.
    fn set_filter(&mut self, query: &str);
    /// Remove the active tree filter.
    fn clear_filter(&mut self);
    /// Reveal and select the first filtered match.
    fn locate_first(&mut self);
}

/// Outcome of a locate-bar key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeLocateEffect {
    /// Nothing to dispatch.
    None,
    /// A printable character was inserted into the buffer.
    Insert(char),
    /// The last character was removed.
    Backspace,
    /// Submit the filter and locate the first match.
    Submit,
    /// Close and clear the filter.
    Cancel,
}

/// Pure state/key mapping for the node-name locate bar.
///
/// The buffer is local until [`TreeLocateBar::submit`]; the matching algorithm
/// is the T9.2 `TreeFilter`, not this module.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TreeLocateBar {
    /// Whether the locate bar is open.
    pub open: bool,
    /// Current locate buffer.
    pub query: String,
}

impl TreeLocateBar {
    /// A closed locate bar.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Open the bar with an initial buffer (retained query allowed).
    pub fn open(&mut self, initial: &str) {
        self.open = true;
        if !initial.is_empty() {
            self.query = initial.to_owned();
        }
    }

    /// Close without touching the host (the cancel path clears the filter).
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Insert a character into the buffer.
    pub fn insert_char(&mut self, ch: char) {
        self.query.push(ch);
    }

    /// Remove the last character from the buffer.
    pub fn backspace(&mut self) {
        self.query.pop();
    }

    /// Apply a recognized key; returns the effect to dispatch to the host.
    pub fn apply_key(&mut self, key: FindBarKey) -> TreeLocateEffect {
        if !self.open {
            return TreeLocateEffect::None;
        }
        match key {
            FindBarKey::Escape => TreeLocateEffect::Cancel,
            FindBarKey::Enter => TreeLocateEffect::Submit,
            FindBarKey::Backspace | FindBarKey::Delete => {
                self.backspace();
                TreeLocateEffect::Backspace
            }
            FindBarKey::Character(ch) => {
                self.insert_char(ch);
                TreeLocateEffect::Insert(ch)
            }
            FindBarKey::Tab
            | FindBarKey::ShiftEnter
            | FindBarKey::F3
            | FindBarKey::F4
            | FindBarKey::F6
            | FindBarKey::Ignored => TreeLocateEffect::None,
        }
    }

    /// Enter: push the filter to the tree and locate the first match.
    pub fn submit(&mut self, host: &mut dyn TreeLocateHost) {
        host.set_filter(&self.query);
        host.locate_first();
    }

    /// Escape: close the bar and clear the tree filter.
    pub fn cancel(&mut self, host: &mut dyn TreeLocateHost) {
        self.close();
        host.clear_filter();
    }
}

// ---------------------------------------------------------------------------
// GPUI view
// ---------------------------------------------------------------------------

/// Shared RGBA conversion from the shell color pair.
fn rgba(color: Color, alpha: f32) -> Rgba {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: alpha,
    }
}

/// GPUI inline find/replace bar.
///
/// The view holds the display-free [`FindBarState`] and the host adapter behind
/// a single-threaded `Rc<RefCell<...>>` (GPUI entities are single-threaded;
/// no `unsafe`, no cross-thread sharing). The shell (T9.5) constructs it with
/// `cx.new(...)`, opens it from the find/replace commands and forwards root
/// key events to [`FindBarView::handle_key`] while it is open.
pub struct FindBarView {
    state: FindBarState,
    host: Rc<RefCell<Box<dyn FindBarHost>>>,
    colors: ShellColors,
    i18n: I18n,
}

impl FindBarView {
    /// Construct the view over an injected host.
    pub fn new(host: Rc<RefCell<Box<dyn FindBarHost>>>, colors: ShellColors, i18n: I18n) -> Self {
        Self {
            state: FindBarState::new(),
            host,
            colors,
            i18n,
        }
    }

    /// Read-only access to the bar state (tests / shell inspection).
    #[must_use]
    pub fn state(&self) -> &FindBarState {
        &self.state
    }

    /// Open the bar in the requested mode/scope and run the initial search.
    pub fn open(
        &mut self,
        mode: FindBarMode,
        scope: FindScope,
        initial_query: &str,
        cx: &mut Context<Self>,
    ) {
        self.state.open_in(mode, scope, initial_query);
        let action = match mode {
            FindBarMode::Find => match scope {
                FindScope::Node => FindAction::OpenInNode,
                FindScope::AllNodes => FindAction::OpenInAllNodes,
                FindScope::NodeNames => FindAction::OpenInNodeNames,
            },
            FindBarMode::Replace => match scope {
                FindScope::Node => FindAction::ReplaceInNode,
                FindScope::AllNodes => FindAction::ReplaceInAllNodes,
                FindScope::NodeNames => FindAction::ReplaceInNode,
            },
        };
        let mut host = self.host.borrow_mut();
        let _ = apply_action(&mut self.state, action, &mut **host);
        cx.notify();
    }

    /// Close the bar and notify the host that focus returns to the editor.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.state.close();
        self.host.borrow_mut().close();
        cx.notify();
    }

    /// Re-read the counter from the host (called after host-side document /
    /// selection changes).
    pub fn refresh_status(&mut self, cx: &mut Context<Self>) {
        self.state.status = self.host.borrow().status();
        cx.notify();
    }

    /// Public root key forward entry.
    ///
    /// GPUI does not deliver key events to a child view that has not taken
    /// focus, so the shell root forwards keystrokes here while the bar is
    /// open. Chords the bar does not own fall through to the shell.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = classify_key(
            &keystroke.key,
            &keystroke.key_char,
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
            keystroke.modifiers.function,
        );
        let effect = self.state.apply_key(key);
        let mut host = self.host.borrow_mut();
        let _ = run_effect(&mut self.state, effect, &mut **host);
        cx.notify();
    }

    /// Dispatch a registry action from the shell command layer.
    pub fn dispatch_action(&mut self, action: FindAction, cx: &mut Context<Self>) {
        let mut host = self.host.borrow_mut();
        let _ = apply_action(&mut self.state, action, &mut **host);
        cx.notify();
    }

    // -- Render helpers ------------------------------------------------------

    fn entry_text(&self, text: &str, placeholder: &str) -> String {
        if text.is_empty() {
            self.i18n.tr(placeholder)
        } else {
            text.to_owned()
        }
    }

    fn render_entry(
        &self,
        text: &str,
        placeholder: &str,
        fg: Rgba,
        dimmed: Rgba,
        focused: bool,
    ) -> Div {
        let shown = self.entry_text(text, placeholder);
        let color = if text.is_empty() { dimmed } else { fg };
        let mut entry = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .px(px(6.0))
            .py(px(3.0))
            .text_color(color)
            .child(shown);
        if focused {
            entry = entry.child(div().child("|").text_color(fg));
        }
        entry
    }

    fn render_button(
        &self,
        label: &str,
        enabled: bool,
        entity: &Entity<Self>,
        on_click: fn(&mut Self, &mut Context<Self>),
    ) -> Div {
        let alpha = if enabled { 1.0 } else { 0.45 };
        let fg = rgba(self.colors.foreground, alpha);
        let label_text = self.i18n.tr(label);
        let entity = entity.clone();
        let mut button = clickable(
            div()
                .px(px(6.0))
                .py(px(3.0))
                .text_color(fg)
                .child(label_text),
            format!("find-bar-button:{label}"),
        );
        button.interactivity().on_click(move |_event, _window, cx| {
            entity.update(cx, on_click);
        });
        button
    }
}

impl Render for FindBarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.state.open {
            return div();
        }

        let fg = rgba(self.colors.foreground, 1.0);
        let bg = rgba(self.colors.background, 1.0);
        let border = rgba(self.colors.foreground, 0.25);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let muted = rgba(self.colors.foreground, 0.55);

        let entity = cx.entity().clone();

        // Query entry.
        let query_entry = self.render_entry(
            &self.state.query,
            "Find",
            fg,
            dimmed,
            self.state.focus == FindBarFocus::Query,
        );

        // Replacement entry (Replace mode only).
        let replacement_entry = if self.state.mode == FindBarMode::Replace {
            Some(self.render_entry(
                &self.state.replacement,
                "Replace with",
                fg,
                dimmed,
                self.state.focus == FindBarFocus::Replacement,
            ))
        } else {
            None
        };

        // Counter / error line.
        let status_label = match &self.state.error {
            Some(message) => message.text.clone(),
            None => self.state.status_text(),
        };
        let status_color = if self.state.error.is_some() {
            rgba(self.colors.foreground, 0.85)
        } else {
            muted
        };

        let can_submit = self.state.can_submit();
        let can_replace = self.state.can_replace();

        let case_button = self.render_button("Match Case", true, &entity, |view, cx| {
            view.state.toggle_case();
            cx.notify();
        });
        let regex_button = self.render_button("Regular Expression", true, &entity, |view, cx| {
            view.state.toggle_regex();
            cx.notify();
        });
        let prev_button = self.render_button("Find Previous", can_submit, &entity, |view, cx| {
            view.dispatch_action(FindAction::Previous, cx);
        });
        let next_button = self.render_button("Find Next", can_submit, &entity, |view, cx| {
            view.dispatch_action(FindAction::Next, cx);
        });
        let replace_button = self.render_button("Replace", can_replace, &entity, |view, cx| {
            view.dispatch_action(FindAction::ReplaceAgain, cx);
        });
        let replace_all_button =
            self.render_button("Replace All", can_replace, &entity, |view, cx| {
                let mut host = view.host.borrow_mut();
                let _ = replace_all(&mut view.state, &mut **host);
                cx.notify();
            });
        let close_button = self.render_button("Close", true, &entity, |view, cx| {
            view.close(cx);
        });

        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .px(px(10.0))
            .py(px(6.0))
            .bg(bg)
            .border_1()
            .border_color(border)
            .child(query_entry);

        if let Some(replacement) = replacement_entry {
            row = row.child(replacement);
        }

        row = row
            .child(div().child(status_label).text_color(status_color))
            .child(case_button)
            .child(regex_button)
            .child(prev_button)
            .child(next_button);

        if self.state.mode == FindBarMode::Replace {
            row = row.child(replace_button).child(replace_all_button);
        }

        row.child(close_button)
    }
}

/// Replace-all dispatch: shared by the view's Replace All button. The
/// `FindAction` enum has no replace-all variant yet; the shell routes the
/// button through this free function.
pub fn replace_all(
    state: &mut FindBarState,
    host: &mut dyn FindBarHost,
) -> Result<FindBarStatus, UiMessage> {
    if !state.can_replace() {
        let msg = UiMessage::warning("The search query is empty.".to_owned());
        state.set_error(msg.clone());
        return Err(msg);
    }
    let status = host
        .replace_all(&state.replacement)
        .map_err(|e| record_err(state, e))?;
    state.set_status(status);
    Ok(status)
}
