//! CLI 失败类型与退出码映射（spec `cli.md` §5.1 / §5.5 / §6.1）。
//!
//! - [`CliFailure::Usage`]：选项/参数错误，exit 2（冲突、非法值、不可识别格式、
//!   无可执行动作、未知选项/缺参数由 clap 拒绝后映射为同一出口）。
//! - [`CliFailure::Runtime`]：运行期动作失败，exit 1（加载/解密/落盘失败）。

use std::path::Path;

/// CLI 执行失败。错误消息本身保持上游文案风格；前缀规则见 [`CliFailure::emit`]。
#[derive(Debug, Clone, thiserror::Error)]
pub enum CliFailure {
    /// 选项/参数错误（exit 2）。消息按上游原文直出，不再补 `CherryTree:` 前缀。
    #[error("{message}")]
    Usage { message: String },

    /// 运行期动作失败（exit 1）。输出时补 `CherryTree: ` 前缀。
    #[error("{message}")]
    Runtime { message: String },
}

impl CliFailure {
    /// 构造一个 exit 2 的选项/参数错误。
    pub fn usage(message: impl Into<String>) -> Self {
        Self::Usage {
            message: message.into(),
        }
    }

    /// 构造一个 exit 1 的运行期错误。
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::Runtime {
            message: message.into(),
        }
    }

    /// 格式不可识别（spec §5.5 R12）：exit 2，stderr 带 `CherryTree:` 前缀。
    pub fn unsupported_format(path: &Path) -> Self {
        Self::Usage {
            message: format!(
                "CherryTree: unsupported document format: {}",
                path.display()
            ),
        }
    }

    /// 退出码：Usage → 2，Runtime → 1（spec §5.1）。
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Usage { .. } => 2,
            Self::Runtime { .. } => 1,
        }
    }

    /// 按 §6.1 约定把失败写入 stderr：Usage 原文直出；Runtime 补 `CherryTree: ` 前缀。
    pub fn emit(&self) {
        match self {
            Self::Usage { message } => eprintln!("{message}"),
            Self::Runtime { message } => eprintln!("CherryTree: {message}"),
        }
    }
}
