//! 格式探测、加载分派与 TXT/HTML 导出装配（spec `cli.md` §2.3 / §3）。
//!
//! - TXT：直接走路径级入口 `export_txt_dir`，其内部完成格式探测/加载/口令透传。
//! - HTML：先经 `ct-storage` 加载得到 [`Document`]，再调 IR 级入口 `export_html_dir`；
//!   `document_basename` 取源路径文件名（含扩展名）。
//! - 多文档 × TXT/HTML 逐组合处理；单组合失败记录后继续其余组合（spec §3.4）。

use std::path::{Path, PathBuf};

use clap::Parser;
use ct_core::Document;
use ct_export::html::{HtmlExportError, HtmlExportOptions, export_html_dir};
use ct_export::{TxtExportError, TxtExportOptions, export_txt_dir};
use ct_storage::{crypt, ctb, ctd, multifile};

use crate::args::Cli;
use crate::error::CliFailure;
use crate::selftest;

/// CLI 入口：解析 argv → 校验 → 逐文档导出，返回进程退出码（0/1/2）。
pub fn run(argv: Vec<String>) -> i32 {
    // 内部自检 harness（spec §6.3）：非上游选项，独立分发。
    if argv.get(1).map(String::as_str) == Some("selftest") {
        return selftest::run();
    }

    let cli = match Cli::try_parse_from(argv) {
        Ok(cli) => cli,
        Err(error) => {
            use clap::error::ErrorKind;
            match error.kind() {
                // `--help`/`-h`：clap 渲染帮助后正常退出 0（spec §6.1）。
                ErrorKind::DisplayHelp
                | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
                | ErrorKind::DisplayVersion => {
                    error.print().ok();
                    return 0;
                }
                // 未知选项/缺参数/类型错误由 clap 拒绝，映射 exit 2（spec §5.3/§5.6）。
                _ => {
                    eprintln!("{error}");
                    return 2;
                }
            }
        }
    };

    // 本地选项先行：`--version` 命中即打印版本并退出（spec §2.2）。
    if cli.version {
        println!("CherryTree {}", env!("CARGO_PKG_VERSION"));
        return 0;
    }

    if let Err(failure) = cli.validate() {
        failure.emit();
        return failure.exit_code() as i32;
    }

    // R16：headless 无可执行动作（spec §5.7）。
    if !cli.has_export_action() {
        let failure = CliFailure::usage(
            "CherryTree: no action specified (use --export_to_txt_dir, --export_to_html_dir, --version or --help)",
        );
        failure.emit();
        return failure.exit_code() as i32;
    }

    let failures = export_all(&cli);
    for failure in &failures {
        failure.emit();
    }
    // 任一 Usage(2) 优先于 Runtime(1)；全部成功 → 0（spec §5.1/§5.5）。
    failures
        .iter()
        .map(CliFailure::exit_code)
        .max()
        .unwrap_or(0) as i32
}

/// 逐文档 × 逐导出器执行导出，收集全部失败（spec §3.4）。
fn export_all(cli: &Cli) -> Vec<CliFailure> {
    let mut failures = Vec::new();
    for source in &cli.files {
        if let Some(txt_dir) = &cli.export_to_txt_dir
            && let Err(failure) = export_txt_one(source, txt_dir, cli)
        {
            failures.push(failure);
        }
        if let Some(html_dir) = &cli.export_to_html_dir
            && let Err(failure) = export_html_one(source, html_dir, cli)
        {
            failures.push(failure);
        }
    }
    failures
}

/// TXT 导出：选项映射到 [`TxtExportOptions`]（spec §3.1）。
fn export_txt_one(source: &Path, out_dir: &Path, cli: &Cli) -> Result<(), CliFailure> {
    let options = TxtExportOptions {
        include_node_name: true,
        subfolders: false,
        exclude_node_id: false,
        include_empty_parents: false,
        single_file: cli.export_single_file,
        overwrite: cli.export_overwrite,
    };
    match export_txt_dir(source, out_dir, &options, cli.password.as_deref()) {
        Ok(_) => Ok(()),
        Err(error) => Err(classify_txt_error(&error, source)),
    }
}

/// 把 TXT 导出器错误映射为 CLI 失败分类（spec §5.5）。
fn classify_txt_error(error: &TxtExportError, source: &Path) -> CliFailure {
    match error {
        TxtExportError::UnsupportedFormat(_) => CliFailure::unsupported_format(source),
        TxtExportError::InvalidOption(message) => CliFailure::runtime(message.clone()),
        TxtExportError::Storage(inner) => {
            CliFailure::runtime(format!("cannot load document: {inner}"))
        }
        TxtExportError::Io { path, source: io } => {
            CliFailure::runtime(format!("cannot read {}: {io}", path.display()))
        }
        TxtExportError::WriteFailed { path, message } => {
            CliFailure::runtime(format!("write failed for {}: {message}", path.display()))
        }
    }
}

