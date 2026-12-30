//! T8.2 menu bar model headless assertions.
//!
//! These exercise the public [`ct_ui::menu_bar`] surface: menubar layout in
//! upstream XML order, submenu nesting, separators, shortcut labels, registry
//! resolution state and i18n fallback. No GPUI entity or window is constructed
//! here; the view assembly is mounted behind the reserved shell slot by T8.6.

#![forbid(unsafe_code)]

use std::sync::Arc;

use ct_ui::commands::CommandRegistry;
use ct_ui::i18n::{I18n, StdEnv};
use ct_ui::menu_bar::{AvailabilityCheck, ItemState, MenuModel, ResolvedNode};

fn build_model(locale: Option<&str>) -> MenuModel {
    let registry = CommandRegistry::builtin().expect("builtin registry builds");
    let i18n = I18n::new(locale, &StdEnv).expect("i18n context builds");
    MenuModel::build(&registry, &i18n)
}

fn find_submenu<'a>(nodes: &'a [ResolvedNode], id: &str) -> Option<&'a ResolvedNode> {
    nodes.iter().find(|node| match node {
        ResolvedNode::Submenu(submenu) => submenu.id == id,
        ResolvedNode::Action(_) | ResolvedNode::Separator => false,
    })
}

fn action_ids(nodes: &[ResolvedNode]) -> Vec<&'static str> {
    let mut ids = Vec::new();
    for node in nodes {
        match node {
            ResolvedNode::Action(action) => ids.push(action.id),
            ResolvedNode::Submenu(submenu) => ids.extend(action_ids(&submenu.children)),
            ResolvedNode::Separator => {}
        }
    }
    ids
}

#[test]
fn top_level_menus_match_upstream_order() {
    let model = build_model(Some("en"));
    let ids: Vec<&str> = model.top.iter().map(|top| top.id).collect();
    assert_eq!(
        ids,
        vec![
            "FileMenu",
            "EditMenu",
            "InsertMenu",
            "FormatMenu",
            "ToolsMenu",
            "TreeMenu",
            "SearchMenu",
            "ViewMenu",
            "BookmarksMenu",
            "HelpMenu",
        ]
    );
}

#[test]
fn top_level_labels_have_mnemonics_stripped() {
    let model = build_model(Some("en"));
    let by_id: std::collections::HashMap<&str, &str> = model
        .top
        .iter()
        .map(|top| (top.id, top.label.as_str()))
        .collect();
    assert_eq!(by_id["FileMenu"], "File");
    assert_eq!(by_id["EditMenu"], "Edit");
    assert_eq!(by_id["FormatMenu"], "Format");
    assert_eq!(by_id["ToolsMenu"], "Tools");
    assert_eq!(by_id["HelpMenu"], "Help");
}

#[test]
fn file_menu_tree_matches_upstream() {
    let model = build_model(Some("en"));
    let file = model
        .top
        .iter()
        .find(|top| top.id == "FileMenu")
        .expect("FileMenu present");

    // First leaf action is New Instance...
    let first = match file.children.first().expect("file menu non-empty") {
        ResolvedNode::Action(action) => action,
        other => panic!("expected first node to be an action, got {other:?}"),
    };
    assert_eq!(first.id, "ct_new_inst");

    // Recent documents is a runtime-filled submenu.
    let recent =
        find_submenu(&file.children, "RecentDocsSubMenu").expect("RecentDocsSubMenu present");
    match recent {
        ResolvedNode::Submenu(submenu) => {
            assert!(submenu.dynamic);
            assert!(submenu.children.is_empty());
        }
        other => panic!("expected RecentDocsSubmenu, got {other:?}"),
    }

    // Import submenu carries the upstream import actions in order.
    let import = find_submenu(&file.children, "ImportSubMenu").expect("ImportSubMenu present");
    let import_ids = match import {
        ResolvedNode::Submenu(submenu) => action_ids(&submenu.children),
        other => panic!("expected ImportSubMenu, got {other:?}"),
    };
    assert_eq!(
        import_ids,
        vec![
            "import_ct_folder",
            "import_ct_file",
            "import_indented_list",
            "import_txt_file",
            "import_txt_folder",
            "import_html_file",
            "import_html_folder",
            "import_md_file",
            "import_md_folder",
            "import_gnote",
            "import_keepnote",
            "import_leo",
            "import_mempad",
            "import_notecase",
            "import_rednotebook",
            "import_tomboy",
            "import_treepad",
            "import_zim",
        ]
    );

    // Export submenu: four export actions.
    let export = find_submenu(&file.children, "ExportSubMenu").expect("ExportSubMenu present");
    let export_ids = match export {
        ResolvedNode::Submenu(submenu) => action_ids(&submenu.children),
        other => panic!("expected ExportSubMenu, got {other:?}"),
    };
    assert_eq!(
        export_ids,
        vec!["export_pdf", "export_html", "export_txt", "export_ct"]
    );

    // Last two leaves are Quit / Exit CherryTree.
    let leaf_ids: Vec<&str> = action_ids(&file.children);
    assert_eq!(leaf_ids[leaf_ids.len() - 2], "quit_app");
    assert_eq!(leaf_ids[leaf_ids.len() - 1], "exit_app");

    // Separators are present between groups.
    let separators = file
        .children
        .iter()
        .filter(|node| matches!(node, ResolvedNode::Separator))
        .count();
    assert_eq!(separators, 5);
}

