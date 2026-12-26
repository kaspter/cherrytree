#![forbid(unsafe_code)]

//! Storage backends: .ctb, .ctd, multifile, encrypted containers, config, backups.
//!
//! T1.2 provides the read-only SQLite `.ctb` loader in [`ctb::read`]; its
//! schema contract and compatibility matrix live in
//! `docs/rust/spec/ctb-schema.md`.

pub mod ctb;
