//! Read-only `.ctx` / `.ctz` encrypted container loader.
//!
//! Upstream CherryTree stores encrypted documents as single-entry 7z AES
//! archives produced by `CtP7zaIface::p7za_archive` and unpacked by
//! `p7za_extract` (`src/ct/ct_p7za_iface.cc`, `src/ct/ct_storage_control.cc`
//! `_extract_file`). `.ctx` wraps one `.ctb` SQLite database and `.ctz` wraps
//! one `.ctd` XML file (`CtTmp::getHiddenFilePath`).
//!
//! This module extracts the single archive entry in memory (never using the
//! archive entry name as a filesystem path), validates the wrapper/entry
//! relationship, and routes the decoded bytes through the existing read-only
//! `.ctb` / `.ctd` loaders. The container contract and fixture evidence live
//! in `docs/rust/spec/crypt-container.md`.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use ct_core::{Document, StorageKind};
use sevenz_rust2::{ArchiveReader, Error as SevenZError, Password};
use tempfile::NamedTempFile;
use thiserror::Error;

use crate::ctb::{StorageError, load_ctb};
use crate::ctd::{CtdError, parse_ctd_bytes};

/// Maximum decoder/header memory budget in KiB (512 MiB).
///
/// Passed to `sevenz_rust2::ArchiveReader::new_with_memory_limit`; the crate's
/// default is effectively unbounded (`usize::MAX / 1024`).
pub const MAX_DECODER_MEMORY_KIB: usize = 512 * 1024;

/// Maximum extracted inner document size in bytes (512 MiB).
///
/// Checked against the declared entry size before decoding and enforced again
/// with a bounded reader while decoding an untrusted archive.
pub const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;

/// Encrypted container kind inferred from the outer file extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CryptContainerKind {
    /// `.ctx`: 7z AES archive wrapping one `.ctb` SQLite database.
    Ctx,
    /// `.ctz`: 7z AES archive wrapping one `.ctd` XML document.
    Ctz,
}

impl CryptContainerKind {
    /// Canonical lowercase token (`ctx` / `ctz`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ctx => "ctx",
            Self::Ctz => "ctz",
        }
    }

    /// Extension expected for the inner document entry (`ctb` / `ctd`).
    pub const fn expected_inner_extension(self) -> &'static str {
        match self {
            Self::Ctx => "ctb",
            Self::Ctz => "ctd",
        }
    }

    /// Core storage kind of the inner plaintext document (`Ctb` / `Ctd`).
    pub const fn inner_storage_kind(self) -> StorageKind {
        match self {
            Self::Ctx => StorageKind::Ctb,
            Self::Ctz => StorageKind::Ctd,
        }
    }

    /// Core storage kind of the encrypted container (`Ctx` / `Ctz`).
    pub const fn storage_kind(self) -> StorageKind {
        match self {
            Self::Ctx => StorageKind::Ctx,
            Self::Ctz => StorageKind::Ctz,
        }
    }
}

