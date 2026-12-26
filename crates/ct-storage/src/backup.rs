//! File/directory backup and restore primitives (T2.5).
//!
//! The frozen contract lives in `docs/rust/spec/backup.md`. This module exposes
//! four stateless primitives — [`create_backup`], [`list_backups`],
//! [`rotate_backups`], [`restore_backup`] — plus the policy/record/error types
//! frozen in §2 of that spec.
//!
//! Boundaries: this module never reads the system clock, never expands environment
//! variables or the home directory, never touches the read path (`ctb::read`,
//! `ctd::read`, `crypt::read`, `multifile::read`), never renames a bad target to
//! `_BAD.xml`, and never searches the backup location on its own (KD-14). It holds
//! no locks and introduces no `unsafe` code.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use thiserror::Error;

// ---------------------------------------------------------------------------
// Frozen public types (spec §2.2 / §2.4).
// ---------------------------------------------------------------------------

/// Backup retention/location policy, mirroring upstream config keys
/// `backup_copy`, `backup_num`, `enable_custom_backup_dir`, `custom_backup_dir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupPolicy {
    /// Retained backup slots; upstream `backup_num` (default 3). `0` disables backup.
    pub keep: u32,
    /// Optional backup directory; upstream `custom_backup_dir`. `None` = source parent dir.
    pub backup_dir: Option<PathBuf>,
}

impl BackupPolicy {
    /// Upstream default: keep 3 slots, backup next to the document.
    pub const DEFAULT_KEEP: u32 = 3;

    /// Retention ceiling accepted by the primitives. Above this the slot-name
    /// tilde string and the rotation loop would grow without bound; upstream
    /// `backupNum` is an `int` defaulting to 3, so 255 is a conservative
    /// ceiling far above any realistic retention. See `backup.md` §3.3.
    pub const MAX_KEEP: u32 = 255;

    /// Policy that performs no backup (`keep == 0`).
    pub fn disabled() -> Self {
        Self {
            keep: 0,
            backup_dir: None,
        }
    }

    /// Build a policy with the given retention count and optional backup directory.
    pub fn with_keep(keep: u32, backup_dir: Option<PathBuf>) -> Self {
        Self { keep, backup_dir }
    }
}

/// Reject retention counts above [`BackupPolicy::MAX_KEEP`]; `keep == 0` stays
/// valid (disabled) and is not touched here.
fn validate_keep(policy: &BackupPolicy) -> Result<(), BackupError> {
    if policy.keep > BackupPolicy::MAX_KEEP {
        return Err(BackupError::InvalidPath {
            path: PathBuf::new(),
            reason: format!(
                "keep {} exceeds maximum {}",
                policy.keep,
                BackupPolicy::MAX_KEEP
            ),
        });
    }
    Ok(())
}

/// What a backup entry holds at the filesystem level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupKind {
    /// Single document file: .ctb / .ctd / .ctx / .ctz.
    File,
    /// Multifile document directory (node-tree level snapshot).
    Directory,
}

/// One discovered backup slot, newest first when listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupRecord {
    /// Absolute/normalized path to the backup file or directory.
    pub path: PathBuf,
    pub kind: BackupKind,
    /// Slot number 1 = newest.
    pub slot: u32,
    /// Basename of the backed-up source, for correlation only.
    pub source_name: String,
    /// Byte size (file) or entry count (directory) observed at list time.
    pub size: u64,
}

/// Errors returned by the backup/restore primitives.
///
/// The variant set is frozen by `backup.md` §2.4; no additional public variant
/// may be introduced without an A0/A1 spec change.
#[derive(Debug, Error)]
pub enum BackupError {
    /// Filesystem failure while copying, moving, listing, syncing or renaming.
    #[error("cannot access {path}: {source}")]
    Io {
        /// Path the caller requested.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: io::Error,
    },

    /// Path unusable: empty path, illegal component (`..`), parent missing, or illegal symlink position.
    #[error("invalid path {path}: {reason}")]
    InvalidPath {
        /// Path the caller requested.
        path: PathBuf,
        /// Short diagnostic reason.
        reason: String,
    },

    /// Source does not exist on disk.
    #[error("source not found: {0}")]
    SourceNotFound(PathBuf),

    /// Source path is a symbolic link (rejected to avoid escaping the source tree).
    #[error("source is a symbolic link: {0}")]
    SourceIsSymlink(PathBuf),

    /// Requested backup entry does not exist or is not a regular file/directory.
    #[error("backup not found: {0}")]
    BackupNotFound(PathBuf),

    /// Backup entry is a symbolic link or otherwise does not match a valid slot entry.
    #[error("invalid backup entry: {0}")]
    InvalidBackup(PathBuf),

    /// Restore target is a symbolic link (refused; target must be a plain path).
    #[error("restore target is a symbolic link: {0}")]
    TargetIsSymlink(PathBuf),

    /// Policy disabled (`keep == 0`) and the caller still asked for an explicit restore slot.
    #[error("backup policy disabled")]
    Disabled,
}

// ---------------------------------------------------------------------------
// Public API (spec §2.3).
// ---------------------------------------------------------------------------

/// Back up `source` (a document file or multifile directory) under the policy.
///
/// Copies source bytes into a fresh staging entry in the backup location, then
/// rotates existing slots and moves the staging entry into slot 1. Returns
/// `Ok(None)` when `policy.keep == 0` (disabled) without touching the
/// filesystem. On failure the source and every existing backup are left
/// byte/directory-identical; the staging entry is removed.
pub fn create_backup(
    source: impl AsRef<Path>,
    policy: &BackupPolicy,
) -> Result<Option<BackupRecord>, BackupError> {
    if policy.keep == 0 {
        return Ok(None);
    }
    validate_keep(policy)?;

    let source = resolve_input(source.as_ref())?;
    let source_name = basename(&source)?;
    reject_symlink(&source, BackupError::SourceIsSymlink(source.clone()))?;
    let kind = inspect_entry(&source).map_err(|_| {
        if !source.exists() {
            BackupError::SourceNotFound(source.clone())
        } else {
            BackupError::InvalidPath {
                path: source.clone(),
                reason: "source is neither a regular file nor a directory".to_owned(),
            }
        }
    })?;

    let location = resolve_backup_location(&source, policy, true)?;
    let slot1 = location.join(slot_name(&source_name, 1));

    match kind {
        BackupKind::File => {
            let (staging, size) = stage_file(&source, &location)?;
            rotate_backups(&source, policy)?;
            persist_file_staging(staging, &slot1)?;
            Ok(Some(BackupRecord {
                path: slot1,
                kind,
                slot: 1,
                source_name,
                size,
            }))
        }
        BackupKind::Directory => {
            let (staging, size) = stage_directory(&source, &location)?;
            rotate_backups(&source, policy)?;
            persist_dir_staging(staging, &slot1)?;
            Ok(Some(BackupRecord {
                path: slot1,
                kind,
                slot: 1,
                source_name,
                size,
            }))
        }
    }
}

