# M8 任务卡冻结说明（T8.1–T8.7）

- 日期：2026-12-28；范围：v3.0 计划 §17.4 M8「主窗口真实外壳」7 张任务卡草稿。
- 状态：**已冻结（frozen，2026-12-28）**。P0.1/P0.2/P0.3 已全部 done 且产物入库；P0.4 冻结已完成（`docs/rust/reports/gate-P0.md`、`docs/rust/plan/handoff/P0.4.md`）。M8 实现开工以 AH 确认 P0 Gate 后派发为准；任务卡口径不再变更（范围/阈值/依赖变更须走 AH 变更）。
- 基线：工作分支 `reimpl`；本批仅新增任务卡与本说明，未改业务代码、`status.json`、既有报告、工作流与既有资产。

## 1. 卡片清单

| 任务 | 主题 | 写域主路径 | 依赖 | AU |
| --- | --- | --- | --- | --- |
| [T8.1](../plan/tasks/T8.1.md) | 真实主窗口布局与窗口/文档生命周期 | `ct-ui/src/app.rs`、`shell_state.rs`、`main.rs`、新建 `lifecycle.rs`、`tests/shell.rs` | P0.4 | 3 |
| [T8.2](../plan/tasks/T8.2.md) | 真实菜单栏与菜单项 | 新建 `menu_bar.rs`、`tests/menu_bar.rs` | T8.1, P0.2 | 3 |
| [T8.3](../plan/tasks/T8.3.md) | 真实工具栏 | 新建 `toolbar.rs`、`tests/toolbar.rs` | T8.1, P0.2 | 3 |
| [T8.4](../plan/tasks/T8.4.md) | 状态栏与窗口标题 | `statusbar.rs`、新建 `title_bar.rs`、`tests/statusbar_title.rs` | T8.1 | 2 |
| [T8.5](../plan/tasks/T8.5.md) | 主题/CSS/字体/图标资产接入 | `theme.rs`、新建 `style_sheet.rs`、`assets/` 索引、`tests/theme_assets.rs` | T8.1, P0.2 | 3 |
| [T8.6](../plan/tasks/T8.6.md) | 命令注册表与菜单/工具栏/快捷键接线 | `commands.rs`、`keys.rs`、新建 `wiring.rs`、`app.rs` 收口、`tests/command_wiring.rs` | T8.2, T8.3 | 3 |
| [T8.7](../plan/tasks/T8.7.md) | 命令面板与 i18n 接入主窗 | `command_palette.rs`、新建 `palette_view.rs`、`i18n.rs`、`tests/command_palette_i18n.rs` | T8.2, T8.3, T8.5 | 3 |

AU 与 owner/分支与 `status.json` T8.1–T8.7 登记一致（W1/W2 按状态表）。

## 2. 卡片统一口径

- 每张卡含：目标、依赖、写域（含并发隔离约定）、输入证据（上游文件/行号或资产索引）、实现步骤、验收命令/检查、1280x800 真实界面与基准截图对照要求、真实交互证据、交付物、禁止边界、失败升级。
- 执行顺序（计划 §17.6）：T8.1 先行；T8.2/T8.3/T8.4/T8.5 并行；T8.6 收口接线；T8.7 收口面板/i18n。并行任务不直接改 `app.rs`，挂载片段由 T8.1 预留槽位、T8.6 统一集成。
- 统一禁止边界：`#![forbid(unsafe_code)]`；禁止 placeholder/静态图片/`logic-only` 冒充真实界面；未实现项标 `missing`/`blocked`，不挂假处理器；不改业务数据层与其他 crate；不增未批依赖；不移动 tag；不 push/merge；不写飞书；不泄露凭据。
- 截图协议：Xvfb `1280x800x24`，固定主题/语言/样例文档；RustCT 截图与 manifest 入 `out/ui-baseline/rustct/`（不入库），记录路径/尺寸/SHA-256/复现命令；基准缺失项记 `NOT VERIFIED`，不得伪造对照。

## 3. P0 输入冻结核对（2026-12-28 已全部收口）

- **P0.1（done）**：`docs/rust/reports/P0.1.md`；`out/ui-baseline/` 15 张 1280x800 原版基准截图（主窗中/英文、10 菜单、首选项/查找/节点属性 3 对话框）+ `manifest.sha256`（15/15 OK）+ `env.txt`；`xvfb-run / out/oracle-src/build/cherrytree --version` = `CherryTree 1.7.4`。
- **P0.2（done）**：`docs/rust/spec/ui-assets/`（`README.md`、`menus.md`、`toolbars.md`、`shortcuts.md`、`dialogs.md`、`themes-css.md`、`icons.md`、`i18n.md`、`actions.json` 264 action + `po_stats` + 1037 `zh_entries`）；`docs/rust/reports/P0.2.md`。
- **P0.3（done）**：`docs/rust/spec/ui-parity-matrix.md`（143 行：implemented 13 / logic-only 60 / missing 63 / blocked 7）；`docs/rust/reports/P0.3.md`（GPUI/gpui-rich 缺口、三方依赖审批、GTK 外观风险、B1–B10）。
- **P0.4（done）**：`docs/rust/reports/gate-P0.md`、`docs/rust/plan/handoff/P0.4.md`；`scripts/gate.sh` 已扩展 P0/M8 支持；`bash scripts/gate.sh P0` PASS；`status.gates.P0` 待 AH 人工确认后放行。
- 上游基线：`out/oracle-src`（master @ 1d4923ea / v1.7.4），本批全部行号/台账以该基线与 P0.2 哈希表为准。

## 4. 本次改动与未决项

- 新增文件：本说明 + `docs/rust/plan/tasks/T8.1.md` … `T8.7.md`；无业务代码、测试、配置、脚本、既有报告或 `status.json` 改动。
- 冻结结论（2026-12-28）：P0.1/P0.2/P0.3 已收口，7 张卡片冻结；截图场景/写域/依赖边界以 `gate-P0.md` 为准；任何范围/阈值/依赖变更按计划 §16 走变更说明与 AH 确认。
