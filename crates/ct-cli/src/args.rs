//! clap 选项结构与上游选项矩阵（spec `cli.md` §1）。
//!
//! v1 实现：`--version/-V`、`--export_to_txt_dir/-t`、`--export_to_html_dir/-x`、
//! `--export_overwrite/-w`、`--export_single_file/-s`、`--password/-P`、`--node/-n`、
//! `--anchor/-a`、`--node-id/-i` 与位置参数。`--help/-h` 由 clap 内置提供。
//! 预留未定义选项（`--duplicate`/`--name`/`--export_to_pdf_dir/-p`/`--new_window/-N`/
//! `--secondary_session/-S`）不在此注册，按未知选项 exit 2（spec §4.1–§4.3/§5.6）。

use clap::{Parser, ValueHint};
use std::path::PathBuf;

use crate::error::CliFailure;

/// 上游 `ct_app.cc` 命令行选项的 clap 镜像。
#[derive(Debug, Default, Parser)]
#[command(
    name = "ct-cli",
    about = "Headless CLI aligned with upstream CherryTree ct_app.cc options"
)]
pub struct Cli {
    /// Print CherryTree version
    #[arg(short = 'V', long = "version")]
    pub version: bool,

    /// Export to HTML at specified directory path
    #[arg(short = 'x', long = "export_to_html_dir", value_hint = ValueHint::DirPath)]
    pub export_to_html_dir: Option<PathBuf>,

    /// Export to Text at specified directory path
    #[arg(short = 't', long = "export_to_txt_dir", value_hint = ValueHint::DirPath)]
    pub export_to_txt_dir: Option<PathBuf>,

    /// Overwrite if export path already exists
    #[arg(short = 'w', long = "export_overwrite")]
    pub export_overwrite: bool,

    /// Export to a single file (for HTML or TXT)
    #[arg(short = 's', long = "export_single_file")]
    pub export_single_file: bool,

    /// Password to open encrypted document (.ctx/.ctz)
    #[arg(short = 'P', long = "password")]
    pub password: Option<String>,

    /// Node name to select (accepted; ignored by the headless export path)
    #[arg(short = 'n', long = "node")]
    pub node: Option<String>,

    /// Anchor name to scroll to in node (accepted; no headless focus action)
    #[arg(short = 'a', long = "anchor")]
    pub anchor: Option<String>,

    /// Numeric node ID to select (positive integer; focus action reserved)
    #[arg(short = 'i', long = "node-id")]
    pub node_id: Option<String>,

    /// CherryTree document path(s): .ctb / .ctd / .ctx / .ctz / multifile directory
    #[arg(value_hint = ValueHint::FilePath)]
    pub files: Vec<PathBuf>,
}

impl Cli {
    /// 选项冲突与参数校验（spec §5.2 R3/R4/R5/R6，按上游 `on_command_line` 顺序）。
    pub fn validate(&self) -> Result<(), CliFailure> {
        // R3：`--node-id` 与 `--node` 互斥。
        if self.node_id.is_some() && self.node.is_some() {
            return Err(CliFailure::usage(
                "Use either --node or --node-id, not both",
            ));
        }

        // R4：`--node-id` 不能与任一导出目录选项组合。
        if self.node_id.is_some()
            && (self.export_to_txt_dir.is_some() || self.export_to_html_dir.is_some())
        {
            return Err(CliFailure::usage(
                "--node-id cannot be combined with export options",
            ));
        }

        // R6：`--node-id` 值必须为正整数（纯 ASCII 数字、非空、>0）。
        if let Some(raw) = &self.node_id {
            parse_node_id(raw)
                .map_err(|_| CliFailure::usage("--node-id requires a positive numeric node ID"))?;
        }

        // R5：`--node-id` 最多接受一个文档。
        if self.node_id.is_some() && self.files.len() > 1 {
            return Err(CliFailure::usage(
                "--node-id accepts at most one CherryTree document",
            ));
        }

        Ok(())
    }

    /// 是否存在导出动作（TXT 或 HTML 目录选项；PDF 预留未注册，spec §4.1）。
    pub fn has_export_action(&self) -> bool {
        self.export_to_txt_dir.is_some() || self.export_to_html_dir.is_some()
    }
}

/// 正整数解析：纯 ASCII 数字、非空、十进制解析为 `i64`、`> 0`（spec §5.4 R6）。
///
/// 前导/尾随空白、正负号、非数字字符、`0` 以及超出 `i64` 范围均判非法；
/// 解析结果仅供后续聚焦动作使用，v1 导出动作不校验节点是否存在（R15 预留）。
pub fn parse_node_id(raw: &str) -> Result<i64, ()> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(());
    }
    let value = raw.parse::<i64>().map_err(|_| ())?;
    if value > 0 { Ok(value) } else { Err(()) }
}