/// List the slots belonging to the document at `document_path`, newest first.
///
/// Only regular files/directories matching the slot naming scheme are returned;
/// symlinks, unrelated hidden entries and staging temp files are excluded
/// (a symlink backup is rejected later by `restore_backup` with `InvalidBackup`).
pub fn list_backups(
    document_path: impl AsRef<Path>,
    policy: &BackupPolicy,
) -> Result<Vec<BackupRecord>, BackupError> {
    validate_keep(policy)?;
    let document_path = resolve_input(document_path.as_ref())?;
    let source_name = basename(&document_path)?;
    let location = resolve_backup_location(&document_path, policy, false)?;
    if !location.exists() {
        return Ok(Vec::new());
    }

    let mut records: Vec<BackupRecord> = Vec::new();
    let entries = fs::read_dir(&location).map_err(|io_err| BackupError::Io {
        path: location.clone(),
        source: io_err,
    })?;
    for entry in entries {
        let entry = entry.map_err(|io_err| BackupError::Io {
            path: location.clone(),
            source: io_err,
        })?;
        let entry_path = entry.path();
        let file_name = match entry.file_name().into_string() {
            Ok(name) => name,
            Err(_) => continue,
        };
        let Some(slot) = parse_slot(&file_name, &source_name) else {
            continue;
        };
        if reject_symlink(&entry_path, BackupError::InvalidBackup(entry_path.clone())).is_err() {
            continue;
        }
        let metadata = match fs::symlink_metadata(&entry_path) {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        let kind = if metadata.is_dir() {
            BackupKind::Directory
        } else if metadata.is_file() {
            BackupKind::File
        } else {
            continue;
        };
        let size = match kind {
            BackupKind::File => metadata.len(),
            BackupKind::Directory => count_entries(&entry_path)?,
        };
        records.push(BackupRecord {
            path: entry_path,
            kind,
            slot,
            source_name: source_name.clone(),
            size,
        });
    }

    records.sort_by_key(|record| record.slot);
    Ok(records)
}

/// Shift existing slots: slot `k-1` moves to slot `k` (overwriting the
/// destination), for `k = keep..=2`. Public for tests and future save-flow
/// orchestration; `create_backup` calls it internally.
pub fn rotate_backups(
    document_path: impl AsRef<Path>,
    policy: &BackupPolicy,
) -> Result<(), BackupError> {
    if policy.keep <= 1 {
        return Ok(());
    }
    validate_keep(policy)?;
    let document_path = resolve_input(document_path.as_ref())?;
    let source_name = basename(&document_path)?;
    let location = resolve_backup_location(&document_path, policy, false)?;
    if !location.exists() {
        return Ok(());
    }

    for k in (2..=policy.keep).rev() {
        let src = location.join(slot_name(&source_name, k - 1));
        if !src.exists() {
            continue;
        }
        let dst = location.join(slot_name(&source_name, k));
        move_entry(&src, &dst)?;
    }
    Ok(())
}

/// Restore `backup` over `target` atomically.
///
/// The backup is validated (regular entry, not a symlink, matches the slot
/// scheme under the resolved backup directory), then copied to a same-directory
/// temporary entry, synchronized, and renamed over `target`. On failure the
/// pre-existing target (if any) is left byte-identical and the staging entry
/// is removed. This call never renames the bad target to `_BAD.xml` and never
/// searches the backup location on its own (KD-14).
pub fn restore_backup(
    target: impl AsRef<Path>,
    backup: impl AsRef<Path>,
    policy: &BackupPolicy,
) -> Result<(), BackupError> {
    if policy.keep == 0 {
        return Err(BackupError::Disabled);
    }
    validate_keep(policy)?;
    let target = resolve_input(target.as_ref())?;
    reject_symlink(&target, BackupError::TargetIsSymlink(target.clone()))?;
    let target_parent = parent_of(&target);
    validate_is_existing_dir(target_parent, &target, "parent directory")?;

    let backup = resolve_input(backup.as_ref())?;
    let location = resolve_backup_location(&target, policy, false)?;
    validate_backup_against_location(&backup, &target, &location)?;
    let kind = inspect_entry(&backup)?;

    match kind {
        BackupKind::File => restore_file(&target, &backup, target_parent),
        BackupKind::Directory => restore_directory(&target, &backup, target_parent),
    }
}

// ---------------------------------------------------------------------------
// Internal helpers (pub(crate) only for unit-test reuse).
// ---------------------------------------------------------------------------

/// Resolve a caller-supplied path against the current working directory without
/// expanding environment variables or `~`, and reject illegal components.
fn resolve_input(path: &Path) -> Result<PathBuf, BackupError> {
    if path.as_os_str().is_empty() {
        return Err(BackupError::InvalidPath {
            path: path.to_path_buf(),
            reason: "path is empty".to_owned(),
        });
    }
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(BackupError::InvalidPath {
                path: path.to_path_buf(),
                reason: "path contains a '..' component".to_owned(),
            });
        }
    }
    let cwd = std::env::current_dir().map_err(|io_err| BackupError::Io {
        path: path.to_path_buf(),
        source: io_err,
    })?;
    Ok(if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    })
}

fn basename(path: &Path) -> Result<String, BackupError> {
    match path.file_name().and_then(|name| name.to_str()) {
        Some(name) => Ok(name.to_owned()),
        None => Err(BackupError::InvalidPath {
            path: path.to_path_buf(),
            reason: "path has no file name".to_owned(),
        }),
    }
}

