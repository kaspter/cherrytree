# verify-T10.5 — A0 独立复核记录（单轮聚焦 C/AV）

- 日期：2026-12-30（+08:00）；复核人：A0（独立于 W1 实现）。
- 复核对象：分支 `agent/T10.5` @ `e42df95d93541879994ffb78672af8ae4b1d22f3`（基线 `1fba7f32`，单条英文 commit `feat(ct-ui): add display-free rich_ops command layer for M10 rich editing`）。
- 任务卡：`docs/rust/plan/tasks/T10.5.md`；报告：`docs/rust/reports/T10.5.md`；交接：`docs/rust/plan/handoff/T10.5.md`。

## 1. 结论

**PASS WITH NOTES（0 阻断）→ 允许合并 `reimpl`。** 实际产出为 display-free 命令/意图分类层 + 文本转换纯函数 + 错误/阻塞模型，符合 T10.5 规格；无 placeholder/空 match 冒充；无新依赖；无 `unsafe`/panic；写域严格（仅新增 2 文件 + 2 文档，未改 `lib.rs`/`commands.rs`/`app.rs` 等既有源文件）。

## 2. 写域与规范核对

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 写域 | 通过 | `git diff --name-status reimpl..agent/T10.5`：仅 `A crates/ct-ui/src/rich_ops.rs`、`A crates/ct-ui/tests/rich_ops.rs`、`A docs/rust/plan/handoff/T10.5.md`、`A docs/rust/reports/T10.5.md` |
| 既有文件不改 | 通过 | `lib.rs` 未改；测试经 `#[path = "../src/rich_ops.rs"]` 加载（同 `find_bar` 先例），T10.6 再加 `pub mod rich_ops;` |
| 无 unsafe/panic | 通过 | 文件头 `#![forbid(unsafe_code)]`；全文件无 `unwrap(`/`expect(`/`panic!`/`todo!`/`unimplemented!` |
| 无新依赖 | 通过 | 仅用 `ct_editor::RichCommand` 与既有 `thiserror`；未改 `Cargo.toml`/`Cargo.lock` |
| 无 placeholder/空 match | 通过 | `classify_command_id` 对 59 个已映射 ID 逐一给出明确意图；未知 ID 返回 `Ok(None)`；blocked 11 条返回 `Err(Blocked(dep))`；`handle_table` 参数非法（长度/非数字/溢出/header 非 0/1）返回 `InvalidArgument` |
| 上游语义 | 通过 | 抽查 `out/oracle-src/src/ct/ct_menu_actions.cc`：`table_column_left/right` 为 Move Column Left/Right（178–181）、`table_row_up/down` 为 Move Row Up/Down（198–201）、`repl_tabs_spaces` 为 Replace Tabs with Spaces（313），与映射一致 |
| 文本转换口径 | 通过（附注） | Lower/Upper Unicode；ToggleCase 大写→小写其余→大写非字母保持（对齐 `str::swapcase`）；去尾空格按行去 ` `/`\t`/`\r` 保留行首；TabsToSpaces 固定 `tab_width`；SpacesToTabs 仅折叠行首空格（本层约定、上游无反向命令，已在 report/handoff 写明）；`tab_width=0` 按 1 防除零 |
| 测试 | 通过 | `tests/rich_ops.rs` 31 用例（≥22 要求）；worker 记录：`--test rich_ops` 31 passed，`-p ct-ui` 全量 421 passed（基线 390 + 31，无回退），`fmt --check -p ct-ui` exit 0，`clippy --all-targets -D warnings` exit 0 |
| 单条英文 commit | 通过 | `e42df95d` subject/body 英文；未 push/merge/tag |

## 3. 观察项（非阻断，带入 T10.6/后续）

1. `T10.5` 本轮只完成“决策/映射层”；parity 6.5/6.6/6.11/6.12 的 `implemented` 结论依赖 T10.6 真实接线 `EditablePane` 并端到端取证，当前仍不得在 parity matrix 标为 implemented。
2. `RichIntent::Dispatch(RichCommand)` 本层不构造，为 T10.6 预留；`SpacesToTabs` 无上游菜单命令，仅纯函数提供；`case_down`/`case_up`/`case_tggl` 当前 `commands.rs` 注册表尚未登记，T10.6 需补登记（上游快捷键 Ctrl+W / Ctrl+Shift+W / Ctrl+G）。
3. `delete_column`、`SetLanguage`、`ResizeImage`、`OpenLink`、`ToggleChecklistItem`、`Blockquote`、`InsertSoftBreak`、`SplitBlock`、列表 Indent/Outdent 为预留意图，无已注册命令 ID，待 T10.3 API 与 T10.6 接线。
4. 文件级 `#![allow(dead_code)]` 为 `lib.rs` 尚未导出模块的临时豁免；T10.6 加 `pub mod rich_ops;` 后应移除该豁免复核 clippy。
5. 属性对话框归 M11；B4 语法高亮、B6 LaTeX 编译、B7 IME、B8 Wayland、外链直接派发保持 blocked；Xvfb 鼠标交互限制沿用 KD-ENV-04 NOT VERIFIED。

## 4. 合并

- A0 以 `git merge --no-ff agent/T10.5` 合入 `reimpl`；合并后由 A0 在主仓库复核目标测试（见集成证据提交）。