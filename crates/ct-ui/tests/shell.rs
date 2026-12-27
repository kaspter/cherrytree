//! T4.1 shell logic integration tests (display-free).
//!
//! These exercise the public crate surface: command registry, shortcut
//! parsing/conflict detection, embedded theme schemes, startup config and
//! shell state. No GPUI entity or window is constructed here.

#![forbid(unsafe_code)]

use ct_ui::commands::{CommandRegistry, MenuCategory};
use ct_ui::config::UiConfig;
use ct_ui::keys::KeyBinding;
use ct_ui::shell_state::ShellState;
use ct_ui::theme::{Color, ThemeRegistry};

#[test]
fn builtin_registry_covers_all_main_menus() {
    let registry = CommandRegistry::builtin().expect("builtin registry builds");
    for category in [
        MenuCategory::File,
        MenuCategory::Edit,
        MenuCategory::Insert,
        MenuCategory::Format,
        MenuCategory::Tools,
        MenuCategory::Tree,
        MenuCategory::Search,
        MenuCategory::View,
        MenuCategory::Import,
        MenuCategory::Export,
        MenuCategory::Help,
    ] {
        assert!(
            !registry.by_category(category).is_empty(),
            "{category:?} has no commands"
        );
    }
}

#[test]
fn command_lookup_by_id_and_binding() {
    let registry = CommandRegistry::builtin().unwrap();

    let save = registry.by_id("ct_save").expect("ct_save registered");
    assert_eq!(save.category, MenuCategory::File);
    assert!(save.editable);

    let binding = KeyBinding::parse("<control>s").unwrap();
    let resolved = registry.lookup_binding(&binding).expect("Ctrl+S mapped");
    assert_eq!(resolved.id, "ct_save");

    let help = registry.by_id("ct_help").expect("ct_help registered");
    assert_eq!(help.category, MenuCategory::Help);
}

#[test]
fn embedded_themes_parse_and_resolve() {
    let registry = ThemeRegistry::builtin().expect("embedded themes load");
    assert!(registry.schemes().len() >= 12);
    for scheme in registry.schemes() {
        assert!(!scheme.id.is_empty());
        assert!(!scheme.name.is_empty());
    }
    // Named colors are parsed rather than silently dropped to defaults.
    assert_eq!(
        Color::parse("white"),
        Some(Color {
            r: 255,
            g: 255,
            b: 255
        })
    );
    assert_eq!(
        Color::parse("sky_blue"),
        Some(Color {
            r: 135,
            g: 206,
            b: 235
        })
    );
    let colors = registry.shell_colors("cobalt-darkened");
    // Shell colors always resolve to a valid pair, even for unknown ids.
    assert_ne!(colors, registry.shell_colors("no-such-scheme"));
}

#[test]
fn config_defaults_and_override() {
    let defaults = UiConfig::defaults();
    assert_eq!(defaults.geometry.width, 963);
    assert_eq!(defaults.geometry.height, 630);

    let parsed =
        UiConfig::parse_str("[state]\ntree_visible=false\n[editor]\nrt_style_scheme=kate\n")
            .unwrap();
    assert!(!parsed.visibility.tree);
    assert_eq!(parsed.theme_id, "kate");
}

#[test]
fn shell_state_derives_from_config() {
    let config = UiConfig::parse_str("[state]\nmenubar_visible=false\n").unwrap();
    let state = ShellState::from_config(&config, "CherryTree RustCT");
    assert_eq!(state.title, "CherryTree RustCT");
    assert!(!state.visibility.menubar);
    assert_eq!(state.theme_id, "user-1");
}