fn inspect_entry(path: &Path) -> Result<BackupKind, BackupError> {
    let metadata = fs::symlink_metadata(path).map_err(|io_err| BackupError::Io {
        path: path.to_path_buf(),
        source: io_err,
    })?;
    if metadata.is_dir() {
        Ok(BackupKind::Directory)
    } else if metadata.is_file() {
        Ok(BackupKind::File)
    } else {
        Err(BackupError::InvalidPath {
            path: path.to_path_buf(),
            reason: "entry is neither a regular file nor a directory".to_owned(),
        })
    }
}

fn reject_symlink(path: &Path, err: BackupError) -> Result<(), BackupError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(io_err) if io_err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(io_err) => {
            return Err(BackupError::Io {
                path: path.to_path_buf(),
                source: io_err,
            });
        }
    };
    if metadata.file_type().is_symlink() {
        Err(err)
    } else {
        Ok(())
    }
}

/// Resolve the directory that holds the slots for `document_path`.
///
/// `None` policy backup dir: the document's parent directory.
/// `Some(dir)`: `dir` joined with the sanitized document absolute path, where
/// `\`, `/`, `:`, `?` are replaced by `_` (upstream `ct_storage_control.cc`
/// L177–195). When `ensure_exists`, a missing resolved subdirectory is created.
fn resolve_backup_location(
    document_path: &Path,
    policy: &BackupPolicy,
    ensure_exists: bool,
) -> Result<PathBuf, BackupError> {
    match &policy.backup_dir {
        None => {
            let parent = parent_of(document_path);
            validate_is_existing_dir(parent, document_path, "parent directory")?;
            Ok(parent.to_path_buf())
        }
        Some(dir) => {
            if dir.as_os_str().is_empty() {
                return Err(BackupError::InvalidPath {
                    path: dir.to_path_buf(),
                    reason: "backup_dir is empty".to_owned(),
                });
            }
            for component in dir.components() {
                if matches!(component, Component::ParentDir) {
                    return Err(BackupError::InvalidPath {
                        path: dir.to_path_buf(),
                        reason: "backup_dir contains a '..' component".to_owned(),
                    });
                }
            }
            let dir_abs = if dir.is_absolute() {
                dir.to_path_buf()
            } else {
                std::env::current_dir()
                    .map_err(|io_err| BackupError::Io {
                        path: dir.to_path_buf(),
                        source: io_err,
                    })?
                    .join(dir)
            };
            validate_is_existing_dir(&dir_abs, dir, "backup directory")?;
            let sub = sanitize_subdir(document_path);
            let location = dir_abs.join(sub);
            if ensure_exists && !location.exists() {
                fs::create_dir_all(&location).map_err(|io_err| BackupError::Io {
                    path: location.clone(),
                    source: io_err,
                })?;
            }
            Ok(location)
        }
    }
}

fn validate_is_existing_dir(path: &Path, requested: &Path, label: &str) -> Result<(), BackupError> {
    if !path.exists() {
        return Err(BackupError::InvalidPath {
            path: requested.to_path_buf(),
            reason: format!("{label} does not exist"),
        });
    }
    if !path.is_dir() {
        return Err(BackupError::InvalidPath {
            path: requested.to_path_buf(),
            reason: format!("{label} is not a directory"),
        });
    }
    Ok(())
}

/// Upstream custom-dir subdirectory: replace `\`, `/`, `:`, `?` with `_`.
fn sanitize_subdir(abs_path: &Path) -> String {
    abs_path
        .to_string_lossy()
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '?' => '_',
            other => other,
        })
        .collect()
}

/// Slot entry name: `.{source_name}` + `~` repeated `slot` times.
fn slot_name(source_name: &str, slot: u32) -> String {
    format!(".{}{}", source_name, "~".repeat(slot as usize))
}

/// Parse a directory entry name against the slot scheme; returns the slot number.
fn parse_slot(file_name: &str, source_name: &str) -> Option<u32> {
    let prefix = format!(".{}", source_name);
    let remainder = file_name.strip_prefix(&prefix)?;
    if remainder.is_empty() || !remainder.chars().all(|c| c == '~') {
        return None;
    }
    Some(remainder.len() as u32)
}

/// Stage a regular file: copy bytes into a staging file in `location`, preserving
/// the source mode bits. Returns the staging handle and byte size.
fn stage_file(
    source: &Path,
    location: &Path,
) -> Result<(tempfile::NamedTempFile, u64), BackupError> {
    let mut temp = tempfile::Builder::new()
        .prefix(".ct-backup-")
        .suffix(".tmp")
        .tempfile_in(location)
        .map_err(|io_err| BackupError::Io {
            path: source.to_path_buf(),
            source: io_err,
        })?;
    let mut input = fs::File::open(source).map_err(|io_err| BackupError::Io {
        path: source.to_path_buf(),
        source: io_err,
    })?;
    let copied = io::copy(&mut input, &mut temp).map_err(|io_err| BackupError::Io {
        path: source.to_path_buf(),
        source: io_err,
    })?;
    io::Write::flush(&mut temp).map_err(|io_err| BackupError::Io {
        path: source.to_path_buf(),
        source: io_err,
    })?;
    temp.as_file_mut()
        .sync_all()
        .map_err(|io_err| BackupError::Io {
            path: source.to_path_buf(),
            source: io_err,
        })?;
    let mode = fs::metadata(source)
        .map_err(|io_err| BackupError::Io {
            path: source.to_path_buf(),
            source: io_err,
        })?
        .permissions();
    temp.as_file_mut()
        .set_permissions(mode)
        .map_err(|io_err| BackupError::Io {
            path: source.to_path_buf(),
            source: io_err,
        })?;
    Ok((temp, copied))
}

/// Stage a directory: recursively copy the source tree into a staging tempdir in
/// `location`. Returns the staging handle and the number of entries copied.
fn stage_directory(
    source: &Path,
    location: &Path,
) -> Result<(tempfile::TempDir, u64), BackupError> {
    let tempdir = tempfile::tempdir_in(location).map_err(|io_err| BackupError::Io {
        path: source.to_path_buf(),
        source: io_err,
    })?;
    let count = copy_recursive(source, tempdir.path())?;
    Ok((tempdir, count))
}

