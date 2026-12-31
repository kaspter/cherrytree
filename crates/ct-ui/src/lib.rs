//! GPUI shell for the CherryTree Rust reimplementation.
//!
//! T4.1 delivers the bootable main window shell: command registry, shortcut
//! mapping, theme scheme loading, startup configuration and the placeholder
//! layout slots consumed by T4.2 (tree sidebar), T4.3 (read-only rendering)
//! and T4.4 (status bar). The pure logic modules ([`commands`], [`keys`],
//! [`theme`], [`config`], [`shell_state`]) are display-free and unit-tested
//! headless; only [`app`] touches GPUI types.
//!
//! T4.4 adds the status bar / bookmark / link navigation / read-only models
//! and adapter traits: [`statusbar`], [`bookmarks`], [`navigation`],
//! [`readonly`]. These are display-free; T4.2/T4.3 implement the tree and
//! rendering adapters and the GPUI views attach behind the reserved slots.
//!
//! T8.1 assembles the real main-window layout (menu/toolbar/body/status bar
//! regions) and the display-free document lifecycle ([`lifecycle`]): no
//! document, opened (clean), dirty and pending-confirmation states, with the
//! new/open/save/close entry hooks wired to the existing storage backends.
//!
//! T8.5 indexes the upstream theme schemes, tree-explorer color tokens,
//! dynamic CSS widget metrics, font roles and action-icon stock resolution
//! ([`style_sheet`]); all display-free data, no GPUI view attached here.
//!
//! Spec: `docs/rust/spec/ui-shell.md`, `docs/rust/spec/statusbar-navigation.md`.

#![forbid(unsafe_code)]

pub mod app;
pub mod bookmarks;
mod click_id;
pub mod command_palette;
pub mod commands;
pub mod config;
pub mod dialogs;
pub mod doc_session;
pub mod error;
pub mod find_bar;
pub mod find_dialog;
pub mod i18n;
pub mod import_export;
pub mod keys;
pub mod lifecycle;
pub mod menu_bar;
pub mod multi_node;
pub mod navigation;
pub mod palette_view;
pub mod prefs;
pub mod readonly;
pub mod rich_ops;
pub mod shell_state;
pub mod state_machine;
pub mod statusbar;
pub mod style_sheet;
pub mod terminal_panel;
pub mod theme;
pub mod title_bar;
pub mod toolbar;
pub mod tree;
pub mod wiring;

pub use error::UiError;
pub use i18n::{Catalog, EnvLookup, I18n, Locale, PoParseError, StdEnv, parse_po, resolve_locale};
pub use import_export::{
    ExportCommand, ExportControllerError, ExportFormat, ExportOutcome, ExportRequest, ExportScope,
    ImportCommand, ImportControllerError, ImportOutcome, ImportParent, ImportRequest,
    map_export_command, map_import_command, run_export, run_import,
};
