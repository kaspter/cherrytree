//! T4.1 shell entrypoint (T4.4 integration: optional document loader).
//!
//! Loads startup configuration (or defaults), builds the pure registries,
//! resolves the active theme colors, opens the GPUI main window and runs the
//! platform loop. Construction failures are reported on stderr with a
//! diagnostic message and a non-zero exit code; the boot path never panics.
//!
//! Environment:
//! - `CT_CONFIG_PATH`: optional path to a `config.cfg` (defaults: no file).
//! - `CT_UI_DOCUMENT`: optional document to load; the first positional
//!   argument is used when the variable is unset. `.ctb` / `.ctd` files and a
//!   multifile directory are supported. A missing or unsupported file exits
//!   non-zero instead of panicking; unset keeps the T4.1 empty-window behavior.
//! - `CT_UI_SMOKE_SECONDS`: handled by the smoke script; the binary itself keeps
//!   running until the window/process is terminated.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ct_core::Document;
use ct_storage::config::ConfigFile;
use ct_ui::app::{APP_NAME, ShellApp, spawn_shell_with_document};
use ct_ui::commands::CommandRegistry;
use ct_ui::config::UiConfig;
use ct_ui::navigation::LinkConfig;
use ct_ui::shell_state::ShellState;
use ct_ui::statusbar::StatusbarConfig;
use ct_ui::theme::ThemeRegistry;
use gpui_kit::{App, Focusable, open_window};

/// Resolve the document path from `CT_UI_DOCUMENT` or the first positional arg.
fn document_path() -> Option<PathBuf> {
    std::env::var_os("CT_UI_DOCUMENT")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::args().nth(1).map(PathBuf::from))
}

/// Load a `.ctb` / `.ctd` file or a multifile directory into a [`Document`].
fn load_document(path: &Path) -> Result<Document, String> {
    if !path.exists() {
        return Err(format!("Document not found: {}", path.display()));
    }
    if path.is_dir() {
        return Ok(ct_storage::multifile::load_multifile(path)
            .map_err(|err| err.to_string())?
            .document);
    }
    match path.extension().and_then(|value| value.to_str()) {
        Some("ctb") => Ok(ct_storage::ctb::load_ctb(path)
            .map_err(|err| err.to_string())?
            .document),
        Some("ctd") => Ok(ct_storage::ctd::load_ctd(path)
            .map_err(|err| err.to_string())?
            .document),
        Some(other) => Err(format!(
            "Unsupported document type '.{other}': {}",
            path.display()
        )),
        None => Err(format!("Unrecognized document file: {}", path.display())),
    }
}

fn main() -> Result<(), String> {
    let config_path = std::env::var_os("CT_CONFIG_PATH")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let config = UiConfig::load(config_path.as_deref()).map_err(|err| err.to_string())?;
    let themes = ThemeRegistry::builtin().map_err(|err| err.to_string())?;
    let commands = CommandRegistry::builtin().map_err(|err| err.to_string())?;

    let config_file = match config_path {
        Some(ref path) => ConfigFile::load(path).map_err(|err| err.to_string())?,
        None => ConfigFile::default(),
    };
    let status_config = StatusbarConfig::from_file(&config_file);
    let link_config = LinkConfig::from_file(&config_file);

    let (doc, doc_path, base_dir, title) = match document_path() {
        Some(ref path) => {
            let document = load_document(path)?;
            let base_dir = path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            let title = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| APP_NAME.to_string());
            (Some(document), Some(path.clone()), base_dir, title)
        }
        None => (None, None, PathBuf::from("."), APP_NAME.to_string()),
    };

    let colors = themes.shell_colors(&config.theme_id);
    let state = ShellState::from_config(&config, &title);

    gpui_kit::application().run(move |cx: &mut App| {
        gpui_kit::init(cx);
        let options = ShellApp::window_options(&state, cx);
        let _window = open_window(options, cx, |window, cx| {
            let shell = spawn_shell_with_document(
                state,
                colors,
                commands,
                themes,
                doc.map(Arc::new),
                doc_path,
                status_config,
                link_config,
                base_dir,
                cx,
            );
            // Track focus on the root shell element so GPUI routes the root
            // key-down listener (and later the palette forwarding) on the
            // focused-element ancestor chain; without this the window has no
            // focused element and keystrokes never reach the shell handlers.
            window.focus(&shell.focus_handle(cx), cx);
            shell
        });
    });

    Ok(())
}
