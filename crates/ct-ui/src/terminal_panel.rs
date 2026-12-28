//! T6.4 terminal panel placeholder (D3 degradation).
//!
//! Per `docs/rust/spikes/terminal-panel.md`, the offline environment has no
//! GPUI terminal widget and no cached `vt100` / `portable-pty` crate, so v1
//! ships a pure-logic placeholder only: panel visibility state, a config
//! snapshot, the fixed title and a degraded status hint. The module holds no
//! GPUI entity handle, spawns no subprocess, opens no PTY, and performs no
//! filesystem or network access. Real terminal rendering, PTY lifecycle and
//! copy/paste/reset actions are deferred to a later task (OBS-01..04).
//!
//! Config keys follow `docs/rust/spec/config-keys.md`: `vte_visible`
//! (`[state]`), `codexec_vte` / `vte_shell` (`[editor]`), `vte_font`
//! (`[fonts]`), `custom_codexec_term` (`[codexec_term]`).

use ct_storage::config::ConfigFile;

/// Fixed panel title, aligned with the upstream "Terminal" window label.
pub const PANEL_TITLE: &str = "Terminal";

/// Placeholder shell path when `vte_shell` is absent (upstream default is
/// `/bin/bash`; this placeholder does not spawn anything, D-T6.4-01).
pub const DEFAULT_SHELL: &str = "bash";

/// Placeholder terminal font description when `vte_font` is absent.
pub const DEFAULT_FONT: &str = "Monospace 10";

/// Hint shown while the panel is in the degraded (non-functional) state.
const DEGRADED_HINT: &str = "Terminal panel unavailable in this build";

/// Terminal panel configuration snapshot read from an existing config layer.
///
/// The snapshot never parses `config.cfg` itself; callers hand it a parsed
/// [`ConfigFile`] from the storage config layer. Missing keys keep the Linux
/// GA defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalPanelConfig {
    /// Shell path (`vte_shell`); unused until a real PTY lands.
    pub shell: String,
    /// Terminal font description (`vte_font`); unused until rendering lands.
    pub font: String,
    /// Whether code-execution results are posted to the terminal panel
    /// (`codexec_vte`); wired to the T6.3 state machine later (OBS-04).
    pub codexec_vte: bool,
    /// Custom external terminal command/path (`custom_codexec_term`).
    pub custom_term: String,
}

impl Default for TerminalPanelConfig {
    fn default() -> Self {
        Self {
            shell: DEFAULT_SHELL.to_string(),
            font: DEFAULT_FONT.to_string(),
            codexec_vte: true,
            custom_term: String::new(),
        }
    }
}

impl TerminalPanelConfig {
    /// Build the snapshot from a parsed config file.
    pub fn from_file(file: &ConfigFile) -> Self {
        let raw = file.raw();
        Self {
            shell: raw
                .get_string("editor", "vte_shell")
                .map(str::to_string)
                .unwrap_or_else(|| DEFAULT_SHELL.to_string()),
            font: raw
                .get_string("fonts", "vte_font")
                .map(str::to_string)
                .unwrap_or_else(|| DEFAULT_FONT.to_string()),
            codexec_vte: raw.get_bool_or("editor", "codexec_vte", true),
            custom_term: raw
                .get_string("codexec_term", "custom_codexec_term")
                .map(str::to_string)
                .unwrap_or_default(),
        }
    }
}

/// Visibility state of the terminal panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TerminalPanelState {
    /// Whether the panel is shown (`vte_visible`).
    pub visible: bool,
    /// Whether the panel is detached from the main window; reserved for a
    /// later detached-window implementation.
    pub detached: bool,
}

impl TerminalPanelState {
    /// Create a state with the given visibility; detached defaults to `false`.
    pub fn new(visible: bool) -> Self {
        Self {
            visible,
            detached: false,
        }
    }

    /// Flip the visibility between shown and hidden.
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }

    /// Set the visibility explicitly.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }
}

/// Outcome of a command submitted to the panel.
///
/// v1 only carries the degraded variant: the command is not fed to any PTY.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalDispatch {
    /// The build has no terminal backend; the command is dropped.
    NotSupported,
}

/// Pure-logic placeholder terminal panel (no GPUI types, no process).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalPanel {
    state: TerminalPanelState,
    config: TerminalPanelConfig,
}

impl TerminalPanel {
    /// Create the panel. The initial visibility comes from `vte_visible`
    /// (`[state]`); the config snapshot is provided by the caller.
    pub fn new(visible: bool, config: TerminalPanelConfig) -> Self {
        Self {
            state: TerminalPanelState::new(visible),
            config,
        }
    }

    /// Current visibility state.
    pub fn state(&self) -> &TerminalPanelState {
        &self.state
    }

    /// Configuration snapshot in use.
    pub fn config(&self) -> &TerminalPanelConfig {
        &self.config
    }

    /// Flip the panel between shown and hidden.
    pub fn toggle(&mut self) {
        self.state.toggle();
    }

    /// Set the visibility explicitly.
    pub fn set_visible(&mut self, visible: bool) {
        self.state.set_visible(visible);
    }

    /// Fixed panel title.
    pub fn title(&self) -> &str {
        PANEL_TITLE
    }

    /// Status hint for the degraded build; there is no real output stream.
    pub fn status_hint(&self) -> String {
        DEGRADED_HINT.to_string()
    }

    /// Placeholder command submission. v1 always returns
    /// [`TerminalDispatch::NotSupported`]; the command is neither fed to a
    /// PTY nor spawned.
    pub fn exec_command(&self, _cmd: &str) -> TerminalDispatch {
        TerminalDispatch::NotSupported
    }
}
