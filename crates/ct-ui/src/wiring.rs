//! Command wiring adapter: a single dispatch path shared by the three UI
//! entry points.
//!
//! Upstream (`ct_menu_actions.cc`, `ct_main_win.cc`, `ct_menu.cc`) binds the
//! same GTK action id to its menu item, toolbar button and accelerator. This
//! module reproduces that contract on the Rust side: the menu bar, toolbar and
//! keyboard routing all resolve the same stable command id through one
//! [`CommandRouter`], which decides whether the action is enabled this wave.
//!
//! The router is display-free: it never touches GPUI, documents or widgets.
//! It classifies every command id as:
//!
//! - [`BackendState::Unknown`] — the id is absent from the registry;
//! - [`BackendState::Pending`] — registered, but its action body belongs to a
//!   later wave (M9–M11); the entry stays disabled and must not trigger a fake
//!   handler;
//! - [`BackendState::Ready`] — an existing shell backend hook is present in
//!   this wave, and the runtime sensitivity gate (document open / editable)
//!   decides whether it is currently enabled.
//!
//! The actual backend call lives in the shell (`crate::app`); the router only
//! reports the outcome so the shell can decide whether to act.

use std::collections::HashSet;

use crate::commands::{ActionContext, CommandDef, CommandRegistry};
use crate::keys::KeyBinding;

/// Runtime snapshot driving the document / read-only sensitivity gate.
///
/// Mirrors the toolbar snapshot (`crate::toolbar::ToolbarSensitivity`) so the
/// menu, toolbar and shortcut entries evaluate the same gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RuntimeSensitivity {
    /// A document is open; non-global actions are disabled without one.
    pub document_open: bool,
    /// The selected node is editable; `editable` actions are disabled otherwise.
    pub node_editable: bool,
}

impl From<crate::toolbar::ToolbarSensitivity> for RuntimeSensitivity {
    fn from(value: crate::toolbar::ToolbarSensitivity) -> Self {
        Self {
            document_open: value.document_open,
            node_editable: value.node_editable,
        }
    }
}

/// Whether the action body is implemented by this shell wave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendState {
    /// No registry entry for the id.
    Unknown,
    /// Registered, but the action body belongs to M9–M11 (not implemented yet).
    Pending,
    /// An existing shell backend hook is present this wave.
    Ready,
}

/// Runtime availability after applying the sensitivity gate on top of the
/// backend state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// Ready backend and gate passes: dispatch allowed.
    Enabled,
    /// Ready backend but the gate fails (no document / read-only node).
    Disabled,
    /// Backend pending: disabled, no handler attached.
    Pending,
    /// Unknown command id.
    Unknown,
}

/// Outcome of a dispatch attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchOutcome {
    /// Reached the shell backend hook.
    Executed(String),
    /// The id is not registered.
    SkippedUnknown(String),
    /// Registered, but the action body is pending a later wave.
    SkippedPending(String),
    /// Ready backend, but the runtime gate currently blocks it.
    SkippedUnavailable(String),
}

