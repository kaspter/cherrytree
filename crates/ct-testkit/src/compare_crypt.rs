//! `.ctx` / `.ctz` 加密容器比对。
//!
//! 加载侧：`load_encrypted(path, "7zr")`；内层为 `.ctb` 时另把解密字节落到临时
//! 暂存文件再走 `load_ctb`，使投影口径与 ctb raw projector 完全一致。
//!
//! 真值侧：`.ctx` 取 `extract_encrypted(path, "7zr").bytes` 解密内层字节的独立
//! SQLite truth（只解密、不加载模型）；`.ctz` 取同名明文对应物 `.ctd` 的独立
//! XML truth，无明文对应物（`7zr.ctz`）时用解密字节的独立 XML truth。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use ct_storage::crypt::{extract_encrypted, load_encrypted};
use ct_storage::ctb::load_ctb;
use serde_json::Value;

use crate::compare::CompareReport;
use crate::compare_ctb::{project_ctb_raw, read_truth_tables};
use crate::compare_ctd::truth_document_from_bytes;
use crate::unify::{TEST_PASSWORD, project_document};

static SCRATCH_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// 比对单个加密容器 fixture。
pub(crate) fn compare_crypt_fixture(
    fixture: &str,
    path: &Path,
    with_timestamps: bool,
) -> Result<CompareReport, String> {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "ctx" => compare_ctx(fixture, path, with_timestamps),
        "ctz" => compare_ctz(fixture, path, with_timestamps),
        other => Err(format!("unsupported encrypted container: {other}")),
    }
}

fn compare_ctx(fixture: &str, path: &Path, with_timestamps: bool) -> Result<CompareReport, String> {
    // load_encrypted 校验容器可解密（保留加载侧校验路径）；真值与加载模型都来自
    // 解密内层字节，避免明文 `.ctb` 的 NULL/0 编码差异进入 canonical 真值。
    let _container = load_encrypted(path, TEST_PASSWORD)
        .map_err(|err| format!("cannot load encrypted ctx {fixture}: {err}"))?;
    let bytes = extract_encrypted(path, TEST_PASSWORD)
        .map_err(|err| format!("cannot extract inner bytes for {fixture}: {err}"))?;
    let scratch = scratch_bytes(&bytes.bytes, "ctb")?;
    let _guard = ScratchGuard(scratch.clone());

    // 真值：对内层解密字节做独立 SQLite 查询（只解密、不加载模型）。
    let truth_tables = read_truth_tables(&scratch)
        .map_err(|err| format!("cannot read inner ctb truth for {fixture}: {err}"))?;
    let truth_doc = project_ctb_raw(&truth_tables, "ctx", with_timestamps)?;

    // 加载侧：ct-storage 读取器打开内层字节，投影口径与真值一致。
    let loaded =
        load_ctb(&scratch).map_err(|err| format!("cannot load inner ctb for {fixture}: {err}"))?;
    let loaded_doc = project_ctb_raw(&loaded.raw, "ctx", with_timestamps)?;

    diff_report(fixture, "ctx", &truth_doc, &loaded_doc)
}

fn compare_ctz(fixture: &str, path: &Path, with_timestamps: bool) -> Result<CompareReport, String> {
    let loaded = load_encrypted(path, TEST_PASSWORD)
        .map_err(|err| format!("cannot load encrypted ctz {fixture}: {err}"))?;
    let loaded_doc = project_document(&loaded.document, "ctz", with_timestamps);

    let truth_doc = match plaintext_counterpart(fixture, ".ctd") {
        Some(counterpart) => {
            let source = std::fs::read_to_string(&counterpart)
                .map_err(|err| format!("cannot read ctd truth for {fixture}: {err}"))?;
            crate::compare_ctd::truth_document_from_source(&source, with_timestamps, "ctz")?
        }
        None => {
            let bytes = extract_encrypted(path, TEST_PASSWORD)
                .map_err(|err| format!("cannot extract inner ctd bytes for {fixture}: {err}"))?;
            truth_document_from_bytes(&bytes.bytes, with_timestamps, "ctz")?
        }
    };

    diff_report(fixture, "ctz", &truth_doc, &loaded_doc)
}

fn counterpart_path(fixture: &str, extension: &str) -> PathBuf {
    let stem = Path::new(fixture)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("");
    crate::fixtures_dir().join(format!("{stem}{extension}"))
}

fn plaintext_counterpart(fixture: &str, extension: &str) -> Option<PathBuf> {
    let path = counterpart_path(fixture, extension);
    path.exists().then_some(path)
}

fn scratch_bytes(bytes: &[u8], extension: &str) -> Result<PathBuf, String> {
    let counter = SCRATCH_COUNTER.fetch_add(1, Ordering::SeqCst);
    let mut path = std::env::temp_dir().join(format!("ct_t17_{}_{}", std::process::id(), counter));
    path.set_extension(extension);
    std::fs::write(&path, bytes).map_err(|err| format!("cannot write scratch file: {err}"))?;
    Ok(path)
}

struct ScratchGuard(PathBuf);

impl Drop for ScratchGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn diff_report(
    fixture: &str,
    storage_kind: &str,
    truth: &Value,
    loaded: &Value,
) -> Result<CompareReport, String> {
    let mut differences = Vec::new();
    crate::compare::diff_values("", truth, loaded, &mut differences);
    let exact = differences.is_empty();
    Ok(CompareReport {
        fixture: fixture.to_owned(),
        storage_kind: storage_kind.to_owned(),
        exact,
        difference_count: differences.len(),
        differences,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn crypt_fixtures_zero_diff() {
        for fixture in ["test_документ.ctx", "test_документ.ctz", "7zr.ctz"] {
            let report = crate::compare::compare_fixture(fixture, false)
                .expect("encrypted compare succeeds");
            assert!(report.exact, "{fixture}: {:#?}", report.differences);
            assert_eq!(report.difference_count, 0, "{fixture}");
        }
    }

    #[test]
    fn crypt_with_timestamps_zero_diff() {
        for fixture in ["test_документ.ctx", "test_документ.ctz"] {
            let report =
                crate::compare::compare_fixture(fixture, true).expect("encrypted compare succeeds");
            assert!(report.exact, "{fixture}: {:#?}", report.differences);
            assert_eq!(report.difference_count, 0, "{fixture}");
        }
    }
}
