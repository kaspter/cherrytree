//! Writer for encrypted `.ctx` / `.ctz` containers (T2.3).
//!
//! The frozen contract lives in `docs/rust/spec/encrypted-multifile-write.md`.
//! The inner plaintext is produced by the existing `.ctb` / `.ctd` writers, then
//! compressed with LZMA2 and wrapped in a single-entry AES-256-SHA256 7z archive.
//! This module never touches the read side, never spawns an external `7z`/`7za`
//! process, reads the system clock, or caches the password on disk.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ct_core::Document;
use sevenz_rust2::{
    ArchiveEntry, ArchiveWriter, Password,
    encoder_options::{AesEncoderOptions, Lzma2Options},
};
use tempfile::{Builder, NamedTempFile};
use thiserror::Error;

use super::{CryptContainerKind, container_kind_for_path};
use crate::crypt::MAX_EXTRACTED_BYTES;
use crate::ctb::{CtbWriteError, save_ctb};
use crate::ctd::{CtdWriteError, render_ctd};

/// Dictionary size in bytes for the LZMA2 encoder (`d64k`, upstream `-m0=LZMA2:d64k`).
const LZMA2_DICT_SIZE: u32 = 64 * 1024;
/// Upstream `fb32` nice length for the LZMA2 encoder.
const LZMA2_NICE_LEN: u32 = 32;

/// Errors raised while writing an encrypted `.ctx` / `.ctz` container.
///
/// The variant set is frozen by `encrypted-multifile-write.md` §2.3.1; no
/// additional public variant may be introduced without an A0/A1 spec change.
#[derive(Debug, Error)]
pub enum CryptWriteError {
    /// Target path is unusable: empty path, parent missing or not a directory,
    /// target exists as a directory/symlink, or illegal path component.
    #[error("invalid path {path}: {reason}")]
    InvalidPath {
        /// Path the caller requested.
        path: PathBuf,
        /// Short diagnostic reason.
        reason: String,
    },

    /// The outer file extension is neither `.ctx` nor `.ctz`.
    #[error("unsupported encrypted container extension: {path}")]
    UnsupportedExtension {
        /// Path that was inspected.
        path: PathBuf,
    },

    /// The supplied password is empty; the storage API writes exactly one explicit
    /// attempt and does not re-prompt interactively.
    #[error("password must not be empty")]
    EmptyPassword,

    /// Filesystem / temporary-file / rename / sync failure.
    #[error("cannot write {path}: {source}")]
    Io {
        /// Target path the caller requested.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: io::Error,
    },