/// Command ids whose existing shell backend hook is real and reachable this
/// wave.
///
/// The set is conservative: only commands mapped to an actual method on
/// [`crate::app::ShellApp`] or [`crate::shell_state::ShellState`] that is
/// implemented in this wave. Everything else stays [`BackendState::Pending`]
/// even when it appears in the registry, so a menu click, toolbar click or
/// accelerator cannot trigger a fake handler.
///
/// - `toggle_show_tree` / `toggle_show_menubar` / `toggle_show_toolbar` /
///   `toggle_show_statusbar`: visibility switches backed by the existing
///   `ShellState` toggle methods and render flags.
/// - `ct_save`: persisted-path save backed by the existing
///   `ShellApp::save_document` hook and the existing `ct-storage` write backend.
///   The overwrite-confirmation dialog and Save As chooser remain M11.
/// - `command_palette`: opens the T8.7 command palette overlay; the overlay
///   entity and its key forwarding are owned by the shell (`app.rs`).
pub const READY_IDS: &[&str] = &[
    "toggle_show_tree",
    "toggle_show_menubar",
    "toggle_show_toolbar",
    "toggle_show_statusbar",
    "toggle_focus_tree_text",
    "ct_save",
    "command_palette",
    // T9.5 tree structural / selection commands.
    "tree_add_node",
    "tree_add_subnode",
    "tree_node_prop",
    "tree_node_del",
    "tree_node_up",
    "tree_node_down",
    "tree_node_left",
    "tree_node_right",
    "node_bookmark",
    "node_unbookmark",
    // T9.5 editor history / clipboard / format.
    "act_undo",
    "act_redo",
    "cut_plain",
    "copy_plain",
    "paste_plain",
    "cut_row",
    "copy_row",
    "del_row",
    "fmt_bold",
    "fmt_italic",
    "fmt_underline",
    "fmt_strikethrough",
    "fmt_monospace",
    "fmt_rm",
    // T10.6 rich-content command surface (EditablePane / core write-back).
    "fmt_subscript",
    "fmt_superscript",
    "fmt_h1",
    "fmt_h2",
    "fmt_h3",
    "fmt_h4",
    "fmt_h5",
    "fmt_h6",
    "fmt_justify_left",
    "fmt_justify_center",
    "fmt_justify_right",
    "fmt_justify_fill",
    "fmt_indent",
    "fmt_unindent",
    "insert_horiz_rule",
    "handle_bull_list",
    "handle_num_list",
    "handle_todo_list",
    "handle_table",
    "table_row_add",
    "table_row_delete",
    "table_column_add",
    "table_column_left",
    "table_column_right",
    "table_row_up",
    "table_row_down",
    "table_delete",
    "dup_row",
    "mv_up_row",
    "mv_down_row",
    "handle_codebox",
    "strip_trail_spaces",
    "repl_tabs_spaces",
    "case_down",
    "case_up",
    "case_tggl",
    // T9.5 find / replace bar.
    "find_in_node",
    "find_in_allnodes",
    "find_in_node_names",
    "find_iter_fw",
    "find_iter_bw",
    "replace_in_node",
    "replace_in_allnodes",
    "replace_iter_fw",
];

/// Build the ready-id set.
fn ready_set() -> HashSet<&'static str> {
    READY_IDS.iter().copied().collect()
}

/// Pure command router shared by the menu sink, toolbar callback and shortcut
/// routing.
#[derive(Debug, Clone)]
pub struct CommandRouter {
    registry: CommandRegistry,
    ready: HashSet<&'static str>,
    sensitivity: RuntimeSensitivity,
}

impl CommandRouter {
    /// Construct the router from the built-in registry and a runtime
    /// sensitivity snapshot.
    pub fn new(registry: CommandRegistry, sensitivity: RuntimeSensitivity) -> Self {
        Self {
            registry,
            ready: ready_set(),
            sensitivity,
        }
    }

    /// Read-only access to the underlying registry.
    pub fn registry(&self) -> &CommandRegistry {
        &self.registry
    }

    /// Replace the runtime sensitivity snapshot (document open / editable).
    pub fn set_sensitivity(&mut self, sensitivity: RuntimeSensitivity) {
        self.sensitivity = sensitivity;
    }

    /// Current runtime sensitivity snapshot.
    pub fn sensitivity(&self) -> RuntimeSensitivity {
        self.sensitivity
    }

