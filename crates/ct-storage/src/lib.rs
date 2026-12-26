#![forbid(unsafe_code)]

//! Storage backends: .ctb, .ctd, multifile, encrypted containers, config, backups.
//!
//! T1.2 provides the read-only SQLite `.ctb` loader in [`ctb::read`]; its
//! schema contract and compatibility matrix live in
//! `docs/rust/spec/ctb-schema.md`. T1.3 adds the read-only XML `.ctd` loader
//! in [`ctd::read`], specified by `docs/rust/spec/ctd-schema.md`.

pub mod ctb;
pub mod ctd;
