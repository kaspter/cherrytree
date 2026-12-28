//! T8.5 theme / style-sheet / asset index assertions (display-free, headless).
//!
//! Covers: embedded scheme parsing and spec alignment, tree-explorer palette
//! tokens, default scheme mapping, font-role table, transcribed CSS
//! declarations and widget metrics, and action → stock-icon resolution
//! against the embedded SVG manifest. No GPUI entity or window is built.

#![forbid(unsafe_code)]

use ct_ui::style_sheet::{
    ACTION_ICONS, CSS_DECLARATIONS, FontRole, METRICS, MISSING_ACTION_ICONS, css_class,
    embedded_icon_bytes, icon_for_action, resolve_action_icon,
};
use ct_ui::theme::{
    Color, DEFAULT_SCHEME_CODEBOX, DEFAULT_SCHEME_PLAIN_TEXT, DEFAULT_SCHEME_RICH_TEXT,
    DEFAULT_SCHEME_TABLE, ThemeRegistry, TreePalette,
};

/// Scheme ids frozen in `themes-css.md` §3, in spec order.
const EXPECTED_SCHEME_IDS: [&str; 12] = [
    "amy",
    "classic",
    "cobalt-darkened",
    "cobalt",
    "gruvbox-dark",
    "gruvbox-light",
    "kate",
    "oblivion",
    "solarized-dark",
    "solarized-light",
    "tango",
    "xed",
];

#[test]
fn embedded_schemes_parse_and_match_spec() {
    let registry = ThemeRegistry::builtin().expect("embedded schemes load");
    assert_eq!(registry.schemes().len(), 12);

    let mut ids = registry.ids();
    ids.sort_unstable();
    let mut expected = EXPECTED_SCHEME_IDS.to_vec();
    expected.sort_unstable();
    assert_eq!(ids, expected, "embedded scheme ids must match P0.2 index");

    for scheme in registry.schemes() {
        assert!(!scheme.id.is_empty(), "scheme missing id");
        assert!(
            !scheme.name.is_empty(),
            "scheme {} missing display name",
            scheme.id
        );
        assert!(
            !scheme.styles.is_empty(),
            "scheme {} has no style entries",
            scheme.id
        );
    }

    let by_id = |id: &str| registry.get(id).expect("scheme embedded");
    assert_eq!(by_id("amy").name, "Amy");
    assert_eq!(by_id("classic").name, "Classic");
    assert_eq!(by_id("cobalt-darkened").name, "Cobalt Darkened");
    assert_eq!(by_id("kate").name, "Kate");
}

#[test]
fn tree_palette_defaults_match_upstream_tokens() {
    let hex = |c: Color| c.to_hex();

    let light = TreePalette::Light.colors();
    assert_eq!(hex(light.foreground), "#0b0c0c");
    assert_eq!(hex(light.background), "#e0e0e0");
    assert_eq!(hex(light.selection_foreground), "#e0e0e0");
    assert_eq!(hex(light.selection_background), "#5294e2");
    assert_eq!(light.cursor, None);
    assert_eq!(light.current_line, None);
    assert_eq!(light.line_numbers_foreground, None);
    assert_eq!(light.line_numbers_background, None);

    let dark = TreePalette::Dark.colors();
    assert_eq!(hex(dark.foreground), "#ffffff");
    assert_eq!(hex(dark.background), "#001b33");
    assert_eq!(hex(dark.selection_foreground), "#001b33");
    assert_eq!(hex(dark.selection_background), "#5294e2");

    let user1 = TreePalette::UserStyle1.colors();
    assert_eq!(hex(user1.foreground), "#ffffff");
    assert_eq!(hex(user1.background), "#000000");
    assert_eq!(hex(user1.selection_foreground), "#ffffff");
    assert_eq!(hex(user1.selection_background), "#0088ff");
    assert_eq!(hex(user1.cursor.expect("user1 cursor")), "#ffffff");
    assert_eq!(
        hex(user1.current_line.expect("user1 current line")),
        "#003b70"
    );
    assert_eq!(
        hex(user1.line_numbers_foreground.expect("user1 line number fg")),
        "#777777"
    );
    assert_eq!(
        hex(user1.line_numbers_background.expect("user1 line number bg")),
        "#000d1a"
    );

    let user2 = TreePalette::UserStyle2.colors();
    assert_eq!(hex(user2.foreground), "#000000");
    assert_eq!(hex(user2.background), "#ffffff");
    assert_eq!(hex(user2.selection_foreground), "#ffffff");
    assert_eq!(hex(user2.selection_background), "#43ace8");
    assert_eq!(hex(user2.cursor.expect("user2 cursor")), "#000000");
    assert_eq!(
        hex(user2.current_line.expect("user2 current line")),
        "#eef6ff"
    );
    assert_eq!(
        hex(user2.line_numbers_foreground.expect("user2 line number fg")),
        "#000000"
    );
    assert_eq!(
        hex(user2.line_numbers_background.expect("user2 line number bg")),
        "#d6d2d0"
    );
}

