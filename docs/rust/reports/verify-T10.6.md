# verify-T10.6 — A0 独立复核记录（单轮聚焦 C/AV）

- 日期：2026-12-31（+08:00）；复核人：A0（独立于 T10.6 实现）。
- 复核对象：分支 `agent/T10.6` @ `e146223b`（`fa3aed28` 功能提交 + `e146223b` 修复/定稿提交；基线 `a358a238`，合并 reimpl `ab3406eb` 后本地 merge `54fffdff`）。
- 任务卡：`docs/rust/plan/tasks/T10.6.md`；报告：`docs/rust/reports/T10.6.md`；交接：`docs/rust/plan/handoff/T10.6.md`。

## 1. 结论

**PASS WITH NOTES（0 阻断）→ 允许合并 `reimpl`。** 真实 GPUI 主窗「插表 → 增行 → 增列 → 保存 → 重开」端到端闭环成立；A0 在 `e146223b` 源码态实跑全套门禁通过。写域严格（仅 `ct-ui` 8 文件 + 2 份文档），无 `unsafe`、无新三方依赖、无 placeholder/空 match、无 `dbg!/println!`。

## 2. 写域与规范核对

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 写域 | 通过 | `git diff --stat reimpl...agent/T10.6`：`crates/ct-ui/{src/{app.rs,commands.rs,doc_session.rs,keys.rs,lib.rs,wiring.rs},tests/{menu_bar.rs,rich_ops_wiring.rs},scripts/m10_e2e.sh}` + `docs/rust/{reports/T10.6.md,plan/handoff/T10.6.md}`，共 11 文件；未改 `ct-editor/**`/`ct-core/**`/`ct-search/**`/`ct-storage/**`/`ct-ui/src/rich_ops.rs`/Cargo.toml/Cargo.lock/`status.json`/`scripts/**`/fixtures |
| 无 unsafe | 通过 | `grep` 新增行仅 `#![forbid(unsafe_code)]` 断言与文档文字；`scripts/check.sh` unsafe 守卫 OK |
| 无 panic 路径 | 通过 | 生产代码新增行无 `unwrap/expect/panic!/unreachable!`；全部位于 `#[cfg(test)]` 用例与测试文件 |
| 无 placeholder | 通过 | 新增行无 `todo!/unimplemented!/dbg!/println!/eprintln!`；无临时 DIAG 残留（探针日志已还原） |
| 无新依赖 | 通过 | Cargo.toml/Cargo.lock 零改动；持久化断言直接使用 ct-ui 常规依赖 `ct-storage`（`crates/ct-ui/Cargo.toml:20`） |
| 提交规范 | 通过 | 两条英文 commit：`fa3aed28 feat(ct-ui): wire M10 rich-content commands into the shell app`、`e146223b fix(ct-ui): normalize punctuation keys and refresh the command palette`；未 push/merge/tag |
| 上游语义 | 通过 | `table_column_add` 无加速键（`commands.rs:529` binding None）；`ctrl+shift+b` 属 `table_column_left`；Add Column 经命令面板派发与上游一致 |

## 3. A0 复核要点（独立复跑 + 根因确认）

1. **共享别名写回**：`DocSession::resolve_holder` 沿 `shared_master_id` 链解引用（64 跳防环），`selected_editable`/`node_content`/`write_back_content` 统一落 master；闭环回归以 `ct_storage::ctd::{save_ctd,load_ctd}` 断言 master 持新块、别名仍持 `master_id`。A0 探针 `/tmp/ct-t10-probe-b/app.log` 复核 `selected=NodeId(10) holder=NodeId(5) anchors=5`。
2. **插入光标**：`m10_e2e.sh` 在 `shift+alt+h` 前发 `ctrl+Home`（gpui-rich 默认 `MoveDocStart`），避免 cell 内嵌套 Grid（`rich_to_core` 仅顶层 Grid 投影）。
3. **计数口径**：ctd writer 每表一行；e2e 改 `count_doc`（`grep -o | wc -l`）。A0 实测 fixture `grep -c`=6 vs 出现 6；保存后 `p4.ctd` `grep -c '<row>'`=3（表数）vs 出现 9——口径修正必要且正确。
4. **标点键归一化**：`keys.rs::normalize_key_name` 映射 31 个可打印标点（`,` `.` `<` `>` `/` `?` `;` `:` `'` `"` `[` `{` `]` `}` `\` `|` `` ` `` `~` `-` `_` `=` `+` `(` `)` `!` `@` `#` `$` `%` `^` `&` `*`），`parse`/`from_parts` 共用；`display()` 保持 `Ctrl+,`。registry 标点加速键仅 `comma`/`greater`/`less` 三条，映射覆盖完整。
5. **命令面板**：`dispatch_ready("command_palette")` 打开时用当前 `self.router.clone()` 重设可用性并 `reset`，`focus_handle.focus(window, cx)` 接管焦点；`set_on_close` 归还焦点（`apply_focus_target`）。A0 探针 `/tmp/ct-probe-c/43-after-col.png`：面板关闭、顶部 3×3 新表、状态栏 `Saved`。
6. **新顶层表渲染核对**：A0 实看重采三帧——`T10.2-table-edit-1280x800-zh.png` 新 2×2 空表位于 `anchored widgets:` 之前，为顶层 sibling 而非 cell 内嵌套。

