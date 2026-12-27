//! T4.1 shell entrypoint.
//!
//! Loads startup configuration (or defaults), builds the pure registries,
//! resolves the active theme colors, opens the GPUI main window and runs the
//! platform loop. Construction failures are reported on stderr with a
//! diagnostic message and a non-zero exit code; the boot path never panics.
//!
//! Environment:
//! - `CT_CONFIG_PATH`: optional path to a `config.cfg` (defaults: no file).
//! - `CT_UI_SMOKE_SECONDS`: handled by the smoke script; the binary itself keeps
//!   running until the window/process is terminated.

#![forbid(unsafe_code)]

use ct_ui::app::{APP_NAME, ShellApp, spawn_shell};
use ct_ui::commands::CommandRegistry;
use ct_ui::config::UiConfig;
use ct_ui::shell_state::ShellState;
use ct_ui::theme::ThemeRegistry;
use gpui_kit::{App, open_window};
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let config_path = std::env::var_os("CT_CONFIG_PATH")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let config = UiConfig::load(config_path.as_deref()).map_err(|err| err.to_string())?;
    let themes = ThemeRegistry::builtin().map_err(|err| err.to_string())?;
    let commands = CommandRegistry::builtin().map_err(|err| err.to_string())?;

    let colors = themes.shell_colors(&config.theme_id);
    let state = ShellState::from_config(&config, APP_NAME);

    gpui_kit::application().run(move |cx: &mut App| {
        gpui_kit::init(cx);
        let options = ShellApp::window_options(&state, cx);
        let _window = open_window(options, cx, |_window, cx| {
            spawn_shell(state, colors, commands, themes, cx)
        });
    });

    Ok(())
}
