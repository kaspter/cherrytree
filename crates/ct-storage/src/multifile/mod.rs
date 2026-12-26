//! Directory-based CherryTree multi-file storage (T1.6 reader, T2.3 writer).
//!
//! Loads / saves a multi-file directory (`subnodes.lst` / `bookmarks.lst` /
//! `<id>/node.xml` / sha256-named external blobs) into the frozen `ct-core`
//! document model. The upstream contract, error matrix and security boundaries
//! are documented in `docs/rust/spec/multifile-schema.md` (owned by A1). The
//! reader never writes; the writer (T2.3) never touches backup/config locations
//! and uses no `unsafe` code.

pub mod read;
pub mod write;

pub use read::{MultifileError, MultifileLoadResult, load_multifile};
pub use write::{MultifileWriteError, save_multifile};
