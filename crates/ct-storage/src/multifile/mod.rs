//! Read-only directory-based CherryTree multifile loader (T1.6).
//!
//! Loads a CherryTree multi-file directory (`subnodes.lst` / `bookmarks.lst` /
//! `<id>/node.xml` / sha256-named external blobs) into the frozen
//! `ct-core` document model. The upstream contract, error matrix and security
//! boundaries are documented in `docs/rust/spec/multifile-schema.md` (owned by
//! A1). This module only reads: it never writes, renames or deletes anything
//! under the source directory, never touches backup/config locations, and uses
//! no `unsafe` code.

pub mod read;

pub use read::{MultifileError, MultifileLoadResult, load_multifile};
