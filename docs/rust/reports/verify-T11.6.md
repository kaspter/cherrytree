# Verify T11.6 — 导入导出/打印/备份与内置路径选择对话框（A0 独立复核）

- 复核日期：2026-12-31；被复核提交：`ff083730`（`feat(ct-ui): add IO dialogs and built-in path picker for T11.6`，基线 `017210be`）。
- 结论：**PASS WITH NOTES（0 阻断）**，同意合并 `reimpl`。

## 1. 写域与边界

| 检查 | 结果 |
| --- | --- |
| 改动文件 | 仅 `crates/ct-ui/src/dialogs/io_dialogs.rs`、`crates/ct-ui/tests/dialogs_io.rs`、`docs/rust/{plan/handoff,reports}/T11.6.md`（4 文件 +3214 行）— 全在写域内 |
| Cargo / lock / 新依赖 | 无改动；未引入 `rfd`/`open`（源码注释明确 B5 阻塞替代） |
| `unsafe` | 无代码 `unsafe` |
| 禁写域（`import_export.rs`/`ct-import`/`ct-export`/`ct-storage`/`dialogs/{frame,message,input}`） | 未改 |
| 提交 | 单条英文；worktree 干净；未 push/merge/tag |

## 2. 功能核对

- `io_dialogs.rs`（5 个 `impl Render`）：`PathPickerDialog`、`ImportDialog`、`ExportDialog`、`PrintPageSetupDialog`、`BackupDialog`，均为真实 GPUI 视图；视图内标注 “Built-in path input — not a native file chooser (B5 rfd blocked)”。
- PathPicker：`OpenFile/OpenFolder/SaveFile`、`std::fs::read_dir` 导航、过滤模式、覆盖两步确认、上次目录记忆、IO 失败以字段错误呈现（不 panic）。
- Import：12 importer（不含 Auto）、父节点 Root/SelectedNode、源路径、6 项编码（默认 auto）、覆盖确认、`to_import_request` → `ImportRequest`。
- Export：Txt/Html/Pdf × 3 作用域 × 目标目录 × 单文件/节点名/逐页/覆盖，`to_export_request` → `ExportRequest`。
- Print：纸型 A4/A5/Letter、方向、边距 0–100mm、缩放 10–200 校验 → `PrintSetup`；真实打印机 P16.3 保持 blocked。
- Backup：`BackupNow`/`Restore`（两步覆盖确认）/`Close`，策略随结果透传。

## 3. 门禁复核（A0 核对 worker 报告与日志）

| 命令 | Worker 实测 | A0 复核 |
| --- | --- | --- |
| `cargo test -p ct-ui --test dialogs_io` | exit 0，35 passed / 0 failed（98m56s，多为排队） | 报告一致；编译 `Finished test profile ... 3m 07s` |
| `cargo test -p ct-ui` | exit 0，**505 passed / 0 failed**（470 基线 + 35） | `/tmp/t116-full-test2.log` 合计 505 passed / 0 failed，无 FAILED，`Finished 44.04s` |
| `cargo fmt --check -p ct-ui` | exit 0 | 报告记录无差异 |
| `cargo clippy -p ct-ui --all-targets -- -D warnings` | exit 0（`Finished` 3m39s） | `/tmp/t116-clippy.log` `Finished dev profile ... 3m 39s` |

## 4. 观察项（非阻断，交 T11.7 / Gate）

1. **KD-M11-PRINT-01**：`ct-export/src/pdf.rs` 的 `PdfExportOptions` 尚无纸型/边距/方向字段（仅 roots/include_subnodes/include_node_name/new_node_page/overwrite/basename），`PrintSetup` 只能在 UI 层收集与校验，未能真正作用于 PDF 导出——16.2 仅部分实现（对话框+校验），页面参数落 PDF 需后续给 `ct-export` 补字段；须在 Gate known-diffs 如实登记，不得宣称 16.2 完全 implemented。
2. **KD-M11-ENC-01**：`ct-import` 无编码探测结果字段（UTF-8 only），导入对话框编码选择保留但自动探测展示降级（15.5 部分）。
3. **KD-M11-PARENT-01**：导入父节点仅 Root/SelectedNode，任意父节点树选择推迟；内置路径输入无拖拽/侧边栏/多过滤器（RESTRICTED）。
4. **KD-M11-BACKUP-01**：备份“策略”仅随结果透传，`ct-storage` 备份规则参数化程度以 T11.7 接线实测为准，缺口登记。
5. 真实窗口挂载、焦点、按钮/行点击 NOT VERIFIED（KD-ENV-04）、1280×800 截图、模块注册归 T11.7。

## 5. 结论

- 阻断项：0。批准合并 `agent/T11.6` → `reimpl`。
