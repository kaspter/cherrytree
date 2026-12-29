# verify-T9.3 — 验收记录（W2 自验，待 C1/C2 独立复核）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；`--offline --locked`，
  `CARGO_TARGET_DIR=.../spikes/gpui_linux/target`，`RUSTFLAGS=-L /tmp/ct-ui-lib`，
  `CARGO_BUILD_JOBS=1`，`CARGO_NET_OFFLINE=true`。
- 复核对象：
  - worktree：`/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T9.3`
  - 分支 `agent/T9.3`；基线 `72d8abd1d79797394e661e75d22cfd6cd237bbab`（T9.1 冻结提交）。
  - 提交：本批单个 commit（HEAD 见 `git log -1`；未 push/merge/tag）。
- 任务卡：`docs/rust/plan/tasks/T9.3.md`；实现报告：`docs/rust/reports/T9.3.md`；
  交接：`docs/rust/plan/handoff/T9.3.md`。
- 复核口径：任务卡「写域（严格隔离）」「验收命令」「禁止 / 边界」；规格 `m9-tree-edit.md`
  §2 B9 结论、§4.2 可编辑视图契约。

## 1. 结论

**PASS（自验），附观察项；无阻断项。** 四项门禁 exit 均为 0；ct-editor 253 passed / 0 failed，
ct-ui `editor_edit` 6 passed / 0 failed；fmt 干净；clippy `-D warnings` 无 warning/error。
写域合规：仅 ct-editor 导出/新增、两份测试、本批文档；`ReadonlyPane` 零 diff；无新依赖、
无 `unsafe`、未改 Cargo/lock/status.json/scripts/known-diffs/fixtures。

实体级 GPUI 窗口证据（真实按键、策略拒绝 outcome、剪贴板往返、undo/redo 回放、切节点不串扰）
受限于未启用 gpui-kit `test-support`（禁改 Cargo），本轮未在 headless 构造，登记 T9.5 端到端补齐，
不冒充已验证。

## 2. 写域与合规

`git status --porcelain`（提交前）：

```
 M crates/ct-editor/src/lib.rs
 M crates/ct-editor/src/render/mod.rs
?? crates/ct-editor/src/render/editable.rs
?? crates/ct-editor/tests/editable_pane.rs
?? crates/ct-ui/tests/editor_edit.rs
?? docs/rust/plan/handoff/T9.3.md
?? docs/rust/reports/T9.3.md
?? docs/rust/reports/verify-T9.3.md
```

- 跟踪文件 diff：`lib.rs` 仅追加 `pub use render::editable::{EditablePane, install_editor_keybindings}`
  与 gpui-rich 类型 re-export；`mod.rs` 仅追加 `pub mod editable;`。`render/pane.rs` 无 diff。
- 生产依赖：无新增；`Cargo.toml`/`Cargo.lock` 零改动。
- `unsafe`：生产与测试均 `#![forbid(unsafe_code)]`；未出现 `unsafe` 块。
- 策略门控：全部命令经 `dispatch_command`（用户门控）；未调用
  `dispatch_programmatic_command`；未绕过 `InteractionPolicy`。
- 剪贴板：仅 gpui-rich 内建 Copy/Cut/Paste 与 GPUI 进程内 clipboard；无 `arboard`。

## 3. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-editor --offline --locked` | 0 | 253 passed, 0 failed, 0 ignored（另 1 个 0-passed 空二进制）；11m19s |
| 2 | `cargo test -p ct-ui --test editor_edit --offline --locked` | 0 | 6 passed, 0 failed, 0 ignored；3m52s |
| 3 | `cargo fmt --check -p ct-editor -p ct-ui` | 0 | OK |
| 4 | `cargo clippy -p ct-editor -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error；4m28s |

原始日志：`/tmp/T9.3-gate2.log`（`CT_EDITOR_EXIT=0`、`CT_UI_EDITOR_EDIT_EXIT=0`、
`FMT_EXIT=0`、`CLIPPY_EXIT=0`）。

### 3.1 ct-editor 逐二进制

| 二进制 | passed | failed |
| --- | --- | --- |
| `lib.rs` | 81 | 0 |
| `bridge_roundtrip.rs` | 5 | 0 |
| `char_format_edit.rs` | 21 | 0 |
| `clipboard_edit.rs` | 25 | 0 |
| `codebox_edit.rs` | 4 | 0 |
| `editable_pane.rs` | 6 | 0 |
| `find.rs` | 24 | 0 |
| `list_edit.rs` | 19 | 0 |
| `object_edit.rs` | 6 | 0 |
| `paragraph_edit.rs` | 8 | 0 |
| `render_fixtures.rs` | 5 | 0 |
| `section.rs` | 5 | 0 |
| `table_edit.rs` | 23 | 0 |
| `text_input.rs` | 7 | 0 |
| `txn_history.rs` | 14 | 0 |
| 空二进制 | 0 | 0 |
| **合计** | **253** | **0** |

### 3.2 ct-ui 逐二进制

| 二进制 | passed | failed |
| --- | --- | --- |
| `editor_edit.rs` | 6 | 0 |

## 4. API 与契约核对（静态对照 gpui-rich 0.1.0-pre.3 源码）

- `ViewConfig::with_policy(InteractionPolicy)`、`with_theme(ThemeSource::FollowApp)`、
  `open_external_links` 字段、`ViewConfigPatch::with_policy(ConfigChange::Set(...))`、
  `configure`、`replace_document`、`query(ActiveSearchState)`、`dispatch_command`、
  `read_from_clipboard`、`paste_clipboard_item`、`register_default_keybindings` 均为公开入口。
- `RichCommand::{ToggleMark, ClearFormatting, AdjustFontSize, Undo, Redo, SelectAll,
  CopySelection, Delete, Navigation}`、`MarkKind::{Bold,Italic,Underline,Strikethrough,InlineCode}`、
  `MoveDirection/MoveUnit`、`NavigationCommand::{Find,FindNext,FindPrevious,Replace,ReplaceAll}`、
  `CommandOutcome::{Executed,NoOp,RejectedReadOnly,RejectedByPolicy}`、
  `SearchState{query,options,matches,active}`、`SearchOptions{case_sensitive,regex,visible_only}`
  与实现一致。
- 事件：`RichDocumentEvent::{DocumentMutated, SelectionChanged, LinkActivated}` 订阅路径正确。

## 5. 未复跑 / NOT VERIFIED（不阻断本任务交接）

- ct-ui 既有 16 个测试目标全量回归本轮未复跑（AH 指示仅复跑 `editor_edit`；clippy
  `--all-targets` 已覆盖其编译）。
- 实体级窗口证据：GPUI 实体构造、真实按键、只读策略拒绝 outcome 与文档不变、剪贴板往返、
  undo/redo 回放、`show_node` 切节点事件不串扰——T9.5 端到端脚本补齐。
- 真实 IME（B7）、跨应用系统剪贴板（B2）、拼写(B3)/语法高亮(B4)/文件选择器(B5)/LaTeX(B6)、
  鼠标拖拽/右键/tooltip（KD-ENV-04）未接入，登记候选 known-diffs。
