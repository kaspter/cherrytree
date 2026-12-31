//! T10.5 字符/段落格式与文本转换命令层（display-free）。
//!
//! 本模块是 `ct-ui` 的纯决策/映射层：把 `commands.rs` 已登记的富内容命令 ID
//! 分类为 [`RichIntent`]，并提供文本转换纯函数。不依赖 GPUI `Entity` / `Context`，
//! 不持有编辑器状态；真正的命令执行由 T10.6 经 `EditablePane` 桥接下发。
//!
//! 规格：`docs/rust/spec/m10-rich-edit.md` §4（parity 6.5/6.6/6.11/6.12）、
//! §6（T10.5 契约）。上游取证：`ct_menu_actions.cc`、`ct_actions_edit.cc`。
//!
//! 命令 ID 分类口径：
//! - 已知且可映射 → `Ok(Some(RichAction))`；
//! - 未在本波次范围（撤销/重做/查找替换/树导航等）→ `Ok(None)`；
//! - 已知但被未引入依赖阻塞（B1/B2/B3/B5）→ `Err(RichOpError::Blocked)`；
//! - 已识别但参数非法（缺参/非数字/溢出）→ `Err(RichOpError::InvalidArgument)`。
//!
//! 本模块尚未在 `lib.rs` 导出（T10.6 加 `pub mod rich_ops;`），clippy 会把
//! 面向 T10.6 的预留意图变体判为死代码；这里沿用 `find_bar.rs` 的模块级
//! `dead_code` 豁免，不扣留任何已发布 API。

#![forbid(unsafe_code)]
#![allow(dead_code)]

use ct_editor::RichCommand;

/// 文本转换操作（parity 6.11 大小写、6.12 去尾空格/空格↔Tab）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextTransform {
    /// 全文转为小写（Unicode 小写口径）。
    Lowercase,
    /// 全文转为大写（Unicode 大写口径）。
    Uppercase,
    /// 大小写互换：大写字母转小写，其余（含非字母）转大写。
    ToggleCase,
    /// 去除每一行尾部的空格/制表符/回车。
    TrimTrailingWhitespace,
    /// 行首空格按 tab 宽度折叠为制表符。
    SpacesToTabs,
    /// 制表符按固定 tab 宽度展开为空格（与上游 `repl_tabs_spaces` 口径一致）。
    TabsToSpaces,
}

/// 未显式指定 tab 宽度时的默认值（字符列）。
pub const DEFAULT_TAB_WIDTH: usize = 4;

