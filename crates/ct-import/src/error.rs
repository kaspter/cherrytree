//! Error and warning types for the T3.5 importers.

use std::path::PathBuf;

use thiserror::Error;

/// Fatal import failure. The importer never panics on malformed input; every
/// structural or encoding problem is reported through this enum.
#[derive(Debug, Error)]
pub enum ImportError {
    /// IO failure (missing, unreadable, directory/file type mismatch, permission).
    #[error("cannot read {path}: {source}")]
    Io {
        #[source]
        source: std::io::Error,
        path: PathBuf,
    },
    /// Unrecognized / unsupported format or extension (Auto detection failure, type mismatch).
    #[error("unsupported format for {path}: {reason}")]
    UnsupportedFormat { path: PathBuf, reason: String },
    /// Structural invalid data: malformed XML, truncated binary, misaligned slices, missing required node.
    #[error("invalid data in {path}: {reason}")]
    InvalidData { path: PathBuf, reason: String },
    /// Decoding failure: v1 accepts UTF-8 only (see spec §4.1).
    #[error("encoding error in {path}: {reason}")]
    Decode { path: PathBuf, reason: String },
}

impl ImportError {
    /// Build an [`ImportError::Io`] carrying the raw io error.
    pub fn io(source: std::io::Error, path: &std::path::Path) -> Self {
        Self::Io {
            source,
            path: path.to_path_buf(),
        }
    }

    /// Build an [`ImportError::UnsupportedFormat`].
    pub fn unsupported(path: &std::path::Path, reason: impl Into<String>) -> Self {
        Self::UnsupportedFormat {
            path: path.to_path_buf(),
            reason: reason.into(),
        }
    }

    /// Build an [`ImportError::InvalidData`].
    pub fn invalid_data(path: &std::path::Path, reason: impl Into<String>) -> Self {
        Self::InvalidData {
            path: path.to_path_buf(),
            reason: reason.into(),
        }
    }

    /// Build an [`ImportError::Decode`].
    pub fn decode(path: &std::path::Path, reason: impl Into<String>) -> Self {
        Self::Decode {
            path: path.to_path_buf(),
            reason: reason.into(),
        }
    }
}

/// Non-fatal import diagnostic: dropped resources, unknown markup, degraded items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportWarning {
    /// Stable diagnostic token (e.g. `image_dropped`, `unknown_tag`, `decode_replaced`).
    pub kind: &'static str,
    /// Human-readable message.
    pub message: String,
    /// Optional owning node name the warning belongs to.
    pub node: Option<String>,
}

impl ImportWarning {
    /// Create a warning without an owning node.
    pub fn new(kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            node: None,
        }
    }

    /// Attach an owning node name.
    pub fn in_node(mut self, node: impl Into<String>) -> Self {
        self.node = Some(node.into());
        self
    }
}
