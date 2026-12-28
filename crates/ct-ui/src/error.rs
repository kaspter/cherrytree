//! Shell-level error types for `ct-ui`.
//!
//! All public fallible surfaces return [`UiError`] (or a sub-module specific
//! error that converts into it). Input problems are reported as diagnostic
//! values; they never trigger a panic.

use std::path::PathBuf;

/// Aggregate error for the GPUI shell boot and its pure logic modules.
#[derive(Debug, Clone, thiserror::Error)]
pub enum UiError {
    /// A config file could not be read or parsed (delegated to `ct-storage`).
    #[error("config error at {path:?}: {source}")]
    Config {
        /// File that was being loaded (may be absent for parse-only calls).
        path: Option<PathBuf>,
        /// Underlying storage config error.
        source: ct_storage::config::ConfigError,
    },

    /// A theme style-scheme XML could not be parsed.
    #[error("theme scheme error: {0}")]
    Theme(#[from] crate::theme::ThemeError),

    /// The command registry contains a conflicting accelerator.
    #[error("command registry error: {0}")]
    Commands(#[from] crate::commands::RegistryError),

    /// An accelerator string could not be parsed.
    #[error("shortcut parse error: {0}")]
    Shortcut(#[from] crate::keys::KeyParseError),

    /// Requested theme id is not present in the registry.
    #[error("unknown theme scheme id: {0}")]
    UnknownTheme(String),

    /// Import controller failure (delegated to `ct-import` through the
    /// controller's own error type; lower importer errors do not appear here).
    #[error("import error: {0}")]
    Import(#[from] crate::import_export::ImportControllerError),

    /// Export controller failure (delegated to `ct-export` through the
    /// controller's own error type).
    #[error("export error: {0}")]
    Export(#[from] crate::import_export::ExportControllerError),
}