/// HTML 导出：CLI 先加载文档，再调 IR 级入口（spec §3.2）。
fn export_html_one(source: &Path, out_dir: &Path, cli: &Cli) -> Result<(), CliFailure> {
    let document = load_document(source, cli.password.as_deref())?;
    let basename = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document".to_owned());
    let options = HtmlExportOptions {
        roots: None,
        include_subnodes: true,
        include_node_name: true,
        index_in_page: true,
        single_file: cli.export_single_file,
        overwrite: cli.export_overwrite,
        document_basename: basename,
    };
    match export_html_dir(&document, out_dir, &options) {
        Ok(_) => Ok(()),
        Err(error) => Err(classify_html_error(&error)),
    }
}

/// 把 HTML 导出器错误映射为 CLI 运行期失败（spec §5.5；落盘失败 exit 1）。
fn classify_html_error(error: &HtmlExportError) -> CliFailure {
    match error {
        HtmlExportError::InvalidOptions(message) | HtmlExportError::InvalidOutputPath(message) => {
            CliFailure::runtime(message.clone())
        }
        HtmlExportError::Io { source } => CliFailure::runtime(format!("io: {source}")),
        HtmlExportError::Unsupported(message) => CliFailure::runtime(message.clone()),
    }
}

/// 按 §2.3 格式探测规则经 `ct-storage` 加载文档（HTML 路径复用；selftest 亦调用）。
pub(crate) fn load_document(source: &Path, password: Option<&str>) -> Result<Document, CliFailure> {
    if !source.exists() {
        return Err(CliFailure::runtime(format!(
            "cannot read {}: source document not found",
            source.display()
        )));
    }

    // 目录（非符号链接）→ 多文件文档。
    if source.is_dir() {
        return multifile::load_multifile(source)
            .map_err(|e| CliFailure::runtime(format!("cannot load document: {e}")))
            .map(|result| result.document);
    }

    let extension = source
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match extension.as_str() {
        "ctb" => ctb::load_ctb(source)
            .map_err(|e| CliFailure::runtime(format!("cannot load document: {e}")))
            .map(|result| result.document),
        "ctd" => ctd::load_ctd(source)
            .map_err(|e| CliFailure::runtime(format!("cannot load document: {e}")))
            .map(|result| result.document),
        "ctx" | "ctz" => {
            // 口令仅作用于加密容器；缺失按 crypt 错误映射 exit 1（spec §2.3/§5.5）。
            let password = password
                .ok_or_else(|| CliFailure::runtime("password required for encrypted archive"))?;
            crypt::load_encrypted(source, password)
                .map_err(|e| CliFailure::runtime(format!("cannot load document: {e}")))
                .map(|result| result.document)
        }
        _ => Err(CliFailure::unsupported_format(source)),
    }
}

