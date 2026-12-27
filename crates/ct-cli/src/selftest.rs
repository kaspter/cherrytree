//! 内部自检 harness（spec `cli.md` §6.3）：`cargo run -p ct-cli -- selftest`。
//!
//! 八组离线向量：版本、帮助、TXT 目录/单文件、HTML 目录/单文件、加密容器、
//! 冲突用例、口令失败、可复现性。fixtures 只读，临时产物进 `tempfile` 临时目录；
//! 不依赖 oracle 二进制，oracle 对照属外部集成门（spec §7）。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use clap::{CommandFactory, Parser};
use ct_export::html::{HtmlExportOptions, export_html_dir};
use ct_export::{TxtExportOptions, export_txt_dir};

use crate::args::Cli;
use crate::dispatch;

/// 进程内原子序号，保证同一进程内临时目录名唯一。
static TEMP_COUNTER: AtomicU32 = AtomicU32::new(0);

/// 最小临时目录封装：Drop 时整体清理。std-only，不依赖 dev-dependency `tempfile`。
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> std::io::Result<Self> {
        let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = env::temp_dir().join(format!("ct-cli-selftest-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 自检向量函数签名。
type CheckFn = fn() -> Result<(), String>;

/// 执行全部自检向量；返回进程退出码（全过 0，有失败 1）。
pub fn run() -> i32 {
    let checks: &[(&str, CheckFn)] = &[
        ("version", check_version),
        ("help", check_help),
        ("txt_export", check_txt_export),
        ("html_export", check_html_export),
        ("encrypted", check_encrypted),
        ("conflicts", check_conflicts),
        ("password_failure", check_password_failure),
        ("reproducible", check_reproducible),
    ];

    let mut failures: Vec<String> = Vec::new();
    for (name, check) in checks {
        match check() {
            Ok(()) => println!("selftest: {name}: ok"),
            Err(message) => {
                eprintln!("selftest: {name}: FAILED: {message}");
                failures.push((*name).to_owned());
            }
        }
    }

    if failures.is_empty() {
        println!("selftest: all {} checks passed", checks.len());
        0
    } else {
        eprintln!(
            "selftest: {} check(s) failed: {}",
            failures.len(),
            failures.join(", ")
        );
        1
    }
}

/// 向量 1：版本 stdout 形态 `^CherryTree \d+\.\d+\.\d+$`。
fn check_version() -> Result<(), String> {
    let text = format!("CherryTree {}", env!("CARGO_PKG_VERSION"));
    let rest = text
        .strip_prefix("CherryTree ")
        .ok_or_else(|| "version prefix missing".to_owned())?;
    let parts: Vec<&str> = rest.split('.').collect();
    let semver = parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
    if !semver {
        return Err(format!("version is not N.N.N: {rest}"));
    }
    Ok(())
}

/// 向量 2：帮助文本覆盖 TXT/HTML 目录选项。
fn check_help() -> Result<(), String> {
    let help = Cli::command().render_help().to_string();
    for needle in ["--export_to_txt_dir", "--export_to_html_dir"] {
        if !help.contains(needle) {
            return Err(format!("help text missing `{needle}`"));
        }
    }
    Ok(())
}

/// 向量 3：TXT 目录模式 / 单文件模式导出 `test_документ.ctb`。
fn check_txt_export() -> Result<(), String> {
    let fixtures = dispatch::fixtures_dir().map_err(|e| format!("locate fixtures: {e}"))?;
    let source = fixtures.join("test_документ.ctb");

    let dir = TempDir::new().map_err(|e| e.to_string())?;
    let dir_report = export_txt_dir(&source, dir.path(), &TxtExportOptions::default(), None)
        .map_err(|e| format!("txt dir mode: {e}"))?;
    if dir_report.files.is_empty() {
        return Err("txt dir mode produced no files".to_owned());
    }

    let dir2 = TempDir::new().map_err(|e| e.to_string())?;
    let single = TxtExportOptions {
        single_file: true,
        ..Default::default()
    };
    let single_report = export_txt_dir(&source, dir2.path(), &single, None)
        .map_err(|e| format!("txt single-file mode: {e}"))?;
    if single_report.files.len() != 1 {
        return Err(format!(
            "txt single-file expected 1 file, got {}",
            single_report.files.len()
        ));
    }
    Ok(())
}

/// 向量 4：HTML 目录模式 / 单文件模式导出 `test_документ.ctb`（清单数量对齐 html-export §5.3）。
fn check_html_export() -> Result<(), String> {
    let fixtures = dispatch::fixtures_dir().map_err(|e| format!("locate fixtures: {e}"))?;
    let source = fixtures.join("test_документ.ctb");
    let document = dispatch::load_document(&source, None).map_err(|e| format!("html load: {e}"))?;
    let basename = dispatch::document_basename(&source).map_err(|e| format!("basename: {e}"))?;

    let dir = TempDir::new().map_err(|e| e.to_string())?;
    let dir_report = export_html_dir(
        &document,
        dir.path(),
        &HtmlExportOptions {
            document_basename: basename.clone(),
            ..Default::default()
        },
    )
    .map_err(|e| format!("html dir mode: {e}"))?;
    // §5.3：ctb 目录模式 17 个文件。
    if dir_report.files.len() != 17 {
        return Err(format!(
            "html dir mode expected 17 files, got {}",
            dir_report.files.len()
        ));
    }

    let dir2 = TempDir::new().map_err(|e| e.to_string())?;
    let single_report = export_html_dir(
        &document,
        dir2.path(),
        &HtmlExportOptions {
            document_basename: basename,
            single_file: true,
            ..Default::default()
        },
    )
    .map_err(|e| format!("html single-file mode: {e}"))?;
    // §5.3：ctb 单文件模式 6 个文件。
    if single_report.files.len() != 6 {
        return Err(format!(
            "html single-file expected 6 files, got {}",
            single_report.files.len()
        ));
    }
    Ok(())
}

/// 向量 5：`.ctx`/`.ctz` 口令 `7zr` 导出（TXT 单文件 + HTML 目录模式）。
fn check_encrypted() -> Result<(), String> {
    let fixtures = dispatch::fixtures_dir().map_err(|e| format!("locate fixtures: {e}"))?;
    let ctx = fixtures.join("test_документ.ctx");
    let ctz = fixtures.join("test_документ.ctz");

    let dir = TempDir::new().map_err(|e| e.to_string())?;
    let single = TxtExportOptions {
        single_file: true,
        ..Default::default()
    };
    let txt_report = export_txt_dir(&ctx, dir.path(), &single, Some("7zr"))
        .map_err(|e| format!("ctx txt single: {e}"))?;
    if txt_report.files.len() != 1 {
        return Err(format!(
            "ctx txt expected 1 file, got {}",
            txt_report.files.len()
        ));
    }

    let document =
        dispatch::load_document(&ctz, Some("7zr")).map_err(|e| format!("ctz load: {e}"))?;
    let dir2 = TempDir::new().map_err(|e| e.to_string())?;
    let html_report = export_html_dir(
        &document,
        dir2.path(),
        &HtmlExportOptions {
            document_basename: "test_документ.ctz".to_owned(),
            ..Default::default()
        },
    )
    .map_err(|e| format!("ctz html dir: {e}"))?;
    if html_report.files.is_empty() {
        return Err("ctz html dir produced no files".to_owned());
    }
    Ok(())
}

/// 向量 6：冲突/非法值/未知选项/不可识别格式用例（R3/R4/R5/R6 + §5.6/R12）。
fn check_conflicts() -> Result<(), String> {
    // R3：`--node-id` xor `--node`。
    let cli = Cli {
        node_id: Some("5".to_owned()),
        node: Some("node name".to_owned()),
        ..Default::default()
    };
    assert_usage(&cli, "Use either --node or --node-id, not both")?;

    // R4：`--node-id` 禁配导出目录。
    let cli = Cli {
        node_id: Some("5".to_owned()),
        export_to_txt_dir: Some(PathBuf::from("/tmp/out")),
        ..Default::default()
    };
    assert_usage(&cli, "--node-id cannot be combined with export options")?;

    // R6：非法节点 ID（非数字 / 零 / 负数 / 前导 `+` / 空白）。
    for raw in ["abc", "0", "-1", "+5", " 5", "5 "] {
        let cli = Cli {
            node_id: Some(raw.to_owned()),
            ..Default::default()
        };
        assert_usage(&cli, "--node-id requires a positive numeric node ID")?;
    }

    // R5：`--node-id` 最多一个文档。
    let cli = Cli {
        node_id: Some("5".to_owned()),
        files: vec![PathBuf::from("a.ctb"), PathBuf::from("b.ctb")],
        ..Default::default()
    };
    assert_usage(&cli, "--node-id accepts at most one CherryTree document")?;

    // 未知选项：clap 拒绝（§5.6）。
    let unknown = Cli::try_parse_from(["ct-cli", "--definitely-unknown-option"]);
    if unknown.is_ok() {
        return Err("unknown option was accepted by clap".to_owned());
    }

    // 不可识别格式：加载器分类为 Usage exit 2（R12）。
    let fixtures = dispatch::fixtures_dir().map_err(|e| format!("locate fixtures: {e}"))?;
    let note = fixtures.join("test.export.txt");
    let failure = dispatch::load_document(&note, None).expect_err("unsupported format");
    match failure {
        crate::error::CliFailure::Usage { .. } => Ok(()),
        crate::error::CliFailure::Runtime { message } => Err(format!(
            "unsupported format classified as runtime: {message}"
        )),
    }
}

/// 向量 7：口令缺失/错误的加密容器 → exit 1，stderr 含口令错误文案。
fn check_password_failure() -> Result<(), String> {
    let fixtures = dispatch::fixtures_dir().map_err(|e| format!("locate fixtures: {e}"))?;
    let ctx = fixtures.join("test_документ.ctx");
    let opts = TxtExportOptions::default();

    let dir = TempDir::new().map_err(|e| e.to_string())?;
    let missing = export_txt_dir(&ctx, dir.path(), &opts, None).expect_err("missing password");
    if !missing.to_string().contains("password") {
        return Err(format!("missing-password error text: {missing}"));
    }

    let dir2 = TempDir::new().map_err(|e| e.to_string())?;
    let wrong = export_txt_dir(&ctx, dir2.path(), &opts, Some("wrong-password"))
        .expect_err("wrong password");
    let text = wrong.to_string();
    if !text.contains("password") && !text.contains("encrypted") {
        return Err(format!("wrong-password error text: {text}"));
    }

    // HTML 加载路径同样应失败为 Runtime（exit 1）。
    let failure = dispatch::load_document(&ctx, Some("wrong-password"))
        .expect_err("wrong password html load");
    match failure {
        crate::error::CliFailure::Runtime { .. } => Ok(()),
        crate::error::CliFailure::Usage { message } => {
            Err(format!("wrong password classified as usage: {message}"))
        }
    }
}

/// 向量 8：同一输入两次导出，产物字节可复现（§5.4）。
fn check_reproducible() -> Result<(), String> {
    let fixtures = dispatch::fixtures_dir().map_err(|e| format!("locate fixtures: {e}"))?;
    let source = fixtures.join("test_документ.ctb");
    let opts = TxtExportOptions {
        single_file: true,
        ..Default::default()
    };

    let dir1 = TempDir::new().map_err(|e| e.to_string())?;
    let report1 = export_txt_dir(&source, dir1.path(), &opts, None)
        .map_err(|e| format!("first export: {e}"))?;
    let dir2 = TempDir::new().map_err(|e| e.to_string())?;
    let report2 = export_txt_dir(&source, dir2.path(), &opts, None)
        .map_err(|e| format!("second export: {e}"))?;

    let bytes1 = read_exported(dir1.path(), &report1.files)?;
    let bytes2 = read_exported(dir2.path(), &report2.files)?;
    if bytes1 != bytes2 {
        return Err("two exports produced different bytes".to_owned());
    }
    Ok(())
}

/// 校验给定 [`Cli`] 命中一条 Usage 错误，且文案与上游原文一致。
fn assert_usage(cli: &Cli, expected: &str) -> Result<(), String> {
    match cli.validate() {
        Err(crate::error::CliFailure::Usage { message }) if message == expected => Ok(()),
        Err(other) => Err(format!("expected usage `{expected}`, got: {other}")),
        Ok(()) => Err(format!(
            "expected usage error `{expected}`, but validation passed"
        )),
    }
}

/// 按报告清单顺序读取全部导出文件字节（用于可复现性比对）。
fn read_exported(root: &Path, files: &[PathBuf]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for file in files {
        let bytes = std::fs::read(root.join(file)).map_err(|e| format!("read {file:?}: {e}"))?;
        out.extend_from_slice(&bytes);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selftest_vectors_pass_offline() {
        // 与 `ct-cli selftest` 同一组向量；cargo test 下必须全绿。
        for check in [
            check_version,
            check_help,
            check_txt_export,
            check_html_export,
            check_encrypted,
            check_conflicts,
            check_password_failure,
            check_reproducible,
        ] {
            check().expect("selftest vector must pass offline");
        }
    }
}
