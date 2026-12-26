#![forbid(unsafe_code)]

//! Storage backends: .ctb, .ctd, multifile, encrypted containers, config, backups.
//!
//! T1.2 provides the read-only SQLite `.ctb` loader in [`ctb::read`]; its
//! schema contract and compatibility matrix live in
//! `docs/rust/spec/ctb-schema.md`. T1.3 adds the read-only XML `.ctd` loader
//! in [`ctd::read`], specified by `docs/rust/spec/ctd-schema.md`. T1.5 adds
//! the read-only 7z AES encrypted container loader in [`crypt::read`],
//! specified by `docs/rust/spec/crypt-container.md`.

pub mod backup;
pub mod config;
pub mod crypt;
pub mod ctb;
pub mod ctd;
pub mod multifile;