    /// Ids the existing backend hook reaches this wave.
    pub fn ready_ids(&self) -> &HashSet<&'static str> {
        &self.ready
    }

    /// Resolve the backend state of a command id.
    pub fn backend_state(&self, id: &str) -> BackendState {
        match self.registry.by_id(id) {
            None => BackendState::Unknown,
            Some(_) if self.ready.contains(id) => BackendState::Ready,
            Some(_) => BackendState::Pending,
        }
    }

    /// Whether the id reaches an existing shell backend hook this wave.
    ///
    /// This is the backend-readiness predicate injected into the menu bar and
    /// toolbar availability predicates. It does **not** evaluate the runtime
    /// sensitivity gate: the gate is still enforced by the model's base
    /// sensitivity snapshot and by [`Self::classify`] at dispatch time.
    pub fn is_ready(&self, id: &str) -> bool {
        self.backend_state(id) == BackendState::Ready
    }

    /// Apply the document / read-only gate to a registry command.
    fn gate_ok(def: &CommandDef, sensitivity: RuntimeSensitivity) -> bool {
        let context_ok = matches!(def.context, ActionContext::Global) || sensitivity.document_open;
        let edit_ok = !def.editable || sensitivity.node_editable;
        context_ok && edit_ok
    }

    /// Runtime availability of a command id.
    pub fn availability(&self, id: &str) -> Availability {
        match self.registry.by_id(id) {
            None => Availability::Unknown,
            Some(def) if self.ready.contains(id) => {
                if Self::gate_ok(def, self.sensitivity) {
                    Availability::Enabled
                } else {
                    Availability::Disabled
                }
            }
            Some(_) => Availability::Pending,
        }
    }

    /// Resolve a normalized accelerator to its registered command, if any.
    pub fn lookup_binding(&self, binding: &KeyBinding) -> Option<&CommandDef> {
        self.registry.lookup_binding(binding)
    }

    /// Look up a command by id.
    pub fn by_id(&self, id: &str) -> Option<&CommandDef> {
        self.registry.by_id(id)
    }

    /// Whether the id is reachable through any of the three entries now.
    pub fn is_dispatchable(&self, id: &str) -> bool {
        matches!(self.availability(id), Availability::Enabled)
    }

    /// Classify a dispatch request without executing it.
    pub fn classify(&self, id: &str) -> DispatchOutcome {
        match self.registry.by_id(id) {
            Some(def) if self.ready.contains(id) => {
                if Self::gate_ok(def, self.sensitivity) {
                    DispatchOutcome::Executed(def.id.to_string())
                } else {
                    DispatchOutcome::SkippedUnavailable(def.id.to_string())
                }
            }
            Some(def) => DispatchOutcome::SkippedPending(def.id.to_string()),
            None => DispatchOutcome::SkippedUnknown(id.to_string()),
        }
    }

    /// Detect accelerators that resolve to more than one command id.
    ///
    /// The registry builder already rejects conflicting bindings at construction
    /// time, so the built-in table is expected to report an empty list. This is
    /// a defensive cross-check for wiring tests and future custom overrides.
    pub fn shortcut_conflicts(&self) -> Vec<(String, Vec<&'static str>)> {
        let mut by_label: std::collections::HashMap<String, Vec<&'static str>> =
            std::collections::HashMap::new();
        for command in self.registry.all() {
            if let Some(binding) = &command.binding {
                by_label
                    .entry(binding.display())
                    .or_default()
                    .push(command.id);
            }
        }
        by_label
            .into_iter()
            .filter(|(_, ids)| ids.len() > 1)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeyBinding;

    fn router(sensitivity: RuntimeSensitivity) -> CommandRouter {
        CommandRouter::new(
            CommandRegistry::builtin().expect("builtin registry builds"),
            sensitivity,
        )
    }

    #[test]
    fn ready_ids_are_registered() {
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
    fn edit_and_import_export_actions_are_pending() {
        let router = router(RuntimeSensitivity {
            document_open: true,
            node_editable: true,
        });
        let ready: std::collections::HashSet<&str> = router.ready_ids().iter().copied().collect();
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
        }
    }

    #[test]
    fn unknown_id_is_unknown() {
        let router = router(RuntimeSensitivity::default());
        assert_eq!(
            router.backend_state("does_not_exist"),
            BackendState::Unknown
        );
        assert_eq!(router.availability("does_not_exist"), Availability::Unknown);
        assert_eq!(
            router.classify("does_not_exist"),
            DispatchOutcome::SkippedUnknown("does_not_exist".to_string())
        );
    }

    #[test]
    fn document_gate_blocks_non_global_without_document() {
        let empty = router(RuntimeSensitivity {
            document_open: false,
            node_editable: false,
        });
        // `ct_save` is Ready but context Document + editable: disabled empty.
        assert_eq!(empty.availability("ct_save"), Availability::Disabled);
        assert_eq!(
            empty.classify("ct_save"),
            DispatchOutcome::SkippedUnavailable("ct_save".to_string())
        );

        let open = router(RuntimeSensitivity {
            document_open: true,
            node_editable: false,
        });
        // Still blocked by the read-only gate.
        assert_eq!(open.availability("ct_save"), Availability::Disabled);

        let editable = router(RuntimeSensitivity {
            document_open: true,
            node_editable: true,
        });
        assert_eq!(editable.availability("ct_save"), Availability::Enabled);
        assert_eq!(
            editable.classify("ct_save"),
            DispatchOutcome::Executed("ct_save".to_string())
        );
    }

    #[test]
    fn ready_global_toggles_enabled_without_document() {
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
    fn accelerator_resolves_back_to_same_id() {
        let router = router(RuntimeSensitivity::default());
        let binding = KeyBinding::parse("<control>s").unwrap();
        let def = router.lookup_binding(&binding).expect("Ctrl+S bound");
        assert_eq!(def.id, "ct_save");
    }

    #[test]
    fn builtin_table_has_no_shortcut_conflicts() {
        let router = router(RuntimeSensitivity::default());
        assert!(
            router.shortcut_conflicts().is_empty(),
            "conflicting accelerators: {:?}",
            router.shortcut_conflicts()
        );
    }
}
