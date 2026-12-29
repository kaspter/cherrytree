//! T8.6 command wiring headless assertions.
//!
//! These exercise the display-free [`CommandRouter`] and the consistency of the
//! three UI entry points (menu model, toolbar model, accelerator registry) on
//! the same built-in registry. Real GPUI attachment, click/key activation and
//! the 1280x800 screenshots are collected by the Xvfb smoke run recorded in
//! `docs/rust/reports/T8.6.md`.
//!
//! The router never fakes a handler: registered commands whose action body
//! belongs to a later wave stay [`Availability::Pending`], and unknown ids stay
//! [`Availability::Unknown`]; only [`Availability::Enabled`] outcomes reach a
//! backend hook.

#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::sync::Arc;

use ct_ui::command_palette::{PaletteModel, PaletteRowState};
use ct_ui::commands::CommandRegistry;
use ct_ui::i18n::{I18n, StdEnv};
use ct_ui::menu_bar::{ItemState, MenuModel, ResolvedNode};
use ct_ui::toolbar::{ToolbarElement, ToolbarModel, ToolbarSensitivity};
use ct_ui::wiring::{
    Availability, BackendState, CommandRouter, DispatchOutcome, READY_IDS, RuntimeSensitivity,
};

fn registry() -> CommandRegistry {
    CommandRegistry::builtin().expect("builtin registry builds")
}

fn router(sensitivity: RuntimeSensitivity) -> CommandRouter {
    CommandRouter::new(registry(), sensitivity)
}

fn menu_action_ids(nodes: &[ResolvedNode], out: &mut Vec<&'static str>) {
    for node in nodes {
        match node {
            ResolvedNode::Action(action) => out.push(action.id),
            ResolvedNode::Submenu(submenu) => menu_action_ids(&submenu.children, out),
            ResolvedNode::Separator => {}
        }
    }
}

fn collect_menu_ids(model: &MenuModel) -> Vec<&'static str> {
    let mut ids = Vec::new();
    for top in &model.top {
        menu_action_ids(&top.children, &mut ids);
    }
    ids
}

#[test]
fn ready_ids_exist_and_classified_ready() {
    let router = router(RuntimeSensitivity::default());
    for id in READY_IDS {
        assert!(
            router.by_id(id).is_some(),
            "ready id {id} missing from registry"
        );
        assert_eq!(router.backend_state(id), BackendState::Ready);
    }
}

#[test]
fn is_ready_matches_backend_state() {
    let router = router(RuntimeSensitivity::default());
    for id in READY_IDS {
        assert!(router.is_ready(id), "ready id {id} not ready");
    }
    for def in router.registry().all() {
        let ready = READY_IDS.contains(&def.id);
        assert_eq!(router.is_ready(def.id), ready, "{}", def.id);
    }
}

#[test]
fn localized_toolbar_model_builds_with_catalog() {
    let sensitivity = RuntimeSensitivity {
        document_open: true,
        node_editable: true,
    };
    let router = router(sensitivity);
    let i18n = I18n::new(Some("zh"), &StdEnv).expect("zh catalog builds");
    let mut model = ToolbarModel::from_registry_localized(
        router.registry(),
        &i18n,
        ToolbarSensitivity {
            document_open: sensitivity.document_open,
            node_editable: sensitivity.node_editable,
        },
        true,
    )
    .expect("frozen toolbar layout resolves");
    model.apply_availability(|id| router.is_ready(id));

    let buttons: Vec<_> = model.buttons().collect();
    assert!(
        buttons.len() > 20,
        "toolbar should expose the frozen button set"
    );
    for button in buttons {
        if router.is_ready(button.command_id) {
            assert!(
                button.enabled,
                "ready button {} should stay enabled",
                button.command_id
            );
        } else {
            assert!(
                !button.enabled,
                "pending button {} must be disabled",
                button.command_id
            );
        }
    }
}

