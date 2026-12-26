//! CherryTree `.ctb` SQLite storage support.
//!
//! T1.2 owns the read-only loader and the lossless raw-table snapshot used by
//! the canonical comparison harness; T2.1 adds the transactional atomic writer.
//! The detailed schema and compatibility matrix are documented in
//! `docs/rust/spec/ctb-schema.md`.

pub mod read;
pub mod write;

pub use read::{CtbLoadResult, CtbSchema, RawCell, RawTable, RawTables, StorageError, load_ctb};
pub use write::{CtbWriteError, save_ctb};