    /// Inner `.ctb` document serialization failed (`save_ctb`).
    #[error(transparent)]
    InnerCtb(#[from] CtbWriteError),

    /// Inner `.ctd` document serialization failed (`render_ctd`).
    #[error(transparent)]
    InnerCtd(#[from] CtdWriteError),

    /// 7z encoder / archive serialization failure.
    #[error("7z archive write error: {0}")]
    Archive(String),

    /// Document invariant that cannot be persisted (illegal id, unsupported model
    /// element, inner document exceeds the size limit).
    #[error("invalid document: {0}")]
    InvalidDocument(String),

    /// `ct-core` tree invariant failure propagated from the model.
    #[error(transparent)]
    Core(#[from] ct_core::CoreError),
}

/// Persist the document as an encrypted `.ctx` or `.ctz` single-entry 7z archive.
///
/// The inner plaintext is produced via `ctb::save_ctb` (`.ctx`) or
/// `ctd::render_ctd` (`.ctz`), compressed with LZMA2 and wrapped in an AES-256
/// encrypted 7z container to `path`. The archive is written to a same-directory
/// temporary file and renamed atomically; on failure the original target, if
/// any, is left byte-identical and all temporary files are removed.
pub fn save_encrypted(
    path: impl AsRef<Path>,
    document: &Document,
    password: &str,
) -> Result<(), CryptWriteError> {
    let path = path.as_ref();

    // §3.1 step 1: extension recognition happens before any filesystem touch.
    let container =
        container_kind_for_path(path).ok_or_else(|| CryptWriteError::UnsupportedExtension {
            path: path.to_path_buf(),
        })?;

    // §3.1 step 1: empty password is rejected before serializing or touching disk.
    if password.is_empty() {
        return Err(CryptWriteError::EmptyPassword);
    }

    validate_target(path)?;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));

    // §3.1 step 2: produce the inner plaintext bytes (CTB via an anonymous
    // temporary SQLite file; CTD straight from the in-memory renderer).
    let (inner_bytes, entry_name) = build_inner(document, container, parent, path)?;

    // §3.1 step 3–4: assemble the single-entry archive in a sibling temp file
    // with the `.ctx-write-`/`.ctz-write-` prefix and `.tmp` suffix.
    let archive_prefix = match container {
        CryptContainerKind::Ctx => ".ctx-write-",
        CryptContainerKind::Ctz => ".ctz-write-",
    };
    let mut archive_temp = Builder::new()
        .prefix(archive_prefix)
        .suffix(".tmp")
        .tempfile_in(parent)
        .map_err(|source| CryptWriteError::Io {
            path: path.to_path_buf(),
            source,
        })?;

    let mut writer = ArchiveWriter::new(archive_temp.as_file_mut())
        .map_err(|error| CryptWriteError::Archive(error.to_string()))?;
    writer.set_encrypt_header(false);
    writer.set_content_methods(build_methods(password));

    let entry = ArchiveEntry::new_file(entry_name);
    writer
        .push_archive_entry(entry, Some(inner_bytes.as_slice()))
        .map_err(|error| CryptWriteError::Archive(error.to_string()))?;
    writer
        .finish()
        .map_err(|error| CryptWriteError::Archive(error.to_string()))?;

    archive_temp
        .as_file_mut()
        .sync_all()
        .map_err(|source| CryptWriteError::Io {
            path: path.to_path_buf(),
            source,
        })?;

    // §3.1 step 4–5: atomic rename over the target; the anonymous temp file is
    // removed by the `NamedTempFile` drop on any failure path.
    archive_temp
        .persist(path)
        .map_err(|error| CryptWriteError::Io {
            path: path.to_path_buf(),
            source: error.error,
        })?;
    Ok(())
}

/// Validate the target path without touching the inner serialization.
fn validate_target(path: &Path) -> Result<(), CryptWriteError> {
    if path.as_os_str().is_empty() {
        return Err(CryptWriteError::InvalidPath {
            path: path.to_path_buf(),
            reason: "path is empty".to_owned(),
        });
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.exists() {
        return Err(CryptWriteError::InvalidPath {
            path: path.to_path_buf(),
            reason: "parent directory does not exist".to_owned(),
        });
    }
    if !parent.is_dir() {
        return Err(CryptWriteError::InvalidPath {
            path: path.to_path_buf(),
            reason: "parent is not a directory".to_owned(),
        });
    }
    if let Ok(metadata) = fs::symlink_metadata(path) {
        if metadata.is_symlink() {
            return Err(CryptWriteError::InvalidPath {
                path: path.to_path_buf(),
                reason: "target must not be a symbolic link".to_owned(),
            });
        }
        if metadata.is_dir() {
            return Err(CryptWriteError::InvalidPath {
                path: path.to_path_buf(),
                reason: "target is a directory".to_owned(),
            });
        }
    }
    Ok(())
}

/// Produce the inner plaintext bytes and the fixed canonical entry name.
fn build_inner(
    document: &Document,
    container: CryptContainerKind,
    parent: &Path,
    path: &Path,
) -> Result<(Vec<u8>, &'static str), CryptWriteError> {
    match container {
        CryptContainerKind::Ctx => {
            // Anonymous SQLite temp file inside the target parent; the archive
            // entry name never derives from this temporary file name.
            let inner_temp =
                NamedTempFile::new_in(parent).map_err(|source| CryptWriteError::Io {
                    path: path.to_path_buf(),
                    source,
                })?;
            let inner_path = inner_temp.path().to_path_buf();
            save_ctb(&inner_path, document)?;
            let bytes = fs::read(&inner_path).map_err(|source| CryptWriteError::Io {
                path: path.to_path_buf(),
                source,
            })?;
            // Detach behavior: dropping the anonymous temp removes the SQLite file
            // before the archive stage proceeds.
            drop(inner_temp);
            check_inner_size(bytes.len())?;
            Ok((bytes, "7zr.ctb"))
        }
        CryptContainerKind::Ctz => {
            let xml = render_ctd(document)?;
            let bytes = xml.into_bytes();
            check_inner_size(bytes.len())?;
            Ok((bytes, "7zr.ctd"))
        }
    }
}

/// Reject inner documents above the decoder size budget (§2.5).
fn check_inner_size(len: usize) -> Result<(), CryptWriteError> {
    if u64::try_from(len).map_err(|_| {
        CryptWriteError::InvalidDocument("inner document size overflows u64".to_owned())
    })? > MAX_EXTRACTED_BYTES
    {
        return Err(CryptWriteError::InvalidDocument(format!(
            "inner document is {len} bytes, exceeds limit {MAX_EXTRACTED_BYTES} bytes"
        )));
    }
    Ok(())
}

/// Assemble the encoder method chain: AES-256-SHA256 (outer) over LZMA2 (inner).
///
/// Method order mirrors the upstream `p7za_archive` command: the raw document is
/// compressed first, then encrypted. The AES options carry a random 16-byte
/// salt and random IV, with the 7-Zip default `num_cycles_power = 19`.
fn build_methods(password: &str) -> Vec<sevenz_rust2::EncoderConfiguration> {
    let mut lzma2 = Lzma2Options::from_level(1);
    lzma2.set_dictionary_size(LZMA2_DICT_SIZE);
    lzma2.set_nice_len(LZMA2_NICE_LEN);
    let aes = AesEncoderOptions::new(Password::from(password));
    vec![aes.into(), lzma2.into()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypt::load_encrypted;
    use ct_core::{Document, NodeContent, NodeData, NodeEntry, NodeId};

    fn fixture_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ct-testkit/fixtures")
            .join(name)
    }

    fn minimal_document() -> Document {
        let mut document = Document::new();
        let data = NodeData::new("root");
        let content = NodeContent::from_plain_text("hello");
        document
            .tree
            .append_child(NodeId::ROOT, NodeId::new(1), NodeEntry::new(data, content))
            .expect("insert root node");
        document
    }

    #[test]
    fn crypt_write_ctx_roundtrips_through_reader() {
        let source =
            crate::ctb::load_ctb(&fixture_path("test_документ.ctb")).expect("plaintext ctb loads");
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("roundtrip.ctx");
        save_encrypted(&out, &source.document, "7zr").expect("save .ctx");

        let loaded = load_encrypted(&out, "7zr").expect("load back");
        assert_eq!(loaded.container, CryptContainerKind::Ctx);
        assert_eq!(loaded.entry_name, "7zr.ctb");
        assert_eq!(loaded.document.tree.len(), source.document.tree.len());
        assert_eq!(
            loaded.document.tree.preorder(),
            source.document.tree.preorder()
        );
    }

    #[test]
    fn crypt_write_ctz_roundtrips_through_reader() {
        let source =
            crate::ctd::load_ctd(fixture_path("test_документ.ctd")).expect("plaintext ctd loads");
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("roundtrip.ctz");
        save_encrypted(&out, &source.document, "7zr").expect("save .ctz");

        let loaded = load_encrypted(&out, "7zr").expect("load back");
        assert_eq!(loaded.container, CryptContainerKind::Ctz);
        assert_eq!(loaded.entry_name, "7zr.ctd");
        assert_eq!(
            loaded.document.tree.preorder(),
            source.document.tree.preorder()
        );
    }

    #[test]
    fn crypt_write_empty_document_roundtrips() {
        let document = Document::new();
        let dir = tempfile::tempdir().expect("tempdir");
        for name in ["empty.ctx", "empty.ctz"] {
            let out = dir.path().join(name);
            save_encrypted(&out, &document, "7zr").expect("save empty document");
            let loaded = load_encrypted(&out, "7zr").expect("load back");
            assert!(loaded.document.tree.is_empty());
        }
    }

    #[test]
    fn crypt_write_unicode_password_roundtrips() {
        let document = minimal_document();
        for password in ["пароль", "密码", "emoji 🔑", "space separated"] {
            let dir = tempfile::tempdir().expect("tempdir");
            let out = dir.path().join("unicode.ctz");
            save_encrypted(&out, &document, password).expect("save with unicode password");
            let loaded = load_encrypted(&out, password).expect("roundtrip with same password");
            assert_eq!(loaded.document.tree.preorder(), document.tree.preorder());
        }
    }

    #[test]
    fn crypt_write_rejects_empty_password_without_touching_fs() {
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("nope.ctx");
        let error = save_encrypted(&out, &minimal_document(), "").expect_err("empty password");
        assert!(matches!(error, CryptWriteError::EmptyPassword));
        assert!(!out.exists());
    }

    #[test]
    fn crypt_write_rejects_unsupported_extension_before_io() {
        let dir = tempfile::tempdir().expect("tempdir");
        for name in ["doc.ctb", "doc.ctd", "doc", "doc.txt"] {
            let out = dir.path().join(name);
            let error =
                save_encrypted(&out, &minimal_document(), "7zr").expect_err("bad extension");
            assert!(matches!(
                error,
                CryptWriteError::UnsupportedExtension { .. }
            ));
            assert!(!out.exists());
        }
    }

    #[test]
    fn crypt_write_rejects_missing_parent() {
        let out = PathBuf::from("/nonexistent/ct-t23/roundtrip.ctx");
        let error = save_encrypted(&out, &minimal_document(), "7zr").expect_err("missing parent");
        assert!(matches!(error, CryptWriteError::InvalidPath { .. }));
    }

    #[test]
    fn crypt_write_atomic_replaces_existing_target_without_temp_left() {
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("replace.ctx");
        // Pre-existing target with old bytes.
        fs::write(&out, b"old").expect("write old target");
        save_encrypted(&out, &minimal_document(), "7zr").expect("save over target");
        assert!(out.exists());
        // Second write must be idempotent and leave no temp files.
        save_encrypted(&out, &minimal_document(), "7zr").expect("second write");
        let entries = fs::read_dir(dir.path()).expect("read dir");
        for entry in entries {
            let name = entry.expect("entry").file_name();
            let name = name.to_string_lossy();
            assert!(!name.contains(".tmp"), "unexpected temp file {name}");
        }
        let loaded = load_encrypted(&out, "7zr").expect("read replaced target");
        assert_eq!(loaded.document.tree.preorder(), [NodeId::new(1)]);
    }

    #[test]
    fn crypt_write_archive_has_single_canonical_entry() {
        use sevenz_rust2::{ArchiveReader, Password as ReaderPassword};
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("single.ctz");
        save_encrypted(&out, &minimal_document(), "7zr").expect("save");
        let file = fs::File::open(&out).expect("open archive");
        let reader = ArchiveReader::new(file, ReaderPassword::from("7zr")).expect("open reader");
        let files = &reader.archive().files;
        assert_eq!(files.len(), 1);
        assert!(!files[0].is_directory());
        assert_eq!(files[0].name(), "7zr.ctd");
    }

    #[test]
    fn crypt_write_wrong_password_fails() {
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("secret.ctx");
        save_encrypted(&out, &minimal_document(), "correct-password").expect("save");
        let error = load_encrypted(&out, "wrong-password").expect_err("wrong password must fail");
        assert!(matches!(
            error,
            crate::crypt::CryptError::BadPasswordOrCorrupt(_)
        ));
    }
}