/// 把 [`TextTransform`] 应用到一段纯文本。纯函数，无副作用。
///
/// 规则口径（与上游 `ct_actions_edit.cc` 对齐）：
/// - 大小写：按 Unicode 逐字符 `to_lowercase` / `to_uppercase`，不限制 ASCII；
///   ToggleCase 与上游 `str::swapcase` 同规则：单字符若为大写则转小写，否则转大写，
///   非字母字符经大小写变换后保持原样。
/// - 去尾空格：按 `\n` 切行，逐行去掉尾部 ` `、`\t`、`\r`，行首与行内空白保留。
/// - TabsToSpaces：每个 `\t` 固定替换为 `tab_width` 个空格（上游固定宽度口径，
///   不按 tab stop 列重算）。
/// - SpacesToTabs：仅折叠行首连续空格；`n = q*tab_width + r` 折叠为 `q` 个 `\t`
///   加 `r` 个空格，行内其余空格与既有 `\t` 保留。
/// - `tab_width` 为 0 时按 1 处理，避免除零；空串原样返回。
pub fn apply_text_transform(input: &str, op: TextTransform, tab_width: usize) -> String {
    let tab_width = tab_width.max(1);
    match op {
        TextTransform::Lowercase => input.chars().flat_map(|c| c.to_lowercase()).collect(),
        TextTransform::Uppercase => input.chars().flat_map(|c| c.to_uppercase()).collect(),
        TextTransform::ToggleCase => {
            let mut out = String::new();
            for c in input.chars() {
                if c.is_uppercase() {
                    out.extend(c.to_lowercase());
                } else {
                    out.extend(c.to_uppercase());
                }
            }
            out
        }
        TextTransform::TrimTrailingWhitespace => input
            .split('\n')
            .map(|line| line.trim_end_matches([' ', '\t', '\r']))
            .collect::<Vec<_>>()
            .join("\n"),
        TextTransform::TabsToSpaces => input
            .chars()
            .map(|ch| match ch {
                '\t' => " ".repeat(tab_width),
                other => other.to_string(),
            })
            .collect(),
        TextTransform::SpacesToTabs => input
            .split('\n')
            .map(|line| collapse_leading_spaces(line, tab_width))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// 折叠单行行首空格为 tab；行首既有 `\t` 与行内内容原样保留。
fn collapse_leading_spaces(line: &str, tab_width: usize) -> String {
    let leading = line.chars().take_while(|ch| *ch == ' ').count();
    if leading == 0 {
        return line.to_string();
    }
    let leading_bytes: usize = line.chars().take(leading).map(|c| c.len_utf8()).sum();
    let tabs = leading / tab_width;
    let remainder = leading % tab_width;
    let mut out = String::new();
    out.push_str(&"\t".repeat(tabs));
    out.push_str(&" ".repeat(remainder));
    out.push_str(&line[leading_bytes..]);
    out
}

/// 富内容命令分类失败模型；不 panic，所有错误经返回值传递。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RichOpError {
    /// 命令 ID 已知但本波次无法映射/执行。
    #[error("unsupported rich-content command `{0}`")]
    Unsupported(String),
    /// 已识别命令但参数非法（缺参、非数字、溢出、方向不明）。
    #[error("invalid argument for `{command}`: {reason}")]
    InvalidArgument { command: String, reason: String },
    /// 光标/选区下没有可作用的目标元素。
    #[error("no target element under cursor or selection")]
    MissingTarget,
    /// 命令被未引入依赖阻塞（见 [`describe_blocked`]）。
    #[error("blocked: {0}")]
    Blocked(String),
}

/// 字符格式动作（parity 6.5：粗/斜/下划线/删除线/等宽/上下标/字号/前后景色/清除/链接）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharFormatAction {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    /// 等宽（行内代码风格）。
    Monospace,
    Subscript,
    Superscript,
    /// 小字号。
    Small,
    TextColorFg,
    TextColorBg,
    /// 清除选区全部格式。
    ClearFormatting,
    /// 复制光标处格式（读状态，T10.6 接 `CharFormatService`）。
    CloneFormat,
    /// 重复上一次格式操作。
    RepeatFormat,
}

/// 段落对齐方式（对齐上游 `TextAlign` 四态）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParagraphAlign {
    Left,
    Center,
    Right,
    Justify,
}

/// 段落格式动作（parity 6.6：对齐/标题/缩进/软换行/换行合并/分隔线）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParagraphAction {
    /// 标题级别；`None` 表示回到正文。
    Heading(Option<u8>),
    Align(ParagraphAlign),
    Indent,
    Outdent,
    Blockquote,
    InsertSoftBreak,
    /// 拆分当前块（换行合并的反向操作）。
    SplitBlock,
    HorizontalRule,
}

/// 列表/待办动作（parity 10.1/10.2/10.3）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListAction {
    Bullet,
    Ordered,
    Checklist,
    Indent,
    Outdent,
}

/// 行/列方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowColDirection {
    Up,
    Down,
    Left,
    Right,
}