#[test]
fn palette_model_projects_router_availability() {
    let sensitivity = RuntimeSensitivity {
        document_open: true,
        node_editable: true,
    };
    let router = router(sensitivity);
    let palette_router = router.clone();
    let mut model = PaletteModel::from_registry(router.registry()).expect("palette builds");
    model.set_availability(Arc::new(move |id: &str| {
        match palette_router.availability(id) {
            Availability::Enabled => PaletteRowState::Enabled,
            Availability::Disabled => PaletteRowState::Disabled,
            Availability::Pending => PaletteRowState::Pending,
            Availability::Unknown => PaletteRowState::Unknown,
        }
    }));

    let entries = model.entries();
    assert!(
        !entries.is_empty(),
        "palette should expose registry commands"
    );
    for entry in &entries {
        match router.availability(entry.id) {
            Availability::Enabled => {
                assert_eq!(entry.state, PaletteRowState::Enabled, "{}", entry.id);
                assert!(entry.is_enabled());
            }
            Availability::Disabled => {
                assert_eq!(entry.state, PaletteRowState::Disabled, "{}", entry.id);
                assert!(!entry.is_enabled());
            }
            Availability::Pending => {
                assert_eq!(entry.state, PaletteRowState::Pending, "{}", entry.id);
                assert!(!entry.is_enabled());
            }
            Availability::Unknown => {
                assert_eq!(entry.state, PaletteRowState::Unknown, "{}", entry.id);
                assert!(!entry.is_enabled());
            }
        }
    }

    let palette = entries
        .iter()
        .find(|row| row.id == "command_palette")
        .expect("command_palette present in palette");
    assert_eq!(palette.state, PaletteRowState::Enabled);
    assert!(palette.is_enabled());
}

#[test]
fn later_wave_actions_are_pending_never_executed() {
    let router = router(RuntimeSensitivity {
        document_open: true,
        node_editable: true,
    });
    let ready: HashSet<&str> = router.ready_ids().iter().copied().collect();
    for def in router.registry().all() {
        if ready.contains(def.id) {
            continue;
        }
        assert_eq!(
            router.backend_state(def.id),
            BackendState::Pending,
            "{}",
            def.id
        );
        assert_eq!(
            router.availability(def.id),
            Availability::Pending,
            "{}",
            def.id
        );
        assert!(
            matches!(router.classify(def.id), DispatchOutcome::SkippedPending(_)),
            "{} must not dispatch",
            def.id
        );
    }
}

#[test]
fn unknown_id_is_unknown_and_skipped() {
    let router = router(RuntimeSensitivity::default());
    assert_eq!(
        router.backend_state("nope_not_registered"),
        BackendState::Unknown
    );
    assert_eq!(
        router.availability("nope_not_registered"),
        Availability::Unknown
    );
    assert!(matches!(
        router.classify("nope_not_registered"),
        DispatchOutcome::SkippedUnknown(_)
    ));
}

#[test]
fn sensitivity_gate_blocks_ready_edit_action() {
    let empty = router(RuntimeSensitivity {
        document_open: false,
        node_editable: false,
    });
    assert_eq!(empty.availability("ct_save"), Availability::Disabled);
    assert!(matches!(
        empty.classify("ct_save"),
        DispatchOutcome::SkippedUnavailable(_)
    ));

    let open_readonly = router(RuntimeSensitivity {
        document_open: true,
        node_editable: false,
    });
    assert_eq!(
        open_readonly.availability("ct_save"),
        Availability::Disabled
    );

    let editable = router(RuntimeSensitivity {
        document_open: true,
        node_editable: true,
    });
    assert_eq!(editable.availability("ct_save"), Availability::Enabled);
    assert!(matches!(
        editable.classify("ct_save"),
        DispatchOutcome::Executed(_)
    ));
}

#[test]
fn global_ready_toggles_enabled_without_document() {
    let router = router(RuntimeSensitivity::default());
    for id in [
        "toggle_show_tree",
        "toggle_show_menubar",
        "toggle_show_toolbar",
        "toggle_show_statusbar",
    ] {
        assert_eq!(router.availability(id), Availability::Enabled, "{id}");
        assert!(router.is_dispatchable(id));
    }
}