#[test]
fn shortcut_labels_match_keys_module() {
    let model = build_model(Some("en"));
    let shortcut = |id: &str| model.action(id).expect("action present").shortcut.clone();

    assert_eq!(shortcut("ct_save"), Some("Ctrl+S".to_string()));
    assert_eq!(shortcut("ct_save_as"), Some("Ctrl+Shift+S".to_string()));
    assert_eq!(shortcut("act_undo"), Some("Ctrl+Z".to_string()));
    assert_eq!(shortcut("act_redo"), Some("Ctrl+Y".to_string()));
    // Function keys follow the `keys.rs` normalization exactly (lowercased
    // key name in the portable display label).
    assert_eq!(shortcut("ct_help"), Some("f1".to_string()));
    assert_eq!(shortcut("handle_link"), Some("Ctrl+L".to_string()));
    assert_eq!(shortcut("tree_node_prop"), Some("f2".to_string()));
}

#[test]
fn registered_actions_available_and_missing_disabled() {
    let model = build_model(Some("en"));

    let available = [
        "ct_save",
        "act_undo",
        "fmt_bold",
        "tree_add_node",
        "ct_about",
        // T10.6: case-conversion commands are now registered in the registry
        // and resolve through the frozen Format → Case layout entries.
        "case_down",
        "case_up",
        "case_tggl",
    ];
    for id in available {
        let action = model.action(id).expect("registered action present");
        assert_eq!(action.state, ItemState::Available, "{id}");
    }

    // Actions absent from the built-in registry are marked Missing and carry
    // no shortcut; the shell attaches no handler for them.
    let missing = [
        "import_txt_folder",
        "import_html_folder",
        "import_md_folder",
        "table_edit_properties",
        "table_rows_sort_ascending",
        "codebox_cut",
        "codebox_load_from_file",
        "head_expand",
        "tree_copy_node_subnodes",
        "tree_node_date_tomorrow_root",
        "tree_sibl_sort_asc",
        "tree_clear_exclude_from_search",
        "toggle_show_vte",
        "menubar_in_titlebar",
        "toolbar_icons_size_p",
    ];
    for id in missing {
        let action = model.action(id).expect("layout action present");
        assert_eq!(action.state, ItemState::Missing, "{id}");
        assert!(action.shortcut.is_none(), "{id} must not carry a shortcut");
    }
}

#[test]
fn format_menu_submenu_nesting() {
    let model = build_model(Some("en"));
    let format = model
        .top
        .iter()
        .find(|top| top.id == "FormatMenu")
        .expect("FormatMenu present");

    let font = find_submenu(&format.children, "FontSubMenu").expect("FontSubMenu");
    let font_ids = match font {
        ResolvedNode::Submenu(submenu) => action_ids(&submenu.children),
        other => panic!("expected FontSubMenu, got {other:?}"),
    };
    assert_eq!(
        font_ids,
        vec![
            "fmt_bold",
            "fmt_italic",
            "fmt_underline",
            "fmt_strikethrough",
            "fmt_monospace",
            "fmt_small",
            "fmt_subscript",
            "fmt_superscript",
        ]
    );

    let heading = find_submenu(&format.children, "HeadingSubMenu").expect("HeadingSubMenu");
    let heading_ids = match heading {
        ResolvedNode::Submenu(submenu) => action_ids(&submenu.children),
        other => panic!("expected HeadingSubMenu, got {other:?}"),
    };
    assert_eq!(
        heading_ids,
        vec!["fmt_h1", "fmt_h2", "fmt_h3", "fmt_h4", "fmt_h5", "fmt_h6"]
    );

    let justify = find_submenu(&format.children, "JustifySubMenu").expect("JustifySubMenu");
    let justify_ids = match justify {
        ResolvedNode::Submenu(submenu) => action_ids(&submenu.children),
        other => panic!("expected JustifySubMenu, got {other:?}"),
    };
    assert_eq!(
        justify_ids,
        vec![
            "fmt_justify_left",
            "fmt_justify_center",
            "fmt_justify_right",
            "fmt_justify_fill",
        ]
    );
}

