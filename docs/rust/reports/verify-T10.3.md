# verify-T10.3 — A0 独立复核记录（单轮聚焦 C/AV）

- 日期：2026-12-30（+08:00）；复核人：A0（独立于 W2 实现）。
- 复核对象：分支 `agent/T10.3` @ `469f680a7fa2310035f0ac51e466d7f9b2711d9f`（基线 `1fba7f32`，单条英文 commit `feat(ct-editor): expose M10 rich-content command surface on EditablePane`）。
- 任务卡：`docs/rust/plan/tasks/T10.3.md`；报告：`docs/rust/reports/T10.3.md`；交接：`docs/rust/plan/handoff/T10.3.md`。

## 1. 结论

**PASS WITH NOTES（0 阻断）→ 允许合并 `reimpl`。** `EditablePane` 新增 M10 富内容命令面全部经既有私有 `dispatch_rich` → `RichDocumentView::dispatch_command(CommandSource::User)` 用户门控下发，未绕 `InteractionPolicy`、未调用 `dispatch_programmatic_command`、未伪造 `Executed`；re-export 类型齐全供 ct-ui 不直接依赖 gpui-rich；写域严格、无新依赖、无 `unsafe`/panic。

## 2. 写域与规范核对

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 写域 | 通过 | `git diff --name-status reimpl...agent/T10.3`：`M crates/ct-editor/src/lib.rs`、`M crates/ct-editor/src/render/editable.rs`、`A crates/ct-editor/tests/rich_edit.rs`、`A docs/rust/plan/handoff/T10.3.md`、`A docs/rust/reports/T10.3.md`；未触碰 bridge*/builder/model/style_map/table_grid/pane/M5 引擎/ct-ui/ct-core/Cargo/lock/status/scripts/fixtures |
| 命令覆盖（规格 §6） | 通过 | 表格：`table_insert_command`（纯构造）、`table_insert`/`insert_table`、`table_insert_row`、`table_delete_row`、`table_insert_column`、`table_delete_column`、`table_set_columns(table_id, columns)`、`table_navigate_cell`、`table_merge_cells`、`table_split_cell`、`active_table_context`；代码框：`toggle_code_block`、`set_code_block_language(Option<&str>)`、`copy_code_block`、`activate_code_block_language`；列表/待办：`toggle_list`、`toggle_checklist_item`、`indent`、`outdent`；对象/链接：`resize_inline_image`、`set_link`、`open_link`、`activate_smart_chip`；块/段落：`set_heading`、`set_text_align`、`toggle_blockquote`、`insert_soft_break`、`split_block`、`exit_block`、`insert_horizontal_rule`、`set_inline_style`；只读：`block_count`、`policy` |
| 门控/不绕策略 | 通过 | diff 中所有写命令均调用 `self.dispatch_rich(RichCommand::…, cx)`；`grep` 无 `dispatch_programmatic_command`；测试 `pane_source_never_uses_programmatic_dispatcher` 静态断言 |
| 无 unsafe/panic | 通过 | `grep` 无 `unsafe`/`unwrap(`/`expect(`/`panic!`/`todo!`/`unimplemented!` |
| re-export | 通过 | `lib.rs` 追加 `ActiveTableContext`、`BlockId`、`ColumnSpec`、`ListKind`、`NumberStyle`、`CommandSource`、`GridCommand`、`InlineObjectId`、`InlineStyle`、`LinkTarget`、`TextAlign`（仅追加） |
| 测试 | 通过（附注） | `tests/rich_edit.rs` 16 用例（≥14 要求）；worker 记录四条验收命令均 exit 0：`--test rich_edit` 16 passed；`-p ct-editor` 全量 350 passed / 0 failed；`fmt --check -p ct-editor` exit 0；`clippy --all-targets -D warnings` exit 0 |
| 单条英文 commit | 通过 | `469f680a`；未 push/merge/tag |

## 3. 观察项（非阻断，带入 T10.6/后续）

1. 报告 §3.2 列出的集成二进制计数与“269 集成 passed”逐项相加不吻合；A0 在 T10.2–T10.5 全部合并后的主仓库 clean 状态（flock 内仅清 `ct-editor` 旧产物后）独立重跑 `cargo test -p ct-editor --offline --locked`：**exit 0，316 passed / 0 failed**（lib 81 + 19 个集成目标合计 235：23+5+21+25+4+6+24+19+6+8+5+24+16+5+23+7+14 = 235）；与 M9 基线 253 + T10.2(23) + T10.3(16) + T10.4(24) = 316 一致。T10.3 报告的 350 为共享 target 跨 worktree 串扰所致，已修正以 A0 实测 316 为准。
2. 本轮为 headless 命令映射/策略门控/编译断言；真实窗口的表格格内编辑与 Tab 导航、代码框语言选择器、图片缩放、待办勾选、真实 `Executed/Rejected` 结果由 T10.6 `m10_e2e.sh` 端到端取证；未取证前 parity 7.3/8.4/9.5/10.2/10.3 不得标 implemented。
3. `activate_code_block_language`（`ActivateCodeBlockLanguage { block_id }`）为实际 gpui-rich 变体补充；保留。
4. 鼠标点击/拖拽/右键/tooltip 受 KD-ENV-04 限制记 NOT VERIFIED；属性对话框/右键菜单/查找对话框归 M11；主题/i18n 视觉归 M12；B1–B8 保持 blocked。
5. `set_inline_style` / `set_link` 的完整交互（颜色选择、链接录入框）需 T10.6 提供可见入口与状态提示；无对话框的 M10 范围按规格降级为默认/预设值并如实记录。

## 4. 合并

- A0 以 `git merge --no-ff agent/T10.3` 合入 `reimpl`；合并后 A0 在主仓库复核 ct-editor 测试计数。