fn persist_file_staging(staging: tempfile::NamedTempFile, slot1: &Path) -> Result<(), BackupError> {
    staging.persist(slot1).map_err(|err| BackupError::Io {
        path: slot1.to_path_buf(),
        source: err.error,
    })?;
    Ok(())
}

fn persist_dir_staging(staging: tempfile::TempDir, slot1: &Path) -> Result<(), BackupError> {
    fs::rename(staging.path(), slot1).map_err(|io_err| BackupError::Io {
        path: staging.path().to_path_buf(),
        source: io_err,
    })?;
    let _ = staging.keep();
    Ok(())
}

/// Move `src` to `dst`, overwriting the destination. A direct rename is the
/// atomic same-filesystem path. If rename fails, the entry is first fully copied
/// into a staging entry in the destination parent; only after that copy succeeds
/// is `dst` replaced (swap with aside rollback for directories). A staging or
/// copy failure leaves both the old slot and the source untouched, and drops
/// the staging entry.
fn move_entry(src: &Path, dst: &Path) -> Result<(), BackupError> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    let kind = inspect_entry(src)?;
    let parent = parent_of(dst).to_path_buf();
    match kind {
        BackupKind::File => {
            let mut temp = tempfile::Builder::new()
                .prefix(".ct-backup-")
                .suffix(".tmp")
                .tempfile_in(&parent)
                .map_err(|io_err| BackupError::Io {
                    path: src.to_path_buf(),
                    source: io_err,
                })?;
            let mut input = fs::File::open(src).map_err(|io_err| BackupError::Io {
                path: src.to_path_buf(),
                source: io_err,
            })?;
            io::copy(&mut input, &mut temp).map_err(|io_err| BackupError::Io {
                path: src.to_path_buf(),
                source: io_err,
            })?;
            io::Write::flush(&mut temp).map_err(|io_err| BackupError::Io {
                path: src.to_path_buf(),
                source: io_err,
            })?;
            temp.as_file_mut()
                .sync_all()
                .map_err(|io_err| BackupError::Io {
                    path: src.to_path_buf(),
                    source: io_err,
                })?;
            let mode = fs::metadata(src)
                .map_err(|io_err| BackupError::Io {
                    path: src.to_path_buf(),
                    source: io_err,
                })?
                .permissions();
            temp.as_file_mut()
                .set_permissions(mode)
                .map_err(|io_err| BackupError::Io {
                    path: src.to_path_buf(),
                    source: io_err,
                })?;
            temp.persist(dst).map_err(|err| BackupError::Io {
                path: dst.to_path_buf(),
                source: err.error,
            })?;
            fs::remove_file(src).map_err(|io_err| BackupError::Io {
                path: src.to_path_buf(),
                source: io_err,
            })?;
        }
        BackupKind::Directory => {
            let staging = tempfile::tempdir_in(&parent).map_err(|io_err| BackupError::Io {
                path: src.to_path_buf(),
                source: io_err,
            })?;
            copy_recursive(src, staging.path())?;
            replace_entry(staging.path(), dst)?;
            fs::remove_dir_all(src).map_err(|io_err| BackupError::Io {
                path: src.to_path_buf(),
                source: io_err,
            })?;
            let _ = staging.keep();
        }
    }
    Ok(())
}

/// Recursively copy a regular-file/directory tree into `dst`. Symlinks inside
/// the source tree are rejected to avoid escaping the backup tree. Returns the
/// number of entries copied (files and subdirectories, excluding the root).
fn copy_recursive(src: &Path, dst: &Path) -> Result<u64, BackupError> {
    let mut count: u64 = 0;
    fs::create_dir_all(dst).map_err(|io_err| BackupError::Io {
        path: dst.to_path_buf(),
        source: io_err,
    })?;
    for entry in fs::read_dir(src).map_err(|io_err| BackupError::Io {
        path: src.to_path_buf(),
        source: io_err,
    })? {
        let entry = entry.map_err(|io_err| BackupError::Io {
            path: src.to_path_buf(),
            source: io_err,
        })?;
        let entry_path = entry.path();
        reject_symlink(&entry_path, BackupError::InvalidBackup(entry_path.clone()))?;
        let metadata = fs::symlink_metadata(&entry_path).map_err(|io_err| BackupError::Io {
            path: entry_path.clone(),
            source: io_err,
        })?;
        let target = dst.join(entry.file_name());
        if metadata.is_dir() {
            count += 1;
            count += copy_recursive(&entry_path, &target)?;
        } else if metadata.is_file() {
            fs::copy(&entry_path, &target).map_err(|io_err| BackupError::Io {
                path: entry_path.clone(),
                source: io_err,
            })?;
            count += 1;
        } else {
            return Err(BackupError::InvalidPath {
                path: entry_path,
                reason: "entry is neither a regular file nor a directory".to_owned(),
            });
        }
    }
    Ok(count)
}

fn count_entries(dir: &Path) -> Result<u64, BackupError> {
    let mut count: u64 = 0;
    for entry in fs::read_dir(dir).map_err(|io_err| BackupError::Io {
        path: dir.to_path_buf(),
        source: io_err,
    })? {
        let entry = entry.map_err(|io_err| BackupError::Io {
            path: dir.to_path_buf(),
            source: io_err,
        })?;
        let entry_path = entry.path();
        let metadata = fs::symlink_metadata(&entry_path).map_err(|io_err| BackupError::Io {
            path: entry_path.clone(),
            source: io_err,
        })?;
        count += 1;
        if metadata.is_dir() {
            count += count_entries(&entry_path)?;
        }
    }
    Ok(count)
}

fn validate_backup_against_location(
    backup: &Path,
    target: &Path,
    location: &Path,
) -> Result<(), BackupError> {
    if !backup.exists() {
        return Err(BackupError::BackupNotFound(backup.to_path_buf()));
    }
    reject_symlink(backup, BackupError::InvalidBackup(backup.to_path_buf()))?;
    inspect_entry(backup)?;
    let target_name = basename(target)?;
    let file_name = match backup.file_name().and_then(|name| name.to_str()) {
        Some(name) => name,
        None => return Err(BackupError::InvalidBackup(backup.to_path_buf())),
    };
    if parse_slot(file_name, &target_name).is_none() {
        return Err(BackupError::InvalidBackup(backup.to_path_buf()));
    }
    let parent = parent_of(backup);
    if parent != location {
        return Err(BackupError::InvalidBackup(backup.to_path_buf()));
    }
    Ok(())
}

