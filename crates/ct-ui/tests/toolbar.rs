//! T8.3 headless assertions for the real toolbar model.
//!
//! These tests pin the frozen default layout (`toolbars.md` §1): element
//! count, group/separator order, tooltip text with normalized shortcut,
//! embedded-icon resolution, sensitivity gating, localization fallback,
//! availability predicates and the split-button marker. The GPUI view
//! projection itself is verified by the Xvfb smoke run after T8.6 attaches
//! the toolbar to the main window.

#![forbid(unsafe_code)]

use ct_ui::commands::CommandRegistry;
use ct_ui::i18n::{I18n, StdEnv};
use ct_ui::toolbar::{ToolbarModel, ToolbarSensitivity};

/// Frozen button ids in toolbar order (37 buttons; separators skipped).
const EXPECTED_BUTTON_IDS: [&str; 37] = [
    "tree_add_node",
    "tree_add_subnode",
    "go_node_prev",
    "go_node_next",
    "ct_open_folder",
    "ct_open_file",
    "ct_save",
    "export_pdf",
    "find_in_allnodes",
    "handle_bull_list",
    "handle_num_list",
    "handle_todo_list",
    "fmt_indent",
    "fmt_unindent",
    "handle_image",
    "handle_table",
    "handle_codebox",
    "handle_latex",
    "handle_embfile",
    "handle_link",
    "handle_anchor",
    "fmt_clone",
    "fmt_latest",
    "fmt_rm",
    "fmt_color_fg",
    "fmt_color_bg",
    "fmt_bold",
    "fmt_italic",
    "fmt_underline",
    "fmt_strikethrough",
    "fmt_h1",
    "fmt_h2",
    "fmt_h3",
    "fmt_small",
    "fmt_subscript",
    "fmt_superscript",
    "fmt_monospace",
];

/// 0-based element indices of the six frozen separators.
const EXPECTED_SEPARATOR_INDICES: [usize; 6] = [2, 5, 10, 12, 18, 26];

/// Per-group button counts, aligned to the segments between separators.
const EXPECTED_GROUP_SIZES: [usize; 7] = [2, 2, 4, 1, 5, 7, 16];

fn registry() -> CommandRegistry {
    CommandRegistry::builtin().expect("builtin registry parses")
}

fn model(show_tooltips: bool) -> ToolbarModel {
    ToolbarModel::from_registry(
        &registry(),
        ToolbarSensitivity {
            document_open: true,
            node_editable: true,
        },
        show_tooltips,
    )
    .expect("frozen layout resolves against the registry")
}

#[test]
fn frozen_layout_element_count_and_separators() {
    let model = model(true);
    assert_eq!(model.element_count(), 43);
    assert_eq!(model.separator_count(), 6);
    assert_eq!(model.buttons().count(), 37);

    let separator_indices: Vec<usize> = model
        .elements
        .iter()
        .enumerate()
        .filter_map(|(index, element)| match element {
            ct_ui::toolbar::ToolbarElement::Separator => Some(index),
            _ => None,
        })
        .collect();
    assert_eq!(separator_indices, EXPECTED_SEPARATOR_INDICES);
}

#[test]
fn button_order_matches_frozen_layout() {
    let model = model(true);
    let ids: Vec<&str> = model.buttons().map(|button| button.command_id).collect();
    assert_eq!(ids, EXPECTED_BUTTON_IDS);
}

#[test]
fn groups_match_segments_between_separators() {
    let model = model(true);
    let mut groups: Vec<Vec<&str>> = Vec::new();
    for button in model.buttons() {
        let group = button.group as usize;
        while groups.len() <= group {
            groups.push(Vec::new());
        }
        groups[group].push(button.command_id);
    }
    assert_eq!(groups.len(), EXPECTED_GROUP_SIZES.len());
    for (index, size) in EXPECTED_GROUP_SIZES.iter().enumerate() {
        assert_eq!(groups[index].len(), *size, "group {index}");
    }
}

#[test]
fn tooltip_carries_description_and_normalized_shortcut() {
    let model = model(true);

    let save = model.button("ct_save").expect("ct_save in toolbar");
    assert_eq!(save.tooltip, "Save File (Ctrl+S)");
    assert_eq!(save.shortcut_label.as_deref(), Some("Ctrl+S"));

    let find_all = model.button("find_in_allnodes").expect("find_in_allnodes");
    assert_eq!(find_all.tooltip, "Find in Multiple Nodes (Ctrl+Shift+F)");

    let repeat = model.button("fmt_latest").expect("fmt_latest");
    assert_eq!(repeat.tooltip, "Repeat Latest Text Format Type (F7)");

    // Commands without an accelerator keep the plain description.
    let export_pdf = model.button("export_pdf").expect("export_pdf");
    assert_eq!(export_pdf.tooltip, "Export To PDF");
    assert_eq!(export_pdf.shortcut_label, None);
}

#[test]
fn disabled_tooltips_yield_empty_text_but_keep_shortcut() {
    let model = model(false);
    let save = model.button("ct_save").expect("ct_save in toolbar");
    assert!(save.tooltip.is_empty());
    assert_eq!(save.shortcut_label.as_deref(), Some("Ctrl+S"));
    assert!(!model.show_tooltips);
}

#[test]
fn every_button_icon_resolves_to_embedded_asset() {
    let model = model(true);
    for button in model.buttons() {
        assert!(
            button.icon_available,
            "toolbar icon '{}' for {} has no embedded SVG",
            button.icon, button.command_id
        );
    }
}