/// Errors raised while reading an encrypted `.ctx` / `.ctz` container.
#[derive(Debug, Error)]
pub enum CryptError {
    /// The outer file extension is neither `.ctx` nor `.ctz`.
    #[error("unsupported encrypted container extension: {}", .path.display())]
    UnsupportedExtension {
        /// Path that was inspected.
        path: PathBuf,
    },
    /// The outer container could not be opened or read.
    #[error("cannot read encrypted container {}: {source}", .path.display())]
    Io {
        /// Container path that failed.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: io::Error,
    },
    /// The input is not a 7z archive.
    #[error("not a 7z archive: {0}")]
    NotArchive(String),
    /// The archive requires a password but none was supplied.
    #[error("password required for encrypted archive")]
    PasswordRequired,
    /// Wrong password or corrupted/unsupported encrypted payload.
    ///
    /// 7z AES failures surface as password/decompression/checksum errors and
    /// cannot always be distinguished from ciphertext corruption.
    #[error("wrong password or corrupt encrypted archive: {0}")]
    BadPasswordOrCorrupt(String),
    /// The archive uses a feature this reader does not support.
    #[error("unsupported 7z archive feature: {0}")]
    UnsupportedArchive(String),
    /// The archive does not contain exactly one entry.
    #[error("archive must contain exactly one entry, found {found}")]
    UnexpectedEntryCount {
        /// Number of entries reported by the archive header.
        found: usize,
    },
    /// The single archive entry is not a regular file stream.
    #[error("archive entry '{entry}' is not a regular file stream")]
    InvalidEntry {
        /// Entry name reported by the archive header.
        entry: String,
    },
    /// The inner document extension does not match the container extension.
    #[error("archive entry '{entry}' has extension '{actual}', expected '.{expected}'")]
    InnerKindMismatch {
        /// Entry name reported by the archive header.
        entry: String,
        /// Expected extension token without leading dot.
        expected: &'static str,
        /// Actual extension token, or `(none)` when absent/invalid.
        actual: String,
    },
    /// The declared or decoded entry size exceeds [`MAX_EXTRACTED_BYTES`].
    #[error("archive entry '{entry}' size {size} exceeds limit {limit} bytes")]
    SizeLimitExceeded {
        /// Entry name reported by the archive header.
        entry: String,
        /// Size that triggered the limit (header-declared or bounded-decode observed).
        size: u64,
        /// Configured limit in bytes.
        limit: u64,
    },
    /// Decoded bytes do not match the entry size declared in the header.
    #[error("archive entry '{entry}' produced {actual} bytes, header declares {declared}")]
    EntrySizeMismatch {
        /// Entry name reported by the archive header.
        entry: String,
        /// Declared uncompressed size.
        declared: u64,
        /// Actual decoded size.
        actual: u64,
    },
    /// Archive decoding hit a memory or resource limit.
    #[error("encrypted archive exceeds resource limits: {0}")]
    ResourceLimit(String),
    /// Other 7z container or entry-stream error.
    #[error("7z archive error: {0}")]
    Archive(String),
    /// Error creating or writing the temporary `.ctb` backing file.
    #[error("temporary file error: {0}")]
    TempIo(#[from] io::Error),
    /// The decoded inner `.ctb` document is invalid.
    #[error(transparent)]
    Ctb(#[from] StorageError),
    /// The decoded inner `.ctd` document is invalid.
    #[error(transparent)]
    Ctd(#[from] CtdError),
}

/// In-memory result of decrypting and unpacking one encrypted container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedCrypt {
    /// Container kind inferred from the outer path extension.
    pub container: CryptContainerKind,
    /// Single archive entry name as recorded in the 7z header.
    pub entry_name: String,
    /// Decoded inner document bytes.
    pub bytes: Vec<u8>,
}

/// Loaded encrypted document model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CryptLoadResult {
    /// Container kind inferred from the outer path extension.
    pub container: CryptContainerKind,
    /// Single archive entry name as recorded in the 7z header.
    pub entry_name: String,
    /// Core storage kind of the decrypted plaintext document (`Ctb` / `Ctd`).
    pub inner_kind: StorageKind,
    /// Projected core document; `storage_kind` is `Some(Ctx)` or `Some(Ctz)`.
    pub document: Document,
}

/// Infer the encrypted container kind from a path extension (ASCII
/// case-insensitive `.ctx` / `.ctz`).
pub fn container_kind_for_path(path: &Path) -> Option<CryptContainerKind> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "ctx" => Some(CryptContainerKind::Ctx),
        "ctz" => Some(CryptContainerKind::Ctz),
        _ => None,
    }
}

