//! Mutable shell state shared by the GPUI view and later task slots.
//!
//! The shell owns the window title, geometry, visibility toggles, active theme
//! id, the document lifecycle state (no document / opened / dirty / pending
//! confirmation) and deferred slots for the menu bar (T8.2), toolbar (T8.3),
//! tree sidebar (T4.2), read-only rendering view (T4.3) and status bar (T8.4).
//! Slots are markers today; later tasks attach real views behind these same
//! fields without changing the shell state contract.

use crate::config::{UiConfig, Visibility, WindowGeometry};
use crate::lifecycle::DocumentLifecycle;

/// Attachment state of a deferred view slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Slot {
    /// No view attached yet.
    #[default]
    Empty,
    /// Slot reserved for a later task; the shell keeps an empty region behind
    /// it without rendering placeholder text or synthetic data.
    Reserved,
    /// A view is attached (set by the owning task).
    Attached,
}

/// Deferred view slots in the main window layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ViewSlots {
    pub menu_bar: Slot,
    pub toolbar: Slot,
    pub tree: Slot,
    pub editor: Slot,
    pub statusbar: Slot,
}

/// Shell state owned by the main window entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellState {
    /// Window title (document name falls back to the application name).
    pub title: String,
    pub geometry: WindowGeometry,
    pub visibility: Visibility,
    /// Active style-scheme id; resolved against the theme registry at render.
    pub theme_id: String,
    pub slots: ViewSlots,
    /// Active-document lifecycle: state, dirty flag and persisted path.
    pub lifecycle: DocumentLifecycle,
}

impl ShellState {
    /// Build the initial state from the resolved startup configuration.
    pub fn from_config(config: &UiConfig, app_name: &str) -> Self {
        Self {
            title: app_name.to_string(),
            geometry: config.geometry.clone(),
            visibility: config.visibility.clone(),
            theme_id: config.theme_id.clone(),
            slots: ViewSlots {
                menu_bar: Slot::Reserved,
                toolbar: Slot::Reserved,
                tree: Slot::Reserved,
                editor: Slot::Reserved,
                statusbar: Slot::Reserved,
            },
            lifecycle: DocumentLifecycle::new_empty(),
        }
    }

    /// Switch the active theme scheme id. Unknown ids are resolved to defaults
    /// by the theme registry; this method does not validate the id itself.
    pub fn set_theme(&mut self, scheme_id: impl Into<String>) {
        self.theme_id = scheme_id.into();
    }

    /// Toggle a visibility flag by slot name; returns the new state.
    pub fn toggle_menu_bar(&mut self) -> bool {
        self.visibility.menubar = !self.visibility.menubar;
        self.visibility.menubar
    }

    pub fn toggle_toolbar(&mut self) -> bool {
        self.visibility.toolbar = !self.visibility.toolbar;
        self.visibility.toolbar
    }

    pub fn toggle_statusbar(&mut self) -> bool {
        self.visibility.statusbar = !self.visibility.statusbar;
        self.visibility.statusbar
    }

    pub fn toggle_tree(&mut self) -> bool {
        self.visibility.tree = !self.visibility.tree;
        self.visibility.tree
    }

    /// Read-only access to the active-document lifecycle.
    pub fn lifecycle(&self) -> &DocumentLifecycle {
        &self.lifecycle
    }

    /// Mutable access to the active-document lifecycle (shell entry hooks).
    pub fn lifecycle_mut(&mut self) -> &mut DocumentLifecycle {
        &mut self.lifecycle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_from_config_and_applies_theme() {
        let config = UiConfig::defaults();
        let mut state = ShellState::from_config(&config, "CherryTree RustCT");
        assert_eq!(state.title, "CherryTree RustCT");
        assert_eq!(state.theme_id, "user-1");
        assert!(matches!(state.slots.tree, Slot::Reserved));

        state.set_theme("cobalt-darkened");
        assert_eq!(state.theme_id, "cobalt-darkened");
    }

    #[test]
    fn toggles_visibility() {
        let config = UiConfig::defaults();
        let mut state = ShellState::from_config(&config, "x");
        // Defaults: tree / menu bar / status bar are visible.
        assert!(!state.toggle_tree());
        assert!(state.toggle_tree());
        assert!(!state.toggle_menu_bar());
        assert!(state.toggle_menu_bar());
        assert!(!state.toggle_statusbar());
        assert!(state.toggle_statusbar());
    }
}
