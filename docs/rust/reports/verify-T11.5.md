# Verify T11.5 — 对象属性对话框与查找/替换模态对话框（A0 独立复核）

- 复核日期：2026-12-31；被复核提交：`81004150`（`feat(ct-ui): add object property and find/replace modal dialogs`，基线 `017210be`）。
- 结论：**PASS WITH NOTES（0 阻断）**，同意合并 `reimpl`。

## 1. 写域与边界

| 检查 | 结果 |
| --- | --- |
| 改动文件 | 仅 `crates/ct-ui/src/dialogs/{object_dialogs,find_dialogs}.rs`、`crates/ct-ui/tests/{dialogs_object,dialogs_find}.rs`、`docs/rust/{plan/handoff,reports}/T11.5.md`（6 文件 +5083 行）— 全在写域内 |
| Cargo / lock / 新依赖 | 无改动 |
| `unsafe` | 两文件 `#![forbid(unsafe_code)]` |
| 禁写域（`find_dialog.rs`/`find_bar.rs`/`ct-editor/**`/`ct-core/**`/`dialogs/{frame,message,input}`） | 未改 |
| 提交 | 单条英文；worktree 干净；未 push/merge/tag |

## 2. 功能核对

- `object_dialogs.rs`（7 个 `impl Render`）：链接 `LinkProps`、锚点 `AnchorProps`、嵌入文件 `EmbFileProps`、LaTeX `LatexProps`（仅源码编辑，B6 未编译）、图片 `ImageProps`、代码框 `CodeBoxProps`、表格 `TableProps`；各自 `XxxPropsState` + `XxxPropsResult`/`Outcome` + `FieldError` 字段级校验、失败保持打开。
- `find_dialogs.rs`（3 个 `impl Render`）：`FindDialogState`/`FindDialog`（模式/查询/替换/范围/选项/动作 `FindNext|FindPrev|FindAll|Replace|ReplaceAll|ReplaceAgain`/计数/无结果态）、`AllMatchesState`/`AllMatchesDialog`（命中列表 + `Jump(usize)`）、`NoMatchesDialog`；只持缓冲/选项快照/计数投影与动作枚举，匹配与替换仍走既有 `ct-editor` 服务。
- 有真实 GPUI `Render` 视图，非 placeholder。

## 3. 门禁复核（A0 核对 worker 报告与日志）

| 命令 | Worker 实测 | A0 复核 |
| --- | --- | --- |
| `cargo test -p ct-ui --test dialogs_object` | exit 0，40 passed / 0 failed | 报告一致 |
| `cargo test -p ct-ui --test dialogs_find` | exit 0，24 passed / 0 failed | 报告一致 |
| `cargo test -p ct-ui` | exit 0，**534 passed / 0 failed**（470 基线 + 64） | 报告一致 |
| `cargo fmt --check -p ct-ui` | exit 0 | 报告记录无差异 |
| `cargo clippy -p ct-ui --all-targets -- -D warnings` | exit 0（修复 type_complexity/collapsible_if/needless_borrow 等后复跑干净） | 报告一致 |

## 4. 观察项（非阻断，交 T11.7 / Gate）

1. **降级字段清单**（须在 Gate known-diffs 登记）：图片旋转/翻转/裁剪；LaTeX 编译/预览（B6）；嵌入文件打开/导出落盘与外部 opener（B9）；代码框语法高亮引擎（B4）、字号作用到 block、行号槽/括号高亮、文件 IO；表格运行时增删行列与列宽拖拽（由 T11.7 经既有 `EditablePane` API 部分补足）；链接 Node 树挑选器；File/Fold 路径 base64 编解码归 `ct-format` 桥接；查找正则/忽略变音/多词布尔（KD-S1 deferred）。
2. 动作→`FindSession` 映射、`Jump(usize)` 回会话下标、`NoMatchesDialog` 由 `is_no_matches()` 驱动等接线由 T11.7 完成。
3. 真实窗口挂载、焦点/遮罩、1280×800 截图、指针点击 NOT VERIFIED（KD-ENV-04）归 T11.7。
4. `dialogs/mod.rs` 注册与测试 `#[path]` shim 清理由 T11.7 处理。

## 5. 结论

- 阻断项：0。批准合并 `agent/T11.5` → `reimpl`；合并后 T11.7 可开工。