fn restore_file(target: &Path, backup: &Path, parent: &Path) -> Result<(), BackupError> {
    let mut temp = tempfile::Builder::new()
        .prefix(".ct-backup-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .map_err(|io_err| BackupError::Io {
            path: backup.to_path_buf(),
            source: io_err,
        })?;
    let mut input = fs::File::open(backup).map_err(|io_err| BackupError::Io {
        path: backup.to_path_buf(),
        source: io_err,
    })?;
    io::copy(&mut input, &mut temp).map_err(|io_err| BackupError::Io {
        path: backup.to_path_buf(),
        source: io_err,
    })?;
    io::Write::flush(&mut temp).map_err(|io_err| BackupError::Io {
        path: backup.to_path_buf(),
        source: io_err,
    })?;
    temp.as_file_mut()
        .sync_all()
        .map_err(|io_err| BackupError::Io {
            path: backup.to_path_buf(),
            source: io_err,
        })?;
    let mode = fs::metadata(backup)
        .map_err(|io_err| BackupError::Io {
            path: backup.to_path_buf(),
            source: io_err,
        })?
        .permissions();
    temp.as_file_mut()
        .set_permissions(mode)
        .map_err(|io_err| BackupError::Io {
            path: backup.to_path_buf(),
            source: io_err,
        })?;
    temp.persist(target).map_err(|err| BackupError::Io {
        path: target.to_path_buf(),
        source: err.error,
    })?;
    Ok(())
}

fn restore_directory(target: &Path, backup: &Path, parent: &Path) -> Result<(), BackupError> {
    let tempdir = tempfile::tempdir_in(parent).map_err(|io_err| BackupError::Io {
        path: backup.to_path_buf(),
        source: io_err,
    })?;
    copy_recursive(backup, tempdir.path())?;
    replace_entry(tempdir.path(), target)?;
    let _ = tempdir.keep();
    Ok(())
}

/// Replace `target` with the staging entry. If the existing target directory
/// blocks a direct rename, swap it aside first; if the final rename fails, the
/// aside is moved back so the pre-existing target survives.
fn replace_entry(staging: &Path, target: &Path) -> Result<(), BackupError> {
    if fs::rename(staging, target).is_ok() {
        return Ok(());
    }
    if !target.exists() {
        return Err(BackupError::Io {
            path: target.to_path_buf(),
            source: io::Error::other("rename staging entry over target failed"),
        });
    }
    let aside = tempfile::tempdir_in(parent_of(target)).map_err(|io_err| BackupError::Io {
        path: target.to_path_buf(),
        source: io_err,
    })?;
    let aside_entry = aside.path().join("old-target");
    fs::rename(target, &aside_entry).map_err(|io_err| BackupError::Io {
        path: target.to_path_buf(),
        source: io_err,
    })?;
    match fs::rename(staging, target) {
        Ok(()) => {
            // The aside held only the old target; remove it so no hidden entry lingers.
            let _ = fs::remove_dir_all(aside.path());
            Ok(())
        }
        Err(e) => {
            let _ = fs::rename(&aside_entry, target);
            Err(BackupError::Io {
                path: target.to_path_buf(),
                source: e,
            })
        }
    }
}