#[test]
fn labels_keep_no_gtk_mnemonic_marker() {
    let model = model(true);
    for button in model.buttons() {
        assert!(
            !button.label.contains('_'),
            "label '{}' still has '_'",
            button.label
        );
    }
}

#[test]
fn split_button_is_marked_for_recent_documents() {
    let model = model(true);
    let open_file = model.button("ct_open_file").expect("ct_open_file");
    assert!(open_file.split_recent);

    for button in model.buttons() {
        if button.command_id != "ct_open_file" {
            assert!(!button.split_recent);
        }
    }
}

#[test]
fn sensitivity_disables_non_global_actions_without_document() {
    let registry = registry();
    let closed = ToolbarSensitivity {
        document_open: false,
        node_editable: false,
    };
    let model = ToolbarModel::from_registry(&registry, closed, true).expect("layout resolves");

    // Global actions stay enabled with no document.
    assert!(model.button("ct_open_file").unwrap().enabled);
    assert!(model.button("ct_open_folder").unwrap().enabled);
    assert!(model.button("find_in_allnodes").unwrap().enabled);

    // Tree/context actions are disabled without an open document.
    assert!(!model.button("go_node_prev").unwrap().enabled);
    assert!(!model.button("go_node_next").unwrap().enabled);
    // Editable document actions are disabled without an editable node.
    assert!(!model.button("ct_save").unwrap().enabled);
    assert!(!model.button("fmt_bold").unwrap().enabled);
}

#[test]
fn read_only_node_disables_editable_actions_only() {
    let registry = registry();
    let read_only = ToolbarSensitivity {
        document_open: true,
        node_editable: false,
    };
    let model = ToolbarModel::from_registry(&registry, read_only, true).expect("layout resolves");

    // Non-editable tree navigation stays enabled on a read-only node.
    assert!(model.button("go_node_prev").unwrap().enabled);
    // Editable actions are disabled on a read-only node.
    assert!(!model.button("ct_save").unwrap().enabled);
    assert!(!model.button("handle_bull_list").unwrap().enabled);
    assert!(!model.button("fmt_bold").unwrap().enabled);
}

#[test]
fn open_editable_document_enables_context_actions() {
    let registry = registry();
    let writable = ToolbarSensitivity {
        document_open: true,
        node_editable: true,
    };
    let model = ToolbarModel::from_registry(&registry, writable, true).expect("layout resolves");

    assert!(model.button("ct_save").unwrap().enabled);
    assert!(model.button("go_node_prev").unwrap().enabled);
    assert!(model.button("fmt_bold").unwrap().enabled);
}

#[test]
fn frozen_ids_all_exist_in_registry() {
    let registry = registry();
    for id in EXPECTED_BUTTON_IDS {
        assert!(registry.by_id(id).is_some(), "registry missing {id}");
    }
    let model = ToolbarModel::from_registry(&registry, ToolbarSensitivity::default(), true)
        .expect("every frozen id resolves");
    assert_eq!(model.buttons().count(), EXPECTED_BUTTON_IDS.len());
}

#[test]
fn localized_model_translates_description_and_falls_back_label() {
    let zh = I18n::new(Some("zh_CN"), &StdEnv).expect("zh_CN catalog parses");
    let model = ToolbarModel::from_registry_localized(
        &registry(),
        &zh,
        ToolbarSensitivity {
            document_open: true,
            node_editable: true,
        },
        true,
    )
    .expect("localized layout resolves");

    let add = model.button("tree_add_node").expect("tree_add_node");
    assert!(
        add.tooltip
            .contains("添加一个与当前选中节点具有相同父节点的节点"),
        "tooltip missing zh description: {}",
        add.tooltip
    );
    assert!(add.tooltip.contains("(Ctrl+N)"));
    // The label msgid has no zh entry; it falls back to the English msgid.
    assert_eq!(add.label, "Add Node...");

    let save = model.button("ct_save").expect("ct_save");
    assert_eq!(save.tooltip, "保存文件 (Ctrl+S)");
}

#[test]
fn localized_en_locale_keeps_english_msgid() {
    let en = I18n::new(Some("en"), &StdEnv).expect("en locale builds");
    let model = ToolbarModel::from_registry_localized(
        &registry(),
        &en,
        ToolbarSensitivity {
            document_open: true,
            node_editable: true,
        },
        true,
    )
    .expect("layout resolves");

    let save = model.button("ct_save").expect("ct_save");
    assert_eq!(save.tooltip, "Save File (Ctrl+S)");
}

#[test]
fn availability_predicate_restricts_enabled_buttons() {
    let mut model = ToolbarModel::from_registry(
        &registry(),
        ToolbarSensitivity {
            document_open: true,
            node_editable: true,
        },
        true,
    )
    .expect("layout resolves");
    assert!(model.button("ct_save").unwrap().enabled);

    model.apply_availability(|id| id != "ct_save");
    assert!(!model.button("ct_save").unwrap().enabled);
    assert!(model.button("ct_open_file").unwrap().enabled);

    // AND semantics: the predicate cannot re-enable a base-disabled button.
    let mut closed = ToolbarModel::from_registry(
        &registry(),
        ToolbarSensitivity {
            document_open: false,
            node_editable: false,
        },
        true,
    )
    .expect("layout resolves");
    closed.apply_availability(|_| true);
    assert!(!closed.button("ct_save").unwrap().enabled);
}