/// 表格动作（parity 7.2：行列增删/移动/重复/删表）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableAction {
    InsertTable {
        rows: usize,
        cols: usize,
        with_header: bool,
    },
    InsertRow {
        after: bool,
    },
    DeleteRow,
    InsertColumn {
        after: bool,
    },
    DeleteColumn,
    MoveRow {
        direction: RowColDirection,
    },
    MoveColumn {
        direction: RowColDirection,
    },
    DeleteTable,
    DuplicateRow,
}

/// 代码框动作（parity 8.4：插入/属性/删除/保留内容删除/语言）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeboxAction {
    Insert,
    ChangeProperties,
    Delete,
    DeleteKeepingText,
    SetLanguage,
}

/// 对象/链接动作（parity 9.1–9.5：图片/LaTeX/嵌入文件/链接/锚点/目录/时间戳/特殊字符）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectAction {
    InsertImage,
    InsertLatex,
    InsertEmbFile,
    InsertLink,
    InsertAnchor,
    InsertToc,
    InsertTimestamp,
    InsertSpecialChar,
    ResizeImage,
    OpenLink,
    ToggleChecklistItem,
}

/// 分类后的意图；T10.6 据此在 `EditablePane` 上选择对应桥接命令。
///
/// 注意：`Dispatch(RichCommand)` 携带的 `RichCommand` 仅实现 `PartialEq`
/// （含浮点字段），故本枚举只推导 `PartialEq`，不推导 `Eq`。
#[derive(Clone, Debug, PartialEq)]
pub enum RichIntent {
    Char(CharFormatAction),
    Paragraph(ParagraphAction),
    List(ListAction),
    Table(TableAction),
    Codebox(CodeboxAction),
    Object(ObjectAction),
    TextTransform(TextTransform),
    /// 上下文无关的现成 `ct_editor::RichCommand` 载体；本层不构造，
    /// 由 T10.6 结合选区/块定位填充后下发 `dispatch_command`。
    Dispatch(RichCommand),
}

/// 动作大类，供菜单灵敏度/状态栏提示分组使用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RichCategory {
    Char,
    Paragraph,
    List,
    Table,
    Codebox,
    Object,
    TextTransform,
}

/// 一条已分类的富内容命令。
#[derive(Clone, Debug, PartialEq)]
pub struct RichAction {
    /// 上游命令 ID（与 `commands.rs` 注册表一致）。
    pub source_id: String,
    pub intent: RichIntent,
}

impl RichAction {
    /// 返回意图所属大类。
    pub fn category(&self) -> RichCategory {
        match self.intent {
            RichIntent::Char(_) => RichCategory::Char,
            RichIntent::Paragraph(_) => RichCategory::Paragraph,
            RichIntent::List(_) => RichCategory::List,
            RichIntent::Table(_) => RichCategory::Table,
            RichIntent::Codebox(_) => RichCategory::Codebox,
            RichIntent::Object(_) => RichCategory::Object,
            RichIntent::TextTransform(_) => RichCategory::TextTransform,
            RichIntent::Dispatch(_) => RichCategory::Object,
        }
    }
}

/// 阻塞依赖键 → 人类可读原因。键同时接受 B 编号与小写别名。
///
/// 阻塞清单沿用 `m10-rich-edit.md` §3：B1 终端、B2 `arboard` 系统剪贴板、
/// B3 拼写检查、B4 语法高亮、B5 文件选择器、B6 LaTeX 编译、B7 真实 IME、
/// B8 Wayland、外链直接派发待审批。
pub fn describe_blocked(dependency: &str) -> &'static str {
    match dependency {
        "B1" | "terminal" => {
            "terminal (B1): no VTE/terminal host in M10; code execution stays blocked"
        }
        "B2" | "clipboard" => {
            "system clipboard (B2): arboard not introduced; in-process rich clipboard only"
        }
        "B3" | "spellcheck" => {
            "spellcheck (B3): gspell/libspelling not wired; dictionary unavailable"
        }
        "B4" | "syntax-highlight" => "syntax highlighting (B4): syntect/two-face not introduced",
        "B5" | "file-dialog" => "file dialog (B5): rfd file picker not introduced",
        "B6" | "latex-compile" => "LaTeX compilation (B6): external latex/dvipng/typst unavailable",
        "B7" | "ime" => "real IME (B7): composing-input pipeline not wired",
        "B8" | "wayland" => "Wayland (B8): input/tooltip path unverified on this platform",
        "open-url" => "external URL open: direct spawn pending AH approval",
        _ => "unknown blocked dependency",
    }
}