## 4. A0 独立门禁复跑（worktree `agent/T10.6` @ `e146223b`）

| # | 命令 | 退出码 | 结果 / 日志 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --offline --locked` | 0 | **438 passed / 0 failed / 0 ignored**（25 个 test result 行；437 基线 + `keys` 单测 1）；`/tmp/T10.6-final-ui6.log` |
| 2 | `cargo fmt --check -p ct-ui` | 0 | 无格式差异（`cargo fmt -p ct-ui` 修正后复检） |
| 3 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | 0 warning / 0 error（2m40s）；`/tmp/T10.6-fmt-clippy3.log` |
| 4 | `CT_UI_SMOKE_SECONDS=3 bash crates/ct-ui/scripts/smoke.sh` | 0 | `process alive after 3s: OK`（构建 16.04s），无残留进程；`/tmp/T10.6-final-smoke2.log` |
| 5 | `bash crates/ct-ui/scripts/m10_e2e.sh` | 0 | `E2E_EXIT=0`，40 条 `[step]` PASS；table-insert `tables 2→3 rows 6→8 cells 12→16`、table-add-row `rows→9 cells 18`、table-add-column `cells→21 rows 9`、reopen-table-persist `3/9/21`；`/tmp/T10.6-final-e2e4.log` |
| 6 | `sha256sum -c out/ui-baseline/rustct/manifest.sha256` | 0 | 18/18 OK（M8/M9 15 条保留 + T10 3 条：`32540ebc…` / `f54419b4…` / `75c9d917…`） |
| 7 | `bash scripts/check.sh` | 0 | `CHECK_EXIT=0`；依赖/unsafe 守卫 OK、fmt OK、clippy workspace `-D warnings` 0 error（2m37s）；workspace **1279 passed / 0 failed / 0 ignored**（81 个 test result 行）；`/tmp/T10.6-check-final2.log` |
| 8 | `cargo test -p ct-editor`（未改该 crate） | — | 沿用合并后复测 321 passed（316 基线 + T10.2b 5 条桥用例，`/tmp/T10.6-postmerge-editor.log`） |

## 5. 观察项（非阻断）

1. `rich_ops.rs` 仍保留 T10.5 的文件级 `#![allow(dead_code)]`（T10.5 复核观察 4 未移除）；`lib.rs` 已导出 `pub mod rich_ops;`，但预留 M11 变体未构造，`-D warnings` 下保留豁免，T10.6 未放宽门禁，交 M11 接完预留意图后复核是否可删。
2. 文本转换作用于整节点而非选区（选区→核心偏移访问器缺 API）；已在候选 known-diffs 登记。
3. 嵌套表不落盘（光标在 cell 内插表）；非验收路径；登记 known-diff，M11 处理或保持已知差异。
4. 共享节点「渲染 master、写回 master」已自洽；原版只读语义如需区分由 AH 决策，不阻断。
5. `m10_e2e.sh` 中 `reopen-table-persist` 断言具体计数 3/9/21，属顺序耦合断言（同脚本内顺序固定）；若后续脚本步骤变动需同步更新，属脚本维护项。

## 6. 合并

- A0 以 `git merge --no-ff agent/T10.6` 合入 `reimpl`；合并后 `status.json` T10.6 置 done、`last_check.exit=0`、verify 指向本文件；M10 Gate 记录见 `docs/rust/reports/gate-M10.md`。
