//! 目录型多文件存储比对（待 T1.6 `ct_storage::multifile` 合并后接入）。
//!
//! 阶段一该模块仅留占位：CLI 全量模式暂不纳入 multifile fixture；阶段二补
//! 加载侧 `load_multifile` 与独立目录 walker 真值（含 SourCherry 兜底）。

use std::path::Path;

use crate::compare::CompareReport;

/// 占位比对入口：T1.6 合并前一律返回错误。
pub(crate) fn compare_multifile_fixture(
    fixture: &str,
    _path: &Path,
    _with_timestamps: bool,
) -> Result<CompareReport, String> {
    Err(format!("multifile harness pending T1.6 merge: {fixture}"))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "waiting for ct_storage::multifile (T1.6) to merge"]
    fn multifile_fixtures_zero_diff() {}
}