/// 被阻塞的命令 ID → 依赖键。
const BLOCKED: &[(&str, &str)] = &[
    ("cut_plain", "B2"),
    ("copy_plain", "B2"),
    ("paste_plain", "B2"),
    ("cut_row", "B2"),
    ("copy_row", "B2"),
    ("table_cut", "B2"),
    ("table_copy", "B2"),
    ("exec_code_all", "B1"),
    ("exec_code_los", "B1"),
    ("spellcheck_toggle", "B3"),
    ("table_export", "B5"),
];

/// 本层识别的全部上游命令 ID（含尚未注册进 `commands.rs` 的 `case_*` 三个）。
/// 供测试与 T10.6 接线核对；顺序与上游菜单分组一致。
pub fn known_command_ids() -> &'static [&'static str] {
    &[
        // 字符格式
        "fmt_bold",
        "fmt_italic",
        "fmt_underline",
        "fmt_strikethrough",
        "fmt_monospace",
        "fmt_subscript",
        "fmt_superscript",
        "fmt_small",
        "fmt_color_fg",
        "fmt_color_bg",
        "fmt_rm",
        "fmt_clone",
        "fmt_latest",
        // 段落格式
        "fmt_h1",
        "fmt_h2",
        "fmt_h3",
        "fmt_h4",
        "fmt_h5",
        "fmt_h6",
        "fmt_justify_left",
        "fmt_justify_center",
        "fmt_justify_right",
        "fmt_justify_fill",
        "fmt_indent",
        "fmt_unindent",
        // 列表/待办
        "handle_bull_list",
        "handle_num_list",
        "handle_todo_list",
        // 表格
        "handle_table",
        "table_row_add",
        "table_row_delete",
        "table_column_add",
        "table_column_left",
        "table_column_right",
        "table_row_up",
        "table_row_down",
        "table_delete",
        "del_row",
        "dup_row",
        "mv_up_row",
        "mv_down_row",
        // 代码框
        "handle_codebox",
        "codebox_change_properties",
        "codebox_delete",
        "codebox_delete_keeping_text",
        // 对象/插入
        "handle_image",
        "handle_latex",
        "handle_embfile",
        "handle_link",
        "handle_anchor",
        "insert_toc",
        "insert_timestamp",
        "insert_special_char",
        "insert_horiz_rule",
        // 文本转换
        "strip_trail_spaces",
        "repl_tabs_spaces",
        "case_down",
        "case_up",
        "case_tggl",
    ]
}

/// 解析表格插入参数。约定格式 `rows:cols` 或 `rows,cols`，可选第三段
/// `with_header`（`1`/`0`）；缺省为 `2:2` 带表头。
fn parse_table_arg(arg: Option<&str>) -> Result<(usize, usize, bool), RichOpError> {
    let Some(raw) = arg.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok((2, 2, true));
    };
    let parts: Vec<&str> = raw.split([':', ',']).collect();
    if parts.len() < 2 || parts.len() > 3 {
        return Err(RichOpError::InvalidArgument {
            command: "handle_table".to_string(),
            reason: format!("expected rows:cols[:header], got `{raw}`"),
        });
    }
    let rows = parse_usize(parts[0], "rows")?;
    let cols = parse_usize(parts[1], "cols")?;
    let with_header = match parts.get(2) {
        None => true,
        Some(&"1") => true,
        Some(&"0") => false,
        Some(other) => {
            return Err(RichOpError::InvalidArgument {
                command: "handle_table".to_string(),
                reason: format!("header flag must be 1/0, got `{other}`"),
            });
        }
    };
    Ok((rows, cols, with_header))
}

