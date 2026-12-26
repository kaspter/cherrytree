#![forbid(unsafe_code)]

//! Fixtures, canonical dump, semantic diff and oracle helpers.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub mod compare;
pub mod compare_crypt;
pub mod compare_ctb;
pub mod compare_ctd;
pub mod compare_multi;
pub mod roundtrip;
pub mod unify;

/// Current canonical dump schema version.
pub const CANONICAL_DUMP_SCHEMA_VERSION: u32 = 1;

/// Absolute path to the read-only fixtures directory shipped with this crate.
#[must_use]
pub fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

/// Lists fixture files relative to the fixtures directory, sorted by path.
///
/// Meta files (`README.md`) and hidden files are excluded.
pub fn list_fixtures() -> io::Result<Vec<String>> {
    let root = fixtures_dir();
    let mut out = Vec::new();
    collect_files(&root, &root, &mut out)?;
    out.sort();
    Ok(out)
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<String>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if file_type.is_dir() {
            collect_files(root, &path, out)?;
        } else if file_type.is_file() && !name.starts_with('.') && name != "README.md" {
            let rel = path.strip_prefix(root).map_err(io::Error::other)?;
            let rel = rel
                .to_str()
                .ok_or_else(|| io::Error::other("fixture path is not valid UTF-8"))?;
            out.push(rel.replace('\\', "/"));
        }
    }
    Ok(())
}

/// Resolves a fixture name: an existing file or directory is used as-is,
/// otherwise it is looked up relative to the fixtures directory.
#[must_use]
pub fn resolve_fixture(name: &str) -> PathBuf {
    let direct = PathBuf::from(name);
    if direct.is_file() || direct.is_dir() {
        direct
    } else {
        fixtures_dir().join(name)
    }
}

/// Lowercase hex SHA-256 of a byte slice.
#[must_use]
pub fn sha256_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Lowercase hex SHA-256 of a file, streamed in chunks.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    Ok(out)
}

/// Envelope of a canonical document dump.
///
/// The detailed `document` layout is filled in by T1.7 (storage readers);
/// the envelope, schema version and serialization rules are fixed here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanonicalDump {
    /// Schema version, currently [`CANONICAL_DUMP_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// SHA-256 of the source document bytes.
    pub source_sha256: String,
    /// Document payload in the schema defined by `docs/rust/spec/canonical-dump.md`.
    pub document: serde_json::Value,
}

impl CanonicalDump {
    /// Serializes the dump with two-space indentation and a trailing newline.
    pub fn to_canonical_json(&self) -> serde_json::Result<String> {
        let mut s = serde_json::to_string_pretty(self)?;
        s.push('\n');
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha256_empty_vector() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn lists_all_upstream_fixtures() {
        let files = list_fixtures().expect("fixtures directory must be readable");
        assert_eq!(
            files.len(),
            67,
            "upstream tests/data_данные has 67 fixture files"
        );
        assert!(files.iter().any(|f| f == "test_документ.ctb"));
        assert!(
            files
                .iter()
                .any(|f| f.ends_with("MULTI_NODE_TEST_FIXTURE.ctd"))
        );
        assert!(!files.iter().any(|f| f.ends_with("README.md")));
        for f in &files {
            let p = fixtures_dir().join(f);
            let size = std::fs::metadata(&p).expect("fixture must exist").len();
            assert!(size <= 1024 * 1024, "fixture {f} exceeds 1 MiB");
        }
    }

    #[test]
    fn canonical_dump_serialization_is_stable() {
        let dump = CanonicalDump {
            schema_version: CANONICAL_DUMP_SCHEMA_VERSION,
            source_sha256: sha256_bytes(b"abc"),
            document: serde_json::json!({"nodes": []}),
        };
        let json = dump.to_canonical_json().expect("serialization must work");
        assert!(json.ends_with('\n'));
        let back: CanonicalDump = serde_json::from_str(&json).expect("round trip must parse");
        assert_eq!(back, dump);
    }
}