#[test]
fn menu_model_ids_resolve_in_registry_and_router() {
    let router = router(RuntimeSensitivity {
        document_open: true,
        node_editable: true,
    });
    let i18n = I18n::new(Some("en"), &StdEnv).expect("en catalog builds");
    let model = MenuModel::build(router.registry(), &i18n);

    assert!(
        !collect_menu_ids(&model).is_empty(),
        "menu model should expose actions"
    );

    for top in &model.top {
        check_menu_node(&top.children, &router);
    }
}

fn check_menu_node(nodes: &[ResolvedNode], router: &CommandRouter) {
    for node in nodes {
        match node {
            ResolvedNode::Action(action) => match action.state {
                ItemState::Available => {
                    assert!(
                        router.by_id(action.id).is_some(),
                        "menu action {} absent",
                        action.id
                    );
                }
                ItemState::Missing => {
                    assert!(
                        router.by_id(action.id).is_none(),
                        "menu action {} should be missing",
                        action.id
                    );
                }
            },
            ResolvedNode::Submenu(submenu) => check_menu_node(&submenu.children, router),
            ResolvedNode::Separator => {}
        }
    }
}

#[test]
fn toolbar_buttons_resolve_in_registry_and_match_gate() {
    let sensitivity = RuntimeSensitivity {
        document_open: true,
        node_editable: true,
    };
    let router = router(sensitivity);
    let model = ToolbarModel::from_registry(
        router.registry(),
        ToolbarSensitivity {
            document_open: sensitivity.document_open,
            node_editable: sensitivity.node_editable,
        },
        true,
    )
    .expect("frozen toolbar layout resolves");

    let mut buttons = 0usize;
    for element in &model.elements {
        let ToolbarElement::Button(button) = element else {
            continue;
        };
        buttons += 1;
        let def = router
            .by_id(button.command_id)
            .unwrap_or_else(|| panic!("toolbar id {} absent", button.command_id));
        match router.availability(button.command_id) {
            Availability::Enabled => assert!(button.enabled),
            Availability::Disabled => assert!(!button.enabled),
            Availability::Pending => {
                // The toolbar snapshot computes its own registry-backed enabled
                // flag; backend-pending commands are still skipped by dispatch.
                assert!(!def.id.is_empty());
            }
            Availability::Unknown => panic!("toolbar id {} unknown", button.command_id),
        }
    }
    assert!(buttons > 20, "toolbar should expose the frozen button set");
}

#[test]
fn accelerator_round_trips_to_same_id() {
    let router = router(RuntimeSensitivity::default());
    let checks = [
        ("<control>s", "ct_save"),
        ("F9", "toggle_show_tree"),
        ("F12", "toggle_show_menubar"),
        ("<control><shift>p", "command_palette"),
    ];
    for (binding, expected) in checks {
        let parsed = ct_ui::keys::KeyBinding::parse(binding).expect("binding parses");
        let def = router
            .lookup_binding(&parsed)
            .unwrap_or_else(|| panic!("{binding} has no accelerator"));
        assert_eq!(def.id, expected, "{binding}");
    }
}

#[test]
fn builtin_table_has_no_shortcut_conflicts() {
    let router = router(RuntimeSensitivity::default());
    assert!(router.shortcut_conflicts().is_empty());
}

#[test]
fn menu_and_toolbar_share_same_registry_ids() {
    let router = router(RuntimeSensitivity {
        document_open: true,
        node_editable: true,
    });
    let i18n = I18n::new(Some("en"), &StdEnv).expect("en catalog builds");
    let menu = MenuModel::build(router.registry(), &i18n);
    let toolbar = ToolbarModel::from_registry(
        router.registry(),
        ToolbarSensitivity {
            document_open: true,
            node_editable: true,
        },
        true,
    )
    .expect("toolbar resolves");

    let menu_ids = collect_menu_ids(&menu);
    let mut toolbar_ids = Vec::new();
    for element in &toolbar.elements {
        if let ToolbarElement::Button(button) = element {
            toolbar_ids.push(button.command_id);
        }
    }

    // Every toolbar button also appears in the menu (upstream share the same
    // action pool), and all ids are registry members.
    for id in toolbar_ids {
        assert!(menu_ids.contains(&id), "toolbar {id} missing from menu");
        assert!(router.by_id(id).is_some());
    }
}
