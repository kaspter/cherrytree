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
    let basename = document_basename(source)?;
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

/// 取源路径文件名作为 HTML `document_basename`（spec §3.2）。
///
/// `file_name()` 为 `None`（根路径等无文件名形态）或 basename 为空/含路径分隔符时，
/// 不兜底占位名，直接报 InvalidOptions 口径的运行期错误，避免静默掩盖非法输入。
pub(crate) fn document_basename(source: &Path) -> Result<String, CliFailure> {
    let name = source
        .file_name()
        .ok_or_else(|| {
            CliFailure::runtime(format!(
                "cannot determine document basename from source path: {}",
                source.display()
            ))
        })?
        .to_string_lossy()
        .into_owned();
    if name.is_empty() || name.contains('/') || name.contains('\\') {
        return Err(CliFailure::runtime(format!(
            "invalid document basename `{name}` for source path: {}",
            source.display()
        )));
    }
    Ok(name)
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
    // `symlink_metadata` 不跟随符号链接：缺失/不可读归运行期 IO 错误。
    let metadata = match std::fs::symlink_metadata(source) {
        Ok(metadata) => metadata,
        Err(error) => {
            return Err(CliFailure::runtime(format!(
                "cannot read {}: {error}",
                source.display()
            )));
        }
    };

    // 目录（非符号链接）→ 多文件文档；指向目录的符号链接不按目录形态处理，
    // 落到下方扩展名分支（spec §2.3 表注）。
    let is_real_dir = metadata.file_type().is_dir() && !metadata.file_type().is_symlink();
    if is_real_dir {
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
///
/// 不 panic（spec §9）：依次按 `CARGO_MANIFEST_DIR`、可执行文件相对路径、当前工作目录
/// 候选定位；全部不可用时返回明确错误。裸跑二进制不得因缺环境变量 exit 101。
pub(crate) fn fixtures_dir() -> Result<PathBuf, String> {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").ok();
    let exe = std::env::current_exe().ok();
    let cwd = std::env::current_dir().ok();
    resolve_fixtures_dir(manifest.as_deref(), exe.as_deref(), cwd.as_deref()).ok_or_else(|| {
        "cannot locate ct-testkit fixtures directory: CARGO_MANIFEST_DIR is unset \
         and no executable- or cwd-relative candidate exists"
            .to_owned()
    })
}

/// 纯函数：按候选基目录推导 fixtures 路径，返回第一个真实存在的目录。
fn resolve_fixtures_dir(
    manifest: Option<&str>,
    exe: Option<&Path>,
    cwd: Option<&Path>,
) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(manifest) = manifest {
        // `crates/ct-cli` → `crates/ct-testkit/fixtures`。
        candidates.push(PathBuf::from(manifest).join("../ct-testkit/fixtures"));
    }
    if let Some(exe) = exe
        && let Some(exe_dir) = exe.parent()
    {
        // 默认布局 `target/debug|release/ct-cli`，仓库根向上两级后位于 `crates/` 下。
        candidates.push(exe_dir.join("../../crates/ct-testkit/fixtures"));
    }
    if let Some(cwd) = cwd {
        candidates.push(cwd.join("crates/ct-testkit/fixtures"));
        candidates.push(cwd.join("../ct-testkit/fixtures"));
        candidates.push(cwd.join("../../ct-testkit/fixtures"));
        candidates.push(cwd.join("ct-testkit/fixtures"));
    }
    candidates.into_iter().find(|candidate| candidate.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::parse_node_id;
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

    /// 测试专用 fixtures 路径；测试环境下定位失败视为夹具缺失（单测豁免 panic）。
    fn fixtures() -> PathBuf {
        fixtures_dir().expect("ct-testkit fixtures must be locatable in tests")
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
        let src = fixtures().join("test_документ.ctb");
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
        let src = fixtures().join("test_документ.ctb");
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
        let src = fixtures().join("test_документ.ctd");
        assert_eq!(
            run_code(vec!["ct-cli".into(), "-t".into(), v(out.path()), v(&src)]),
            0
        );
    }

    #[test]
    fn txt_export_multifile_exits_zero() {
        let out = TestTempDir::new();
        let src = fixtures().join("test_папка");
        assert_eq!(
            run_code(vec!["ct-cli".into(), "-t".into(), v(out.path()), v(&src)]),
            0
        );
    }

    #[test]
    fn txt_export_ctx_with_password_exits_zero() {
        let out = TestTempDir::new();
        let src = fixtures().join("test_документ.ctx");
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
        let src = fixtures().join("test_документ.ctz");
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
        let missing = fixtures().join("does_not_exist.ctb");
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
        let note = fixtures().join("test.export.txt");
        assert_eq!(
            run_code(vec!["ct-cli".into(), "-t".into(), v(out.path()), v(&note)]),
            2
        );
    }

    #[test]
    fn missing_password_exits_one() {
        let out = TestTempDir::new();
        let ctx = fixtures().join("test_документ.ctx");
        assert_eq!(
            run_code(vec!["ct-cli".into(), "-t".into(), v(out.path()), v(&ctx)]),
            1
        );
    }

    #[test]
    fn wrong_password_exits_one() {
        let out = TestTempDir::new();
        let ctx = fixtures().join("test_документ.ctx");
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
        let ok = fixtures().join("test_документ.ctb");
        let missing = fixtures().join("does_not_exist.ctb");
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
        let src = fixtures().join("test_документ.ctb");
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

    #[test]
    fn node_id_parses_i64_boundaries() {
        // i64::MAX 合法；MAX+1 溢出、零、负数、前导 `+`、空白均非法（spec §5.4 R6）。
        assert!(parse_node_id("9223372036854775807").is_ok());
        assert!(parse_node_id("9223372036854775808").is_err());
        assert!(parse_node_id("0").is_err());
        assert!(parse_node_id("-1").is_err());
        assert!(parse_node_id("+5").is_err());
        assert!(parse_node_id(" 5").is_err());
        assert!(parse_node_id("5 ").is_err());
    }

    #[test]
    fn fixtures_resolves_without_manifest_env_without_panic() {
        // 裸跑二进制：manifest 缺失时回退 cwd 候选；全部缺失返回 None（不 panic）。
        assert!(resolve_fixtures_dir(None, None, None).is_none());

        let root = TestTempDir::new();
        let fixtures = root
            .path()
            .join("crates")
            .join("ct-testkit")
            .join("fixtures");
        fs::create_dir_all(&fixtures).expect("create fixture candidate");
        let resolved = resolve_fixtures_dir(None, None, Some(root.path()));
        assert_eq!(resolved, Some(fixtures));
    }

    #[test]
    fn html_basename_rejects_root_path_without_fallback() {
        // 根路径无文件名：不兜底占位名，直接返回错误（spec §3.2）。
        assert!(document_basename(Path::new("/")).is_err());
        let src = fixtures().join("test_документ.ctb");
        assert_eq!(
            document_basename(&src).expect("basename"),
            "test_документ.ctb"
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlink_to_directory_is_not_treated_as_multifile() {
        use std::os::unix::fs::symlink;
        let dir = TestTempDir::new();
        let target = fixtures().join("test_папка");
        let link = dir.path().join("link_to_dir");
        symlink(&target, &link).expect("create symlink to multifile directory");

        let out = TestTempDir::new();
        // 无扩展名符号链接：不跟随为目录，落到扩展名分支 → 不可识别格式 exit 2。
        assert_eq!(
            run_code(vec!["ct-cli".into(), "-x".into(), v(out.path()), v(&link)]),
            2
        );
    }
}
