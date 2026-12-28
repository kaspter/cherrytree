//! T6.4 headless integration tests for the degraded terminal panel placeholder.
//!
//! No GPUI entity, window, subprocess or PTY is constructed; the module under
//! test is a pure-logic state machine over a config snapshot.

#![forbid(unsafe_code)]

use ct_storage::config::ConfigFile;
use ct_ui::terminal_panel::{
    DEFAULT_FONT, DEFAULT_SHELL, TerminalDispatch, TerminalPanel, TerminalPanelConfig,
};

fn parse(input: &str) -> ConfigFile {
    ConfigFile::parse_str(input).expect("test config parses")
}

#[test]
fn terminal_panel_defaults_when_empty() {
    let config = TerminalPanelConfig::default();
    assert_eq!(config.shell, DEFAULT_SHELL);
    assert_eq!(config.font, DEFAULT_FONT);
    assert!(config.codexec_vte);
    assert!(config.custom_term.is_empty());

    let panel = TerminalPanel::new(false, config);
    assert!(!panel.state().visible);
    assert!(!panel.state().detached);
}

#[test]
fn terminal_panel_reads_persisted_keys() {
    let input = "\
[editor]
codexec_vte=false
vte_shell=/bin/zsh
[fonts]
vte_font=Monospace 12
[codexec_term]
custom_codexec_term=xterm
";
    let config = TerminalPanelConfig::from_file(&parse(input));
    assert_eq!(config.shell, "/bin/zsh");
    assert_eq!(config.font, "Monospace 12");
    assert!(!config.codexec_vte);
    assert_eq!(config.custom_term, "xterm");

    // Missing keys keep defaults.
    let empty = TerminalPanelConfig::from_file(&parse(""));
    assert_eq!(empty.shell, DEFAULT_SHELL);
    assert_eq!(empty.font, DEFAULT_FONT);
    assert!(empty.codexec_vte);
    assert!(empty.custom_term.is_empty());
}

#[test]
fn terminal_panel_toggle_and_set_visible() {
    let mut panel = TerminalPanel::new(false, TerminalPanelConfig::default());
    assert!(!panel.state().visible);

    panel.toggle();
    assert!(panel.state().visible);
    panel.toggle();
    assert!(!panel.state().visible);

    panel.set_visible(true);
    assert!(panel.state().visible);
    panel.set_visible(false);
    assert!(!panel.state().visible);
}

#[test]
fn terminal_panel_title_and_hint() {
    let panel = TerminalPanel::new(false, TerminalPanelConfig::default());
    assert_eq!(panel.title(), "Terminal");
    let hint = panel.status_hint();
    assert!(!hint.is_empty());
    assert!(hint.to_lowercase().contains("unavailable"));
}

#[test]
fn terminal_panel_exec_command_not_supported() {
    let panel = TerminalPanel::new(true, TerminalPanelConfig::default());
    assert_eq!(panel.exec_command("ls -l"), TerminalDispatch::NotSupported);
    assert_eq!(panel.exec_command(""), TerminalDispatch::NotSupported);
}
