//! Errors produced by the storage markup parser.

use thiserror::Error;

/// Errors returned while converting node rich-text markup to/from the
/// frozen `ct-core` document model.
#[derive(Debug, Error)]
pub enum FormatError {
    /// The input markup is malformed XML (syntax error, mismatched tags,
    /// undeclared entity, …). The parser never panics on bad input.
    #[error("invalid XML markup: {0}")]
    Xml(String),
}
