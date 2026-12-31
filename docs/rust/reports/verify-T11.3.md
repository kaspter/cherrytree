# Verify T11.3 — 首选项对话框（A0 独立复核）

- 复核日期：2026-12-31；被复核提交：`4793a461`（`feat(m11): add preferences dialog with 12-page state machine and views`，基线 `017210be`）。
- 结论：**PASS WITH NOTES（0 阻断）**，同意合并 `reimpl`。

## 1. 写域与边界

| 检查 | 结果 |
| --- | --- |
| 改动文件 | 仅 `crates/ct-ui/src/dialogs/prefs.rs`、`crates/ct-ui/tests/dialogs_prefs.rs`、`docs/rust/{plan/handoff,reports}/T11.3.md`（4 文件 +1726 行）— 全在写域内 |
| Cargo / lock / 新依赖 | 无改动 |
| `unsafe` | 仅注释提及，无代码 `unsafe` |
| 前置模块 `dialogs/{frame,message,input}.rs`、`prefs/**` | 未改（`prefs` 公开面满足，前置补丁 0 项） |
| 提交 | 单条英文；worktree 干净；未 push/merge/tag |

## 2. 功能核对

- `prefs.rs`（1224 行）：`PrefsDialogState`/`PrefTransferState` + `PrefsOutcome`/`PrefTransferOutcome` + `PrefsDialog`/`PrefTransferView`（2 个 `impl Render`）。
- 12 页标签直接取自 `prefs::PAGES`；Bool→勾选、Enum→选项行，其余类型当前为只读摘要行（`edit_raw` 文本解析路径已备但未挂控件）；写入经 `PrefController::set` 校验；Apply/OK 提交、Cancel 丢弃；`RestartFlags` → `build_restart_prompt()` 产出 `MessageState::question`；特殊字符页选择器增删去重；导入/导出两阶段（路径校验 + 覆盖确认）；无文件系统访问（留 T11.7）。
- 有真实 GPUI `Render` 视图，非 placeholder。

## 3. 门禁复核（A0 核对 worker 报告与日志）

| 命令 | Worker 实测 | A0 复核 |
| --- | --- | --- |
| `cargo test -p ct-ui --test dialogs_prefs` | exit 0，14 passed / 0 failed | 报告一致（测试二进制 0.01s） |
| `cargo test -p ct-ui` | exit 0，**484 passed / 0 failed**（470 基线 + 14） | 计数吻合 |
| `cargo fmt --check -p ct-ui` | exit 0 | 报告记录无 diff |
| `cargo clippy -p ct-ui --all-targets -- -D warnings` | exit 0（2m09s，无 warning） | 报告一致 |

## 4. 观察项（非阻断，交 T11.7 / Gate）

1. **KD-PREF-01**：非 Bool/Enum 类型配置项为只读摘要行，尚无逐字段可编辑控件（Int/Double/String/Color 等），需在 Gate 登记；若 T11.7 有余力可把 `edit_raw` 接入 `TextEntryState`，否则如实记非阻断差异。
2. **KD-PREF-02**：导入/导出覆盖确认无本地存在性预判（文件系统接线的 T11.7 需补或登记）。
3. 数据流程口径：`PrefsOutcome::Applied { config, restart_flags }` 需 T11.7 落盘 + 当前窗口即时生效 + 重启确认框；`Import/Export { path }` 文件读写由 T11.7 执行。
4. 真实窗口挂载、焦点、1280×800 截图归 T11.7。

## 5. 结论

- 阻断项：0。批准合并 `agent/T11.3` → `reimpl`。