fn parent_of(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

// ---------------------------------------------------------------------------
// Unit tests (spec §5.1).
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir() -> tempfile::TempDir {
        tempfile::tempdir().expect("tempdir")
    }

    fn write_file(path: &Path, content: &[u8]) {
        fs::write(path, content).expect("write file");
    }

    fn read_bytes(path: &Path) -> Vec<u8> {
        fs::read(path).expect("read file")
    }

    fn source_file(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
        let path = dir.join(name);
        write_file(&path, content);
        path
    }

    fn list_names(records: &[BackupRecord]) -> Vec<(u32, String)> {
        records
            .iter()
            .map(|r| (r.slot, r.source_name.clone()))
            .collect()
    }

    fn no_staging_left(dir: &Path) -> bool {
        fs::read_dir(dir)
            .expect("read dir")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .all(|name| !name.starts_with(".ct-backup-") && !name.ends_with(".tmp"))
    }

    #[test]
    fn first_file_backup_slot1_matches_source() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"hello backup");
        let policy = BackupPolicy::with_keep(3, None);

        let record = create_backup(&source, &policy).expect("create backup");
        let record = record.expect("record present");

        assert_eq!(record.slot, 1);
        assert_eq!(record.kind, BackupKind::File);
        assert_eq!(record.source_name, "note.ctd");
        assert_eq!(record.size, b"hello backup".len() as u64);
        assert_eq!(read_bytes(&record.path), b"hello backup".to_vec());

        let listed = list_backups(&source, &policy).expect("list");
        assert_eq!(list_names(&listed), vec![(1, "note.ctd".to_owned())]);
    }

    #[test]
    fn second_backup_rotates_old_slot1_into_slot2() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"v1");
        let policy = BackupPolicy::with_keep(3, None);

        create_backup(&source, &policy).expect("first backup");
        write_file(&source, b"v2");
        create_backup(&source, &policy).expect("second backup");

        let listed = list_backups(&source, &policy).expect("list");
        assert_eq!(
            list_names(&listed),
            vec![(1, "note.ctd".to_owned()), (2, "note.ctd".to_owned())]
        );
        let slot1 = listed.iter().find(|r| r.slot == 1).expect("slot1");
        let slot2 = listed.iter().find(|r| r.slot == 2).expect("slot2");
        assert_eq!(read_bytes(&slot1.path), b"v2".to_vec());
        assert_eq!(read_bytes(&slot2.path), b"v1".to_vec());
    }

    #[test]
    fn keep3_drops_oldest_after_four_backups() {
        let dir = tempdir();
        let source = source_file(dir.path(), "doc.ctb", b"v1");
        let policy = BackupPolicy::with_keep(3, None);

        for v in [
            b"v1".as_slice(),
            b"v2".as_slice(),
            b"v3".as_slice(),
            b"v4".as_slice(),
        ] {
            write_file(&source, v);
            create_backup(&source, &policy).expect("backup");
        }

        let listed = list_backups(&source, &policy).expect("list");
        let slots: Vec<u32> = listed.iter().map(|r| r.slot).collect();
        assert_eq!(slots, vec![1, 2, 3]);
        let by_slot: std::collections::HashMap<u32, Vec<u8>> = listed
            .iter()
            .map(|r| (r.slot, read_bytes(&r.path)))
            .collect();
        assert_eq!(by_slot[&1], b"v4".to_vec());
        assert_eq!(by_slot[&2], b"v3".to_vec());
        assert_eq!(by_slot[&3], b"v2".to_vec());
    }

    #[test]
    fn keep1_overwrites_slot1_without_slot2() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"a");
        let policy = BackupPolicy::with_keep(1, None);

        create_backup(&source, &policy).expect("first");
        write_file(&source, b"b");
        create_backup(&source, &policy).expect("second");

        let listed = list_backups(&source, &policy).expect("list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].slot, 1);
        assert_eq!(read_bytes(&listed[0].path), b"b".to_vec());
    }

    #[test]
    fn keep0_returns_none_and_touches_nothing() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"x");
        let policy = BackupPolicy::disabled();

        let record = create_backup(&source, &policy).expect("create");
        assert!(record.is_none());
        let listed = list_backups(&source, &policy).expect("list");
        assert!(listed.is_empty());
        let entries: Vec<_> = fs::read_dir(dir.path()).expect("read dir").collect();
        assert!(entries.len() == 1, "only the source file remains");
    }

    #[test]
    fn empty_file_backup_and_restores_to_empty_file() {
        let dir = tempdir();
        let source = source_file(dir.path(), "empty.ctd", b"");
        let policy = BackupPolicy::with_keep(3, None);

        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");
        assert_eq!(record.size, 0);

        fs::remove_file(&source).expect("remove source");
        let target = dir.path().join("empty.ctd");
        write_file(&target, b"old");
        restore_backup(&target, &record.path, &policy).expect("restore");
        assert_eq!(read_bytes(&target), b"".to_vec());
    }

    #[test]
    fn restore_success_replaces_target_bytes() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"backup payload");
        let policy = BackupPolicy::with_keep(3, None);
        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");

        fs::remove_file(&source).expect("remove source");
        let target = dir.path().join("note.ctd");
        write_file(&target, b"previous");
        restore_backup(&target, &record.path, &policy).expect("restore");
        assert_eq!(read_bytes(&target), b"backup payload".to_vec());
    }

    #[test]
    fn restore_missing_backup_fails_and_target_intact() {
        let dir = tempdir();
        let target = source_file(dir.path(), "note.ctd", b"target");
        let policy = BackupPolicy::with_keep(3, None);
        let missing = dir.path().join(".note.ctd~");

        let err = restore_backup(&target, &missing, &policy).expect_err("error");
        assert!(matches!(err, BackupError::BackupNotFound(_)));
        assert_eq!(read_bytes(&target), b"target".to_vec());
        assert!(no_staging_left(dir.path()));
    }

    #[test]
    fn restore_symlink_backup_rejected() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"real");
        let policy = BackupPolicy::with_keep(3, None);
        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");

        let link = dir.path().join(".note.ctd~~");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&record.path, &link).expect("symlink");
        let target = source_file(dir.path(), "note.ctd", b"t");
        let err = restore_backup(&target, &link, &policy).expect_err("error");
        assert!(matches!(err, BackupError::InvalidBackup(_)));
        assert_eq!(read_bytes(&target), b"t".to_vec());
    }

    #[test]
    fn restore_symlink_target_rejected() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"real");
        let policy = BackupPolicy::with_keep(3, None);
        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");

        let real = source_file(dir.path(), "real.ctd", b"real");
        let link = dir.path().join("link.ctd");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &link).expect("symlink");

        let err = restore_backup(&link, &record.path, &policy).expect_err("error");
        assert!(matches!(err, BackupError::TargetIsSymlink(_)));
        assert_eq!(read_bytes(&real), b"real".to_vec());
    }

    #[test]
    fn source_symlink_rejected() {
        let dir = tempdir();
        let real = source_file(dir.path(), "real.ctd", b"real");
        let link = dir.path().join("link.ctd");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &link).expect("symlink");
        let policy = BackupPolicy::with_keep(3, None);

        let err = create_backup(&link, &policy).expect_err("error");
        assert!(matches!(err, BackupError::SourceIsSymlink(_)));
    }

    #[test]
    fn missing_source_reported_as_source_not_found() {
        let dir = tempdir();
        let missing = dir.path().join("ghost.ctd");
        let policy = BackupPolicy::with_keep(3, None);
        let err = create_backup(&missing, &policy).expect_err("error");
        assert!(matches!(err, BackupError::SourceNotFound(_)));
    }

    #[test]
    fn path_with_parent_component_rejected() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"x");
        let policy = BackupPolicy::with_keep(3, None);
        let tricky = dir.path().join("..").join("note.ctd");
        let err = create_backup(&tricky, &policy).expect_err("error");
        assert!(matches!(err, BackupError::InvalidPath { .. }));
        assert!(create_backup(Path::new(""), &policy).is_err());
        // Source itself still intact.
        assert_eq!(read_bytes(&source), b"x".to_vec());
    }

    #[test]
    fn backup_outside_policy_location_rejected() {
        let dir = tempdir();
        let other = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"x");
        let policy = BackupPolicy::with_keep(3, None);
        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");

        let foreign = other.path().join(".note.ctd~");
        fs::copy(&record.path, &foreign).expect("copy foreign");
        let target = source_file(dir.path(), "note.ctd", b"t");
        let err = restore_backup(&target, &foreign, &policy).expect_err("error");
        assert!(matches!(err, BackupError::InvalidBackup(_)));
    }

    #[test]
    fn custom_backup_dir_uses_sanitized_subdir() {
        let dir = tempdir();
        let backup_root = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"payload");
        let policy = BackupPolicy::with_keep(3, Some(backup_root.path().to_path_buf()));

        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");

        let expected_sub = sanitize_subdir(&source);
        let expected_dir = backup_root.path().join(&expected_sub);
        assert!(expected_dir.exists());
        assert!(record.path.starts_with(&expected_dir));
        assert_eq!(read_bytes(&record.path), b"payload".to_vec());

        let listed = list_backups(&source, &policy).expect("list");
        assert_eq!(listed.len(), 1);
        assert!(listed[0].path.starts_with(&expected_dir));
    }

    #[test]
    fn sanitize_replaces_path_separators_and_colon() {
        let p = Path::new("/home/user/notes:note?a\\b.ctd");
        assert_eq!(sanitize_subdir(p), "_home_user_notes_note_a_b.ctd");
    }

    #[test]
    fn directory_backup_recursive_copy_and_restore() {
        let dir = tempdir();
        let source = dir.path().join("multifile");
        fs::create_dir_all(source.join("node1")).expect("mkdir");
        fs::create_dir_all(source.join("node2/inner")).expect("mkdir");
        write_file(&source.join("node.xml"), b"<node/>");
        write_file(&source.join("node1/blob.dat"), b"blob-1");
        write_file(&source.join("node2/inner/blob.dat"), b"blob-2");
        write_file(&source.join("node2/empty-dir-marker"), b"");

        let policy = BackupPolicy::with_keep(3, None);
        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");
        assert_eq!(record.kind, BackupKind::Directory);
        assert!(record.size >= 5);

        fs::remove_dir_all(&source).expect("remove source");
        let target = dir.path().join("multifile");
        restore_backup(&target, &record.path, &policy).expect("restore");
        assert_eq!(read_bytes(&target.join("node.xml")), b"<node/>".to_vec());
        assert_eq!(
            read_bytes(&target.join("node1/blob.dat")),
            b"blob-1".to_vec()
        );
        assert_eq!(
            read_bytes(&target.join("node2/inner/blob.dat")),
            b"blob-2".to_vec()
        );
        assert!(target.join("node2/inner").is_dir());
    }

    #[test]
    fn list_filters_symlinks_hidden_helpers_and_temp_entries() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"x");
        let policy = BackupPolicy::with_keep(3, None);
        create_backup(&source, &policy).expect("backup");

        // Unrelated hidden file, unrelated directory, symlink, staging-looking temp.
        write_file(&dir.path().join(".other.ctd~"), b"noise");
        fs::create_dir(dir.path().join(".otherdir~")).expect("mkdir");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&source, dir.path().join(".note.ctd~~")).expect("symlink");
        write_file(&dir.path().join(".ct-backup-xyz.tmp"), b"staging");

        let listed = list_backups(&source, &policy).expect("list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].slot, 1);
    }

    #[test]
    fn repeated_calls_keep_slot_count_stable() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"v1");
        let policy = BackupPolicy::with_keep(3, None);

        create_backup(&source, &policy).expect("first");
        write_file(&source, b"v2");
        create_backup(&source, &policy).expect("second");

        let listed = list_backups(&source, &policy).expect("list");
        assert_eq!(listed.len(), 2);
        let slot1 = listed.iter().find(|r| r.slot == 1).expect("slot1");
        assert_eq!(read_bytes(&slot1.path), b"v2".to_vec());
    }

    #[test]
    fn restore_disabled_policy_rejected() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"x");
        let enabled = BackupPolicy::with_keep(3, None);
        let record = create_backup(&source, &enabled)
            .expect("backup")
            .expect("record");
        let disabled = BackupPolicy::disabled();
        let target = source_file(dir.path(), "note.ctd", b"t");
        let err = restore_backup(&target, &record.path, &disabled).expect_err("error");
        assert!(matches!(err, BackupError::Disabled));
    }

    #[test]
    fn restore_to_nonexistent_target_succeeds() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"fresh");
        let policy = BackupPolicy::with_keep(3, None);
        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");

        fs::remove_file(&source).expect("remove source");
        let target = dir.path().join("note.ctd");
        restore_backup(&target, &record.path, &policy).expect("restore");
        assert_eq!(read_bytes(&target), b"fresh".to_vec());
    }

    #[test]
    fn restore_in_read_only_parent_fails_and_target_intact() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"backup bytes");
        let policy = BackupPolicy::with_keep(3, None);
        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");

        let target = source_file(dir.path(), "note.ctd", b"original");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).expect("chmod ro");
            let err = restore_backup(&target, &record.path, &policy).expect_err("error");
            assert!(matches!(err, BackupError::Io { .. }));
            assert_eq!(read_bytes(&target), b"original".to_vec());
            assert!(no_staging_left(dir.path()));
            fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).expect("chmod rw");
        }
    }

    #[test]
    fn non_scheme_backup_name_rejected() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"x");
        let policy = BackupPolicy::with_keep(3, None);
        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");

        let foreign = dir.path().join(".note.ctd.bak");
        fs::copy(&record.path, &foreign).expect("copy");
        let target = source_file(dir.path(), "note.ctd", b"t");
        let err = restore_backup(&target, &foreign, &policy).expect_err("error");
        assert!(matches!(err, BackupError::InvalidBackup(_)));
        assert_eq!(read_bytes(&target), b"t".to_vec());
    }

    #[test]
    fn empty_directory_backup_and_restore() {
        let dir = tempdir();
        let source = dir.path().join("empty-tree");
        fs::create_dir_all(&source).expect("mkdir");
        let policy = BackupPolicy::with_keep(3, None);
        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");
        assert_eq!(record.kind, BackupKind::Directory);
        assert_eq!(record.size, 0);

        fs::remove_dir_all(&source).expect("remove source");
        let target = dir.path().join("empty-tree");
        restore_backup(&target, &record.path, &policy).expect("restore");
        assert!(target.is_dir());
        assert!(fs::read_dir(&target).expect("read dir").next().is_none());
    }

    #[test]
    fn restore_over_existing_non_empty_directory() {
        let dir = tempdir();
        let source = dir.path().join("source-tree");
        fs::create_dir_all(source.join("a")).expect("mkdir");
        write_file(&source.join("a/file.bin"), b"new-content");
        let policy = BackupPolicy::with_keep(3, None);
        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");

        fs::remove_dir_all(&source).expect("remove source");
        let target = dir.path().join("source-tree");
        fs::create_dir_all(target.join("old")).expect("mkdir");
        write_file(&target.join("old/leftover.txt"), b"old");
        restore_backup(&target, &record.path, &policy).expect("restore");
        assert_eq!(
            read_bytes(&target.join("a/file.bin")),
            b"new-content".to_vec()
        );
        assert!(!target.join("old/leftover.txt").exists());
    }

    #[test]
    fn directory_symlink_children_rejected_without_traversal() {
        let dir = tempdir();
        let source = dir.path().join("tree");
        fs::create_dir_all(source.join("real-dir")).expect("mkdir");
        write_file(&source.join("real-file.txt"), b"real");
        let link_file = source.join("link-file.txt");
        let link_dir = source.join("link-dir");
        let link_dangling = source.join("dangling");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(source.join("real-file.txt"), &link_file)
                .expect("symlink to file");
            std::os::unix::fs::symlink(source.join("real-dir"), &link_dir).expect("symlink to dir");
            std::os::unix::fs::symlink(dir.path().join("missing-target"), &link_dangling)
                .expect("dangling symlink");
        }

        let policy = BackupPolicy::with_keep(3, None);
        let err = create_backup(&source, &policy).expect_err("symlink child rejected");
        assert!(matches!(
            err,
            BackupError::InvalidBackup(_) | BackupError::InvalidPath { .. }
        ));
        assert!(no_staging_left(dir.path()));
        // A surviving slot must not carry the symlink children into a copy.
        let slot = dir.path().join(".tree~");
        if slot.is_dir() {
            for entry in fs::read_dir(&slot).expect("read slot") {
                let name = entry.expect("entry").file_name();
                let lossy = name.to_string_lossy();
                assert!(!lossy.starts_with("link-"));
                assert_ne!(lossy, "dangling");
            }
        }
    }

    #[test]
    fn keep_above_max_rejected_before_touching_disk() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"x");
        let policy = BackupPolicy::with_keep(BackupPolicy::MAX_KEEP + 1, None);

        let err = create_backup(&source, &policy).expect_err("oversize keep rejected");
        assert!(matches!(err, BackupError::InvalidPath { .. }));
        assert!(matches!(
            list_backups(&source, &policy).expect_err("list rejected"),
            BackupError::InvalidPath { .. }
        ));

        let target = source_file(dir.path(), "other.ctd", b"y");
        let slot = dir.path().join(".note.ctd~");
        assert!(matches!(
            restore_backup(&target, &slot, &policy).expect_err("restore rejected"),
            BackupError::InvalidPath { .. }
        ));
        assert!(matches!(
            rotate_backups(&source, &policy).expect_err("rotate rejected"),
            BackupError::InvalidPath { .. }
        ));
    }

    #[test]
    fn keep_at_max_accepted_and_zero_stays_disabled() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"x");
        let policy = BackupPolicy::with_keep(BackupPolicy::MAX_KEEP, None);
        let record = create_backup(&source, &policy)
            .expect("backup")
            .expect("record");
        assert!(record.path.exists());

        let disabled = BackupPolicy::disabled();
        let another = source_file(dir.path(), "again.ctd", b"y");
        let none = create_backup(&another, &disabled).expect("disabled no touch");
        assert!(none.is_none());
    }

    #[test]
    fn directory_rotation_replaces_existing_slot_directory() {
        let dir = tempdir();
        let source = dir.path().join("tree");
        fs::create_dir_all(source.join("v1")).expect("mkdir");
        write_file(&source.join("v1/file.bin"), b"one");
        let policy = BackupPolicy::with_keep(2, None);

        create_backup(&source, &policy).expect("backup 1");
        write_file(&source.join("v1/file.bin"), b"two");
        create_backup(&source, &policy).expect("backup 2");
        write_file(&source.join("v1/file.bin"), b"three");
        create_backup(&source, &policy).expect("backup 3");

        let listed = list_backups(&source, &policy).expect("list");
        assert_eq!(listed.len(), 2);
    }

    #[test]
    fn rotation_failure_leaves_source_slot_and_no_staging() {
        let dir = tempdir();
        let source = dir.path().join("tree");
        fs::create_dir_all(source.join("a")).expect("mkdir");
        write_file(&source.join("a/f.bin"), b"payload");
        let policy = BackupPolicy::with_keep(3, None);
        create_backup(&source, &policy)
            .expect("backup")
            .expect("record");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555))
                .expect("chmod read-only");
            let err = rotate_backups(&source, &policy).expect_err("rotate failure");
            assert!(matches!(err, BackupError::Io { .. }));
            assert!(source.join("a/f.bin").exists());
            assert!(no_staging_left(dir.path()));
            fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755))
                .expect("chmod read-write");
        }
    }

    #[test]
    fn custom_backup_dir_regular_file_rejected() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"x");
        let file = dir.path().join("not-a-dir");
        write_file(&file, b"x");
        let policy = BackupPolicy::with_keep(3, Some(file.clone()));

        let err = create_backup(&source, &policy).expect_err("file backup dir rejected");
        match err {
            BackupError::InvalidPath { reason, .. } => {
                assert!(reason.contains("backup directory"), "reason: {reason}")
            }
            other => panic!("unexpected error {other:?}"),
        }
    }

    #[test]
    fn custom_backup_dir_missing_rejected() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"x");
        let missing = dir.path().join("missing-backup-dir");
        let policy = BackupPolicy::with_keep(3, Some(missing.clone()));

        let err = create_backup(&source, &policy).expect_err("missing backup dir rejected");
        match err {
            BackupError::InvalidPath { reason, .. } => {
                assert!(reason.contains("backup directory"), "reason: {reason}")
            }
            other => panic!("unexpected error {other:?}"),
        }
    }

    #[test]
    fn restore_slot_belonging_to_another_document_rejected() {
        let dir = tempdir();
        let source = source_file(dir.path(), "note.ctd", b"note bytes");
        let policy = BackupPolicy::with_keep(3, None);
        create_backup(&source, &policy)
            .expect("backup")
            .expect("record");

        let other_slot = dir.path().join(".other.ctd~");
        write_file(&other_slot, b"other");
        let target = source_file(dir.path(), "note.ctd", b"target");
        let err = restore_backup(&target, &other_slot, &policy).expect_err("foreign slot rejected");
        assert!(matches!(err, BackupError::InvalidBackup(_)));
        assert_eq!(read_bytes(&target), b"target".to_vec());
    }
}