#[test]
fn default_scheme_mapping_matches_config_headers() {
    assert_eq!(DEFAULT_SCHEME_RICH_TEXT, "user-1");
    assert_eq!(DEFAULT_SCHEME_PLAIN_TEXT, "user-1");
    assert_eq!(DEFAULT_SCHEME_TABLE, "user-2");
    assert_eq!(DEFAULT_SCHEME_CODEBOX, "cobalt-darkened");
}

#[test]
fn font_role_table_matches_upstream_defaults() {
    let expected = [
        (FontRole::RichText, "rtFont", "Sans 11"),
        (FontRole::PlainText, "ptFont", "Sans 11"),
        (FontRole::Tree, "treeFont", "Sans 10"),
        (FontRole::CodeBox, "codeFont", "Monospace 11"),
        (FontRole::Terminal, "vteFont", "Monospace 10"),
        (FontRole::Monospace, "monospaceFont", "Monospace 11"),
    ];
    assert_eq!(FontRole::ALL.len(), expected.len());
    for (role, config_key, default) in expected {
        assert_eq!(role.config_key(), config_key, "{role:?} config key");
        assert_eq!(role.upstream_default(), default, "{role:?} default");
    }
}

#[test]
fn css_declarations_reference_known_classes_and_record_gaps() {
    let mut known: Vec<&str> = css_class::ALL.to_vec();
    // Generic upstream selectors that are not ct-* widget classes.
    known.extend([
        "toolbar",
        "toolbar button",
        "scrollbar slider",
        "textview border",
    ]);

    assert!(
        !CSS_DECLARATIONS.is_empty(),
        "upstream CSS table must not be empty"
    );
    for rule in CSS_DECLARATIONS {
        assert!(
            known.contains(&rule.selector),
            "unknown selector {}",
            rule.selector
        );
        assert!(!rule.property.is_empty(), "empty property");
        assert!(!rule.value.is_empty(), "empty value");
        // GPUI gaps must be documented, never silently dropped.
        if !rule.expressible {
            assert!(
                rule.note.is_some(),
                "non-expressible rule {} {} needs a gap note",
                rule.selector,
                rule.property
            );
        }
    }
}

#[test]
fn widget_metrics_match_upstream_dynamic_css() {
    assert_eq!(METRICS.header_button_margin_px, 2);
    assert_eq!(METRICS.header_button_padding_px, [0, 4, 0, 4]);
    assert_eq!(METRICS.toolbar_button_margin_px, 0);
    assert_eq!(METRICS.toolbar_button_padding_px, [0, 2, 0, 2]);
    assert_eq!(METRICS.toolbar_button_min_width_px, 20);
    assert_eq!(METRICS.toolbar_button_min_height_px, 20);
    assert_eq!(METRICS.toolgroup_side_radius_px, 3);
    assert_eq!(METRICS.toolbar_separator_margin_px, [0, 3, 0, 3]);
    assert_eq!(METRICS.toolbar_separator_min_width_px, 1);
    assert_eq!(METRICS.table_grid_background, "#cccccc");
    assert_eq!(METRICS.table_grid_border, "1px solid gray");
    assert_eq!(METRICS.view_panel_padding_bottom_px, 400);
}

#[test]
fn action_icons_resolve_to_embedded_assets() {
    let mut actual_missing: Vec<(&str, &str)> = Vec::new();
    for (action_id, stock) in ACTION_ICONS {
        match embedded_icon_bytes(stock) {
            Some(bytes) => assert!(!bytes.is_empty(), "icon {stock} empty"),
            None => actual_missing.push((action_id, stock)),
        }
    }
    // The registered gap list must equal the real runtime gap.
    assert_eq!(
        actual_missing.as_slice(),
        MISSING_ACTION_ICONS,
        "unregistered missing action icon"
    );

    assert_eq!(icon_for_action("ct_save"), Some("ct_save"));
    assert_eq!(icon_for_action("handle_image"), Some("ct_image_insert"));
    assert_eq!(icon_for_action("toggle_show_mainwin"), Some("cherrytree"));
    assert_eq!(icon_for_action("no-such-action"), None);

    let resolved = resolve_action_icon("handle_image").expect("image action has icon");
    assert_eq!(resolved.0, "ct_image_insert");
    assert!(!resolved.1.is_empty());

    // `menubar_in_titlebar` carries two config-dependent variants.
    let variants: Vec<&str> = ACTION_ICONS
        .iter()
        .filter(|(id, _)| *id == "menubar_in_titlebar")
        .map(|(_, icon)| *icon)
        .collect();
    assert_eq!(variants, ["ct_mb_in_tb_no", "ct_mb_in_tb_yes"]);
    for stock in variants {
        assert!(
            embedded_icon_bytes(stock).is_some(),
            "variant {stock} missing"
        );
    }
}

#[test]
fn cherry_color_cycle_icons_are_embedded() {
    let cycle = [
        "cherry_red",
        "cherry_blue",
        "cherry_orange",
        "cherry_cyan",
        "cherry_orange_dark",
        "cherry_sherbert",
        "cherry_yellow",
        "cherry_green",
        "cherry_purple",
        "cherry_black",
        "cherry_grey",
    ];
    assert_eq!(cycle.len(), 11);
    for stock in cycle {
        assert!(
            embedded_icon_bytes(stock).is_some(),
            "cherry icon {stock} missing"
        );
    }
}
