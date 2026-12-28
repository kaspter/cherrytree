//! Fixture and oracle path resolution for the T6.6 harness.
//!
//! The benchmark consumes shipped test fixtures read-only; paths are resolved
//! relative to the repository root (the harness crate lives in `bench/`).

use std::path::{Path, PathBuf};

/// Repository root (parent of the `bench/` crate directory).
#[must_use]
pub fn repo_root() -> PathBuf {
    let manifest = std::env!("CARGO_MANIFEST_DIR");
    Path::new(manifest)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Directory containing the read-only shipped fixtures.
#[must_use]
pub fn fixtures_dir() -> PathBuf {
    repo_root().join("crates/ct-testkit").join("fixtures")
}

/// A shipped fixture by file name.
#[must_use]
pub fn fixture(name: &str) -> PathBuf {
    fixtures_dir().join(name)
}

/// Oracle binary path: `CT_ORACLE_BIN` override, otherwise the built-in location.
#[must_use]
pub fn oracle_binary() -> PathBuf {
    std::env::var("CT_ORACLE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|_| repo_root().join("out/oracle-src/build/cherrytree"))
}
