//! Window title derivation for the main shell (display-free).
//!
//! Mirrors upstream `CtMainWin::window_title_update`
//! (`ct_main_win_file.cc:29-102`):
//!
//! 1. `"*"` prefix when the active document is save-needed;
//! 2. persisted file name, followed by the directory segment when the
//!    `win_title_doc_dir` config is on;
//! 3. brand label + application version;
//! 4. optional menubar-hidden shortcut hint (deferred to the T8.6 shortcut
//!    wiring).
//!
//! The dirty flag is read from [`DocumentLifecycle`]; the title text itself
//! is never parsed back to infer dirty state (upstream comment at
//! `ct_main_win_file.cc:34`). This module owns no GPUI type: the shell owns
//! the [`ShellState`], and T8.6 attaches the real title bar view behind the
//! reserved window slot.

use std::path::Path;

use ct_storage::config::ConfigFile;

use crate::lifecycle::DocumentLifecycle;
use crate::shell_state::ShellState;

/// Centralized title-bar label constants; the msgid is translated through
/// [`crate::i18n::I18n`].
mod labels {
    pub const SHOW_MENUBAR: &str = "Show Menubar:";
}

/// Title-bar configuration snapshot (`misc` group, config-keys `win_title_doc_dir`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleConfig {
    /// Include the document directory in the title (`win_title_doc_dir`,
    /// upstream default `true`).
    pub show_doc_dir: bool,
}

impl Default for TitleConfig {
    fn default() -> Self {
        Self { show_doc_dir: true }
    }
}

impl TitleConfig {
    /// Build the snapshot from a parsed config file; a missing key falls back
    /// to the Linux GA default.
    pub fn from_file(file: &ConfigFile) -> Self {
        Self {
            show_doc_dir: file.raw().get_bool_or("misc", "win_title_doc_dir", true),
        }
    }
}

/// Brand strings rendered after the document segment.
///
/// Injected so the model stays headless-testable; defaults mirror upstream
/// `CherryTree <CT_VERSION>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleBrand {
    /// Brand label, e.g. `CherryTree`.
    pub label: String,
    /// Application version, e.g. `0.1.0`.
    pub version: String,
}

impl Default for TitleBrand {
    fn default() -> Self {
        Self {
            label: "CherryTree".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

/// Menubar visibility plus the resolved `toggle_show_menubar` shortcut.
///
/// Upstream appends ` - Show Menubar: <shortcut>` when the menubar is hidden.
/// The shortcut resolution is wired by T8.6; pass [`None`](Option::None) to
/// defer that segment instead of faking a key label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenubarHint {
    /// Whether the menubar is visible (`menubar_visible`).
    pub visible: bool,
    /// Resolved `toggle_show_menubar` shortcut; `None` defers the hint segment.
    pub shortcut: Option<String>,
}

impl Default for MenubarHint {
    fn default() -> Self {
        Self {
            visible: true,
            shortcut: None,
        }
    }
}

/// File name component of the persisted path, lossy on non-UTF-8 bytes.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Directory component of the persisted path (parent directory), lossy on
/// non-UTF-8 bytes. An empty parent (root or bare file name) yields an empty
/// string so the directory segment is skipped.
fn file_dir(path: &Path) -> String {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_string_lossy().into_owned(),
        _ => String::new(),
    }
}

/// Compose the title with a label resolver injected.
fn compose(
    lifecycle: &DocumentLifecycle,
    config: &TitleConfig,
    brand: &TitleBrand,
    menubar: &MenubarHint,
    resolve: &dyn Fn(&str) -> String,
) -> String {
    let mut title = String::new();

    // 1. Dirty prefix (`*` when save-needed; "" otherwise).
    title.push_str(lifecycle.title_prefix());

    // 2. File name, then optional directory segment, each followed by " - ".
    if let Some(path) = lifecycle.path() {
        let name = file_name(path);
        if !name.is_empty() {
            title.push_str(&name);
            title.push_str(" - ");
            if config.show_doc_dir {
                let dir = file_dir(path);
                if !dir.is_empty() {
                    title.push_str(&dir);
                    title.push_str(" - ");
                }
            }
        }
    }

    // 3. Brand label + version.
    title.push_str(&brand.label);
    title.push(' ');
    title.push_str(&brand.version);

    // 4. Menubar-hidden shortcut hint (deferred shortcut resolution).
    if !menubar.visible
        && let Some(shortcut) = menubar.shortcut.as_deref()
    {
        title.push_str(" - ");
        title.push_str(&resolve(labels::SHOW_MENUBAR));
        title.push(' ');
        title.push_str(shortcut);
    }

    title
}

/// Compose the window title with English msgid labels (identity fallback).
pub fn window_title(
    lifecycle: &DocumentLifecycle,
    config: &TitleConfig,
    brand: &TitleBrand,
    menubar: &MenubarHint,
) -> String {
    compose(lifecycle, config, brand, menubar, &|msgid| msgid.to_owned())
}

/// Compose the window title with labels resolved through the given i18n
/// context; missing translations fall back to the English msgid.
pub fn window_title_localized(
    lifecycle: &DocumentLifecycle,
    config: &TitleConfig,
    brand: &TitleBrand,
    menubar: &MenubarHint,
    i18n: &crate::i18n::I18n,
) -> String {
    compose(lifecycle, config, brand, menubar, &|msgid| i18n.tr(msgid))
}

/// Compose the window title straight from the shell state.
///
/// Reads the lifecycle (dirty flag + persisted path) and the menubar visibility
/// from [`ShellState`]; the shortcut label is supplied by the caller once T8.6
/// resolves `toggle_show_menubar`.
pub fn window_title_for_state(
    state: &ShellState,
    config: &TitleConfig,
    brand: &TitleBrand,
    shortcut: Option<String>,
) -> String {
    let menubar = MenubarHint {
        visible: state.visibility.menubar,
        shortcut,
    };
    window_title(state.lifecycle(), config, brand, &menubar)
}