#[test]
fn tree_sort_submenu_keeps_internal_separator() {
    let model = build_model(Some("en"));
    let tree = model
        .top
        .iter()
        .find(|top| top.id == "TreeMenu")
        .expect("TreeMenu present");
    let sort = find_submenu(&tree.children, "TreeSortSubMenu").expect("TreeSortSubMenu");
    match sort {
        ResolvedNode::Submenu(submenu) => {
            let separators = submenu
                .children
                .iter()
                .filter(|node| matches!(node, ResolvedNode::Separator))
                .count();
            assert_eq!(separators, 1);
            assert_eq!(
                action_ids(&submenu.children),
                vec![
                    "tree_sibl_sort_asc",
                    "tree_sibl_sort_desc",
                    "tree_all_sort_asc",
                    "tree_all_sort_desc",
                ]
            );
        }
        other => panic!("expected TreeSortSubMenu, got {other:?}"),
    }
}

#[test]
fn dynamic_menus_have_empty_static_children() {
    let model = build_model(Some("en"));
    assert!(model.is_dynamic_top("BookmarksMenu"));
    assert!(!model.is_dynamic_top("FileMenu"));

    let file = model
        .top
        .iter()
        .find(|top| top.id == "FileMenu")
        .expect("FileMenu present");
    let recent = find_submenu(&file.children, "RecentDocsSubMenu").expect("RecentDocsSubMenu");
    match recent {
        ResolvedNode::Submenu(submenu) => {
            assert!(submenu.dynamic);
            assert!(submenu.children.is_empty());
        }
        other => panic!("expected RecentDocsSubMenu, got {other:?}"),
    }

    let tree = model
        .top
        .iter()
        .find(|top| top.id == "TreeMenu")
        .expect("TreeMenu present");
    let bookmarks = find_submenu(&tree.children, "BookmarksSubMenu").expect("BookmarksSubMenu");
    match bookmarks {
        ResolvedNode::Submenu(submenu) => {
            assert!(submenu.dynamic);
            assert!(submenu.children.is_empty());
        }
        other => panic!("expected BookmarksSubMenu, got {other:?}"),
    }
}

#[test]
fn i18n_falls_back_to_english_and_resolves_catalog() {
    let en = build_model(Some("en"));
    let file_en = en
        .top
        .iter()
        .find(|top| top.id == "FileMenu")
        .expect("FileMenu present");
    assert_eq!(file_en.label, "File");
    let save_en = en.action("ct_save").expect("ct_save");
    assert_eq!(save_en.label, "Save");

    let zh = build_model(Some("zh_CN"));
    let file_zh = zh
        .top
        .iter()
        .find(|top| top.id == "FileMenu")
        .expect("FileMenu present");
    // The zh catalog keeps the accelerator letter in parentheses; only the GTK
    // `_` mnemonic marker is stripped.
    assert_eq!(file_zh.label, "文件(F)");
    let save_zh = zh.action("ct_save").expect("ct_save");
    assert_eq!(save_zh.label, "保存");

    // Untranslated labels still fall back to the English msgid.
    let undo_zh = zh.action("act_undo").expect("act_undo");
    assert_eq!(undo_zh.label, "撤销");
}

#[test]
fn model_covers_registry_actions_without_duplicates() {
    let model = build_model(Some("en"));
    let ids = model.action_ids();
    let unique: std::collections::HashSet<&str> = ids.iter().copied().collect();
    assert_eq!(ids.len(), unique.len(), "duplicate action id in menu tree");

    // Every registry-hit action surfaced by the layout resolves Available.
    let registry = CommandRegistry::builtin().expect("builtin registry builds");
    let mut available = 0usize;
    let mut missing = 0usize;
    for id in &ids {
        if registry.by_id(id).is_some() {
            available += 1;
        } else {
            missing += 1;
        }
    }
    assert!(
        available >= 90,
        "expected the bulk of registry actions in the menu"
    );
    assert!(
        missing >= 10,
        "expected unregistered upstream actions to stay Missing"
    );
}

#[test]
fn availability_predicate_disables_pending_actions() {
    let model = build_model(Some("en"));

    // Without an injected predicate, registry-hit actions stay enabled and
    // Missing actions are disabled (backward-compatible default).
    assert!(!model.action("ct_save").unwrap().is_disabled(None));
    assert!(!model.action("act_undo").unwrap().is_disabled(None));
    assert!(model.action("import_txt_folder").unwrap().is_disabled(None));

    // T8.6 injects the router readiness check; only ready actions stay enabled.
    let ready: std::collections::HashSet<String> =
        ["ct_save"].iter().map(|id| id.to_string()).collect();
    let check: AvailabilityCheck = Arc::new(move |id: &str| ready.contains(id));

    assert!(!model.action("ct_save").unwrap().is_disabled(Some(&check)));
    assert!(model.action("act_undo").unwrap().is_disabled(Some(&check)));
    // A Missing action stays disabled regardless of the predicate.
    assert!(
        model
            .action("import_txt_folder")
            .unwrap()
            .is_disabled(Some(&check))
    );
}