/// 解析非负整数；空串/非数字/溢出统一归为 `InvalidArgument`。
fn parse_usize(token: &str, field: &str) -> Result<usize, RichOpError> {
    token
        .trim()
        .parse::<usize>()
        .map_err(|_| RichOpError::InvalidArgument {
            command: "handle_table".to_string(),
            reason: format!("`{field}` must be a non-negative integer, got `{token}`"),
        })
}

/// 把命令 ID 分类为 [`RichAction`]。
///
/// 返回 `Ok(None)` 表示该 ID 不属于本层富内容范围（交既有查找/树/导航接线）；
/// 返回 `Err(Blocked)` 表示被未引入依赖阻塞；返回 `Err(InvalidArgument)` 表示
/// 已识别命令但参数解析失败。
pub fn classify_command_id(id: &str, arg: Option<&str>) -> Result<Option<RichAction>, RichOpError> {
    if let Some((_, dep)) = BLOCKED.iter().find(|(key, _)| *key == id) {
        return Err(RichOpError::Blocked((*dep).to_string()));
    }

    let intent = match id {
        // ---- 字符格式 ----
        "fmt_bold" => RichIntent::Char(CharFormatAction::Bold),
        "fmt_italic" => RichIntent::Char(CharFormatAction::Italic),
        "fmt_underline" => RichIntent::Char(CharFormatAction::Underline),
        "fmt_strikethrough" => RichIntent::Char(CharFormatAction::Strikethrough),
        "fmt_monospace" => RichIntent::Char(CharFormatAction::Monospace),
        "fmt_subscript" => RichIntent::Char(CharFormatAction::Subscript),
        "fmt_superscript" => RichIntent::Char(CharFormatAction::Superscript),
        "fmt_small" => RichIntent::Char(CharFormatAction::Small),
        "fmt_color_fg" => RichIntent::Char(CharFormatAction::TextColorFg),
        "fmt_color_bg" => RichIntent::Char(CharFormatAction::TextColorBg),
        "fmt_rm" => RichIntent::Char(CharFormatAction::ClearFormatting),
        "fmt_clone" => RichIntent::Char(CharFormatAction::CloneFormat),
        "fmt_latest" => RichIntent::Char(CharFormatAction::RepeatFormat),

        // ---- 段落格式 ----
        "fmt_h1" => RichIntent::Paragraph(ParagraphAction::Heading(Some(1))),
        "fmt_h2" => RichIntent::Paragraph(ParagraphAction::Heading(Some(2))),
        "fmt_h3" => RichIntent::Paragraph(ParagraphAction::Heading(Some(3))),
        "fmt_h4" => RichIntent::Paragraph(ParagraphAction::Heading(Some(4))),
        "fmt_h5" => RichIntent::Paragraph(ParagraphAction::Heading(Some(5))),
        "fmt_h6" => RichIntent::Paragraph(ParagraphAction::Heading(Some(6))),
        "fmt_justify_left" => RichIntent::Paragraph(ParagraphAction::Align(ParagraphAlign::Left)),
        "fmt_justify_center" => {
            RichIntent::Paragraph(ParagraphAction::Align(ParagraphAlign::Center))
        }
        "fmt_justify_right" => RichIntent::Paragraph(ParagraphAction::Align(ParagraphAlign::Right)),
        "fmt_justify_fill" => {
            RichIntent::Paragraph(ParagraphAction::Align(ParagraphAlign::Justify))
        }
        "fmt_indent" => RichIntent::Paragraph(ParagraphAction::Indent),
        "fmt_unindent" => RichIntent::Paragraph(ParagraphAction::Outdent),

        // ---- 列表/待办 ----
        "handle_bull_list" => RichIntent::List(ListAction::Bullet),
        "handle_num_list" => RichIntent::List(ListAction::Ordered),
        "handle_todo_list" => RichIntent::List(ListAction::Checklist),

        // ---- 表格 ----
        "handle_table" => {
            let (rows, cols, with_header) = parse_table_arg(arg)?;
            RichIntent::Table(TableAction::InsertTable {
                rows,
                cols,
                with_header,
            })
        }
        "table_row_add" => RichIntent::Table(TableAction::InsertRow { after: true }),
        "table_row_delete" => RichIntent::Table(TableAction::DeleteRow),
        "table_column_add" => RichIntent::Table(TableAction::InsertColumn { after: true }),
        "table_column_left" => RichIntent::Table(TableAction::MoveColumn {
            direction: RowColDirection::Left,
        }),
        "table_column_right" => RichIntent::Table(TableAction::MoveColumn {
            direction: RowColDirection::Right,
        }),
        "table_row_up" => RichIntent::Table(TableAction::MoveRow {
            direction: RowColDirection::Up,
        }),
        "table_row_down" => RichIntent::Table(TableAction::MoveRow {
            direction: RowColDirection::Down,
        }),
        "table_delete" => RichIntent::Table(TableAction::DeleteTable),
        "del_row" => RichIntent::Table(TableAction::DeleteRow),
        "dup_row" => RichIntent::Table(TableAction::DuplicateRow),
        "mv_up_row" => RichIntent::Table(TableAction::MoveRow {
            direction: RowColDirection::Up,
        }),
        "mv_down_row" => RichIntent::Table(TableAction::MoveRow {
            direction: RowColDirection::Down,
        }),

        // ---- 代码框 ----
        "handle_codebox" => RichIntent::Codebox(CodeboxAction::Insert),
        "codebox_change_properties" => RichIntent::Codebox(CodeboxAction::ChangeProperties),
        "codebox_delete" => RichIntent::Codebox(CodeboxAction::Delete),
        "codebox_delete_keeping_text" => RichIntent::Codebox(CodeboxAction::DeleteKeepingText),

        // ---- 对象/插入 ----
        "handle_image" => RichIntent::Object(ObjectAction::InsertImage),
        "handle_latex" => RichIntent::Object(ObjectAction::InsertLatex),
        "handle_embfile" => RichIntent::Object(ObjectAction::InsertEmbFile),
        "handle_link" => RichIntent::Object(ObjectAction::InsertLink),
        "handle_anchor" => RichIntent::Object(ObjectAction::InsertAnchor),
        "insert_toc" => RichIntent::Object(ObjectAction::InsertToc),
        "insert_timestamp" => RichIntent::Object(ObjectAction::InsertTimestamp),
        "insert_special_char" => RichIntent::Object(ObjectAction::InsertSpecialChar),
        "insert_horiz_rule" => RichIntent::Paragraph(ParagraphAction::HorizontalRule),

        // ---- 文本转换 ----
        "strip_trail_spaces" => RichIntent::TextTransform(TextTransform::TrimTrailingWhitespace),
        "repl_tabs_spaces" => RichIntent::TextTransform(TextTransform::TabsToSpaces),
        "case_down" => RichIntent::TextTransform(TextTransform::Lowercase),
        "case_up" => RichIntent::TextTransform(TextTransform::Uppercase),
        "case_tggl" => RichIntent::TextTransform(TextTransform::ToggleCase),

        // 撤销/重做/查找替换/树导航/终端面板等不在本层范围。
        _ => return Ok(None),
    };

    Ok(Some(RichAction {
        source_id: id.to_string(),
        intent,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanity_known_ids_are_unique() {
        let ids = known_command_ids();
        let mut seen: Vec<&str> = Vec::new();
        for id in ids {
            assert!(!seen.contains(id), "duplicate id {id}");
            seen.push(id);
        }
    }
}