/// 供 selftest/测试使用的 fixtures 目录定位。
pub(crate) fn fixtures_dir() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    PathBuf::from(manifest).join("../ct-testkit/fixtures")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};

    static TEST_COUNTER: AtomicU32 = AtomicU32::new(0);

    /// 测试专用临时目录，Drop 时整体清理。
    struct TestTempDir(PathBuf);

    impl TestTempDir {
        fn new() -> Self {
            let n = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir = env::temp_dir().join(format!("ct-cli-test-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).expect("create test temp dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestTempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn run_code(argv: Vec<String>) -> i32 {
        super::run(argv)
    }

    fn v(path: &Path) -> String {
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn version_exits_zero() {
        assert_eq!(run_code(vec!["ct-cli".into(), "--version".into()]), 0);
    }

    #[test]
    fn help_exits_zero() {
        assert_eq!(run_code(vec!["ct-cli".into(), "-h".into()]), 0);
        assert_eq!(run_code(vec!["ct-cli".into(), "--help".into()]), 0);
    }

    #[test]
    fn no_action_exits_two() {
        assert_eq!(run_code(vec!["ct-cli".into()]), 2);
    }

    #[test]
    fn unknown_option_exits_two() {
        assert_eq!(
            run_code(vec!["ct-cli".into(), "--definitely-unknown".into()]),
            2
        );
    }

    #[test]
    fn conflict_node_and_node_id_exits_two() {
        assert_eq!(
            run_code(vec![
                "ct-cli".into(),
                "-i".into(),
                "5".into(),
                "-n".into(),
                "x".into()
            ]),
            2
        );
    }

    #[test]
    fn conflict_node_id_with_export_exits_two() {
        assert_eq!(
            run_code(vec![
                "ct-cli".into(),
                "-i".into(),
                "5".into(),
                "--export_to_txt_dir".into(),
                "/tmp/x".into()
            ]),
            2
        );
    }

    #[test]
    fn bad_node_id_exits_two() {
        assert_eq!(
            run_code(vec!["ct-cli".into(), "-i".into(), "abc".into()]),
            2
        );
    }

    #[test]
    fn node_id_with_two_files_exits_two() {
        assert_eq!(
            run_code(vec![
                "ct-cli".into(),
                "-i".into(),
                "5".into(),
                "a.ctb".into(),
                "b.ctb".into()
            ]),
            2
        );
    }

    #[test]
    fn txt_export_real_ctb_exits_zero() {
        let out = TestTempDir::new();
        let src = fixtures_dir().join("test_документ.ctb");
        assert_eq!(
            run_code(vec![
                "ct-cli".into(),
                "--export_to_txt_dir".into(),
                v(out.path()),
                v(&src)
            ]),
            0
        );
    }

    #[test]
    fn html_export_real_ctb_exits_zero() {
        let out = TestTempDir::new();
        let src = fixtures_dir().join("test_документ.ctb");
        assert_eq!(
            run_code(vec![
                "ct-cli".into(),
                "--export_to_html_dir".into(),
                v(out.path()),
                v(&src)
            ]),
            0
        );
    }

    #[test]
    fn txt_export_real_ctd_exits_zero() {
        let out = TestTempDir::new();
        let src = fixtures_dir().join("test_документ.ctd");
        assert_eq!(
            run_code(vec!["ct-cli".into(), "-t".into(), v(out.path()), v(&src)]),
            0
        );
    }

    #[test]
    fn txt_export_multifile_exits_zero() {
        let out = TestTempDir::new();
        let src = fixtures_dir().join("test_папка");
        assert_eq!(
            run_code(vec!["ct-cli".into(), "-t".into(), v(out.path()), v(&src)]),
            0
        );
    }

    #[test]
    fn txt_export_ctx_with_password_exits_zero() {
        let out = TestTempDir::new();
        let src = fixtures_dir().join("test_документ.ctx");
        assert_eq!(
            run_code(vec![
                "ct-cli".into(),
                "-P".into(),
                "7zr".into(),
                "-t".into(),
                v(out.path()),
                v(&src)
            ]),
            0
        );
    }

    #[test]
    fn html_export_ctz_with_password_exits_zero() {
        let out = TestTempDir::new();
        let src = fixtures_dir().join("test_документ.ctz");
        assert_eq!(
            run_code(vec![
                "ct-cli".into(),
                "-P".into(),
                "7zr".into(),
                "-x".into(),
                v(out.path()),
                v(&src)
            ]),
            0
        );
    }

    #[test]
    fn missing_source_exits_one() {
        let out = TestTempDir::new();
        let missing = fixtures_dir().join("does_not_exist.ctb");
        assert_eq!(
            run_code(vec![
                "ct-cli".into(),
                "-t".into(),
                v(out.path()),
                v(&missing)
            ]),
            1
        );
    }

    #[test]
    fn unsupported_format_exits_two() {
        let out = TestTempDir::new();
        let note = fixtures_dir().join("test.export.txt");
        assert_eq!(
            run_code(vec!["ct-cli".into(), "-t".into(), v(out.path()), v(&note)]),
            2
        );
    }

    #[test]
    fn missing_password_exits_one() {
        let out = TestTempDir::new();
        let ctx = fixtures_dir().join("test_документ.ctx");
        assert_eq!(
            run_code(vec!["ct-cli".into(), "-t".into(), v(out.path()), v(&ctx)]),
            1
        );
    }

    #[test]
    fn wrong_password_exits_one() {
        let out = TestTempDir::new();
        let ctx = fixtures_dir().join("test_документ.ctx");
        assert_eq!(
            run_code(vec![
                "ct-cli".into(),
                "-P".into(),
                "nope".into(),
                "-t".into(),
                v(out.path()),
                v(&ctx)
            ]),
            1
        );
    }

    #[test]
    fn one_failing_file_exits_one_even_if_others_ok() {
        let out = TestTempDir::new();
        let ok = fixtures_dir().join("test_документ.ctb");
        let missing = fixtures_dir().join("does_not_exist.ctb");
        assert_eq!(
            run_code(vec![
                "ct-cli".into(),
                "-t".into(),
                v(out.path()),
                v(&ok),
                v(&missing)
            ]),
            1
        );
    }

    #[test]
    fn non_overwrite_creates_suffixed_sibling_and_overwrite_replaces() {
        let out = TestTempDir::new();
        let src = fixtures_dir().join("test_документ.ctb");
        let defaults = TxtExportOptions::default();
        let first = export_txt_dir(&src, out.path(), &defaults, None).expect("first export");
        let second = export_txt_dir(&src, out.path(), &defaults, None).expect("second export");
        assert_ne!(first.root_dir, second.root_dir);

        let overwrite = TxtExportOptions {
            overwrite: true,
            ..Default::default()
        };
        let third = export_txt_dir(&src, out.path(), &overwrite, None).expect("third export");
        assert_eq!(third.root_dir, first.root_dir);
    }
}