/// Decrypt and extract the single inner document from a `.ctx` / `.ctz` file.
///
/// The archive must contain exactly one regular file entry whose extension
/// matches the container (`.ctx` → `.ctb`, `.ctz` → `.ctd`). Entry names are
/// never used as filesystem paths; bytes are returned in memory.
pub fn extract_encrypted(
    path: impl AsRef<Path>,
    password: &str,
) -> Result<ExtractedCrypt, CryptError> {
    let path = path.as_ref();
    let container =
        container_kind_for_path(path).ok_or_else(|| CryptError::UnsupportedExtension {
            path: path.to_path_buf(),
        })?;
    let file = File::open(path).map_err(|source| CryptError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut reader = ArchiveReader::new_with_memory_limit(
        file,
        Password::from(password),
        MAX_DECODER_MEMORY_KIB,
    )
    .map_err(map_sevenz_error)?;

    let (entry_name, declared_size) = validate_single_entry(&reader, container)?;

    let mut bytes = Vec::new();
    let mut observed_overflow = false;
    let iteration = reader.for_each_entries(|_entry, entry_reader| {
        let mut limited = entry_reader.take(MAX_EXTRACTED_BYTES + 1);
        limited.read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_EXTRACTED_BYTES {
            observed_overflow = true;
            return Err(SevenZError::Other(
                "extracted entry exceeds size limit".into(),
            ));
        }
        Ok(true)
    });
    if observed_overflow {
        return Err(CryptError::SizeLimitExceeded {
            entry: entry_name,
            size: bytes.len() as u64,
            limit: MAX_EXTRACTED_BYTES,
        });
    }
    iteration.map_err(map_sevenz_error)?;

    let actual = bytes.len() as u64;
    if actual != declared_size {
        return Err(CryptError::EntrySizeMismatch {
            entry: entry_name,
            declared: declared_size,
            actual,
        });
    }

    Ok(ExtractedCrypt {
        container,
        entry_name,
        bytes,
    })
}

/// Decrypt a `.ctx` / `.ctz` container and load its inner document model.
///
/// `.ctz` bytes are parsed directly with `ctd::parse_ctd_bytes`. `.ctx` bytes
/// are written to an anonymous `tempfile::NamedTempFile` so that the frozen
/// path-based `.ctb` loader can open the SQLite database read-only; the file
/// is removed automatically on return. `Document.storage_kind` is stamped as
/// `Ctx` / `Ctz` on success.
pub fn load_encrypted(
    path: impl AsRef<Path>,
    password: &str,
) -> Result<CryptLoadResult, CryptError> {
    let extracted = extract_encrypted(path, password)?;
    let mut document = match extracted.container {
        CryptContainerKind::Ctx => {
            let mut temporary = NamedTempFile::new()?;
            temporary.write_all(&extracted.bytes)?;
            temporary.flush()?;
            let loaded = load_ctb(temporary.path())?;
            loaded.document
        }
        CryptContainerKind::Ctz => parse_ctd_bytes(&extracted.bytes)?.document,
    };
    document.storage_kind = Some(extracted.container.storage_kind());
    Ok(CryptLoadResult {
        container: extracted.container,
        entry_name: extracted.entry_name,
        inner_kind: extracted.container.inner_storage_kind(),
        document,
    })
}

fn validate_single_entry(
    reader: &ArchiveReader<File>,
    container: CryptContainerKind,
) -> Result<(String, u64), CryptError> {
    let files = &reader.archive().files;
    if files.len() != 1 {
        return Err(CryptError::UnexpectedEntryCount { found: files.len() });
    }
    let entry = &files[0];
    let entry_name = entry.name().to_owned();
    if entry.is_directory() || !entry.has_stream() {
        return Err(CryptError::InvalidEntry { entry: entry_name });
    }

    let actual = Path::new(&entry_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "(none)".to_owned());
    let expected = container.expected_inner_extension();
    if actual != expected {
        return Err(CryptError::InnerKindMismatch {
            entry: entry_name,
            expected,
            actual,
        });
    }

    let declared_size = entry.size();
    if declared_size > MAX_EXTRACTED_BYTES {
        return Err(CryptError::SizeLimitExceeded {
            entry: entry_name,
            size: declared_size,
            limit: MAX_EXTRACTED_BYTES,
        });
    }
    Ok((entry_name, declared_size))
}

fn map_sevenz_error(error: SevenZError) -> CryptError {
    let text = error.to_string();
    match error {
        SevenZError::BadSignature(_) => CryptError::NotArchive(text),
        SevenZError::PasswordRequired => CryptError::PasswordRequired,
        SevenZError::MaybeBadPassword(_)
        | SevenZError::ChecksumVerificationFailed
        | SevenZError::NextHeaderCrcMismatch => CryptError::BadPasswordOrCorrupt(text),
        SevenZError::UnsupportedVersion { .. }
        | SevenZError::UnsupportedCompressionMethod(_)
        | SevenZError::Unsupported(_)
        | SevenZError::ExternalUnsupported => CryptError::UnsupportedArchive(text),
        SevenZError::MaxMemLimited { .. }
        | SevenZError::EntryLimitExceeded { .. }
        | SevenZError::TotalSizeLimitExceeded { .. } => CryptError::ResourceLimit(text),
        _ => CryptError::Archive(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctb::load_ctb;
    use crate::ctd::load_ctd;
    use ct_core::{NodeId, StorageKind};
    use std::fs;

    fn fixture_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ct-testkit/fixtures")
            .join(name)
    }

    #[test]
    fn crypt_read_7zr_ctz_extracts_expected_document() {
        let path = fixture_path("7zr.ctz");
        let extracted = extract_encrypted(&path, "7zr").expect("7zr.ctz should decrypt");
        assert_eq!(extracted.container, CryptContainerKind::Ctz);
        assert_eq!(extracted.entry_name, "7zr.ctd");
        assert_eq!(extracted.bytes.len(), 290);

        let loaded = load_encrypted(&path, "7zr").expect("7zr.ctz should load");
        assert_eq!(loaded.container, CryptContainerKind::Ctz);
        assert_eq!(loaded.entry_name, "7zr.ctd");
        assert_eq!(loaded.inner_kind, StorageKind::Ctd);
        assert_eq!(loaded.document.storage_kind, Some(StorageKind::Ctz));
        assert_eq!(loaded.document.tree.len(), 1);
        let root = NodeId::new(1);
        let entry = loaded.document.node(root).expect("single node");
        assert_eq!(entry.data.name, "NodeName");
        assert_eq!(entry.content.plain_text(), "NodeContent");
        assert!(entry.content.anchors.is_empty());
    }

    #[test]
    fn crypt_read_ctx_matches_plaintext_ctb_document() {
        let plaintext =
            load_ctb(&fixture_path("test_документ.ctb")).expect("plaintext ctb should load");
        let loaded = load_encrypted(fixture_path("test_документ.ctx"), "7zr")
            .expect("test_документ.ctx should load");
        assert_eq!(loaded.container, CryptContainerKind::Ctx);
        assert_eq!(loaded.entry_name, "test_документ.ctb");
        assert_eq!(loaded.inner_kind, StorageKind::Ctb);
        assert_eq!(loaded.document.storage_kind, Some(StorageKind::Ctx));
        let mut expected = plaintext.document;
        expected.storage_kind = Some(StorageKind::Ctx);
        assert_eq!(loaded.document, expected);
    }

    #[test]
    fn crypt_read_ctz_matches_plaintext_ctd_document() {
        let plaintext =
            load_ctd(fixture_path("test_документ.ctd")).expect("plaintext ctd should load");
        let extracted = extract_encrypted(fixture_path("test_документ.ctz"), "7zr")
            .expect("test_документ.ctz should decrypt");
        assert_eq!(extracted.container, CryptContainerKind::Ctz);
        assert_eq!(extracted.entry_name, "test_документ.ctd");
        assert_eq!(
            extracted.bytes,
            fs::read(fixture_path("test_документ.ctd")).expect("plaintext ctd bytes")
        );

        let loaded = load_encrypted(fixture_path("test_документ.ctz"), "7zr")
            .expect("test_документ.ctz should load");
        assert_eq!(loaded.container, CryptContainerKind::Ctz);
        assert_eq!(loaded.entry_name, "test_документ.ctd");
        assert_eq!(loaded.inner_kind, StorageKind::Ctd);
        assert_eq!(loaded.document.storage_kind, Some(StorageKind::Ctz));
        let mut expected = plaintext.document;
        expected.storage_kind = Some(StorageKind::Ctz);
        assert_eq!(loaded.document, expected);
    }

    #[test]
    fn crypt_read_wrong_password_fails_without_document() {
        for name in ["7zr.ctz", "test_документ.ctx", "test_документ.ctz"] {
            let error = load_encrypted(fixture_path(name), "wrongpassword")
                .expect_err("wrong password must fail");
            assert!(
                matches!(error, CryptError::BadPasswordOrCorrupt(_)),
                "{name}: unexpected error {error:?}"
            );
        }
    }

    #[test]
    fn crypt_read_empty_password_requires_password() {
        let error = load_encrypted(fixture_path("7zr.ctz"), "")
            .expect_err("empty password must fail on encrypted archive");
        assert!(
            matches!(error, CryptError::PasswordRequired),
            "unexpected error {error:?}"
        );
    }

    #[test]
    fn crypt_read_rejects_unsupported_extension_before_io() {
        let error = extract_encrypted(fixture_path("test_документ.ctb"), "7zr")
            .expect_err("ctb is not an encrypted container");
        assert!(matches!(error, CryptError::UnsupportedExtension { .. }));
    }

    #[test]
    fn crypt_read_rejects_non_archive_bytes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("missing.ctz");
        fs::write(&path, vec![0u8; 64]).expect("write fake archive");
        let error = extract_encrypted(&path, "7zr").expect_err("zero bytes are not a 7z");
        assert!(
            matches!(error, CryptError::NotArchive(_)),
            "unexpected error {error:?}"
        );
    }

    #[test]
    fn crypt_read_rejects_inner_extension_mismatch() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("copy.ctx");
        fs::copy(fixture_path("7zr.ctz"), &path).expect("copy encrypted fixture");
        let error = extract_encrypted(&path, "7zr").expect_err("ctz entry in ctx must fail");
        match error {
            CryptError::InnerKindMismatch {
                entry,
                expected,
                actual,
            } => {
                assert_eq!(entry, "7zr.ctd");
                assert_eq!(expected, "ctb");
                assert_eq!(actual, "ctd");
            }
            other => panic!("unexpected error {other:?}"),
        }
    }

    #[test]
    fn crypt_read_rejects_missing_file_as_io_error() {
        let missing = fixture_path("does-not-exist.ctx");
        let error = extract_encrypted(&missing, "7zr").expect_err("missing file must fail");
        assert!(matches!(error, CryptError::Io { .. }));
    }

    #[test]
    fn crypt_read_container_kind_is_case_insensitive() {
        assert_eq!(
            container_kind_for_path(Path::new("/tmp/A.CTX")),
            Some(CryptContainerKind::Ctx)
        );
        assert_eq!(
            container_kind_for_path(Path::new("/tmp/b.CtZ")),
            Some(CryptContainerKind::Ctz)
        );
        assert_eq!(container_kind_for_path(Path::new("/tmp/a.ctb")), None);
        assert_eq!(container_kind_for_path(Path::new("/tmp/a")), None);
    }
}
