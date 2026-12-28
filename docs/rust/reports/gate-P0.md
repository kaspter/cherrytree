# P0 Gate 记录 — 差异基线与设计资产冻结（v3.0）

- 日期：2026-12-28；阶段：P0（P0.1–P0.4）；计划：`docs/rust/REIMPLEMENTATION_PLAN.md` v3.0 §17（D8 重基线）
- 结论：**P0 Gate PASS（AH 已放行，2026-12-29）**——`status.gates.P0 = passed / approved_by=AH`；P0 Gate 自动判定 PASS（A0 P0.4 自检）+ AH 人工确认点（基准截图/设计资产/parity matrix/依赖审批 + M8 细节冻结）签字完成，立即派发 M8 实现。
- 工作树：`reimpl` 本轮 P0 文档提交（clean）；未改业务代码、`Cargo.toml`/`Cargo.lock`、既有 `m7`/`m7-release`。

## 1. 任务清单与验收

| 任务 | 状态 | AU | 报告 | 关键验收证据 |
| --- | --- | --- | --- | --- |
| P0.1 原版运行环境与基准截图 | done | 2/2 | `docs/rust/reports/P0.1.md` | 原版 `CherryTree 1.7.4` 在 Xvfb 1280x800x24 启动；15 张基准截图（主窗 EN/ZH、10 菜单、首选项/查找/节点属性）+ `manifest.sha256` 15/15 OK；`ldd` 无缺失 |
| P0.2 上游设计资产冻结 | done | 3/3 | `docs/rust/reports/P0.2.md` | `docs/rust/spec/ui-assets/` 7 md + `actions.json`；264 action/108 绑定快捷键/372 SVG/33 po/1037 zh/33 对话框/12 首选项页/12 语法方案；24 源文件 SHA-256 台账 |
| P0.3 UI parity matrix 与依赖/风险审计 | done | 3/3 | `docs/rust/reports/P0.3.md` | `ui-parity-matrix.md` 143 行：implemented 13 / logic-only 60 / missing 63 / blocked 7；动作覆盖 153/234（65.38%，缺 81）；GPUI 缺口/依赖审批/GTK 外观风险/B1–B10 |
| P0.4 P0 Gate 与 M8 冻结 | done | 2/2 | 本文件 | M8 七张任务卡冻结；截图场景/写域/依赖边界冻结；`scripts/gate.sh` 支持 P0/M8 |

## 2. 六条完成标准在 P0 的适用口径

1. **真实界面可见**：P0 无实现交付；原版基准截图均为真实 Xvfb 运行 `import -window root` 采集（15 张），非静态绘制。
2. **端到端可操作**：P0 不涉及；原版基准采集包含真实启动、菜单下拉、快捷键打开 3 个对话框。
3. **资产一致**：P0.2 冻结菜单/工具栏/快捷键/对话框/主题 CSS/图标/i18n 资产与上游哈希台账；P0.3 逐项给出 Rust 现状四态，未把注册表/headless/placeholder 记 implemented。
4. **固定尺寸截图对照**：1280x800x24，默认主题，fresh `XDG_CONFIG_HOME`，fixture `crates/ct-testkit/fixtures/test_документ.ctb`，EN/zh_CN；基准 `out/ui-baseline/manifest.sha256`；RustCT 对照路径与场景冻结见 §3。
5. **门禁不降级**：现有 M0–M7 门禁/报告/tag 不动；`check.sh` 依赖守卫/unsafe 守卫/fmt/clippy/test 保持；P0 新增 `gate.sh P0` 检查。
6. **禁止 placeholder 进 Gate**：P0 结论只基于原版真实截图、源码提取清单与只读审计；矩阵 blocked/missing 如实登记，未以 placeholder 冒充。

## 3. P0.4 冻结清单（M8 执行口径）

1. **M8 范围**：仅主窗真实外壳——T8.1 五区域真实布局与窗口/文档生命周期；T8.2 真菜单栏（10 顶层菜单/子菜单/分隔符/快捷键标注/可用性/i18n）；T8.3 工具栏（43 元素默认布局/图标/tooltip/状态）；T8.4 状态栏与标题；T8.5 主题/CSS/字体/图标接入；T8.6 命令注册表与菜单/工具栏/快捷键接线；T8.7 命令面板与 i18n 接入主窗。不含可编辑视图/树操作（M9）、富内容编辑（M10）、对话框/终端/文件选择器（M11）、全量视觉（M12）。
2. **任务卡与依赖**：`docs/rust/plan/tasks/T8.1.md`–`T8.7.md` 已冻结；执行顺序 T8.1 先行 → T8.2/T8.3/T8.4/T8.5 并行 → T8.6 → T8.7；写域隔离：T8.1 预留槽位，T8.2–T8.5 新建独立模块，T8.6 在 `app.rs` 统一挂载，T8.7 仅面板/i18n 增量；owner/AU/分支沿用 `status.json`（W1/W2，AU 3/3/3/2/3/3/3）。
3. **截图场景基线**：环境 `Xvfb 1280x800x24` + `LANG=en_US.UTF-8`（中文场景 `zh_CN.UTF-8`）+ fresh `XDG_CONFIG_HOME` + 默认主题 + fixture `crates/ct-testkit/fixtures/test_документ.ctb`；原版基准 `out/ui-baseline/`（15 PNG + manifest，D6 不入库）；RustCT 截图入 `out/ui-baseline/rustct/T8.x-*.png` + `manifest.sha256`（路径/尺寸/SHA-256/复现命令），缺基准项记 `NOT VERIFIED`，不得伪造对照。
4. **资产输入**：`docs/rust/spec/ui-assets/`（`actions.json` 264 条、`menus.md` 256 树、`toolbars.md` 43 元素、`shortcuts.md` 108 绑定、`dialogs.md` 33+12、`themes-css.md` 12 方案、`icons.md` 372、`i18n.md` 1037 zh）；M8 仅消费主窗所需资产，图标本体按 `icons.md` 从 `out/oracle-src/icons` 还原，不新增二进制大文件。
5. **依赖与审批门**：不新增未批三方依赖；`gpui-kit 0.10.0` / `gpui-pre 0.3.12` / `gpui-rich 0.1.0-pre.3` 基线不变；P0.3 报告 §4.2 的 20 项待审批依赖不得自行加入 `Cargo.toml`/`Cargo.lock`；blocked B1–B6（终端/剪贴板/拼写/高亮/文件选择器/LaTeX）留对应波次审批，M8 仅真实外壳、不降级为占位；`gettext-rs` v1 已否决，M8 i18n 走既有嵌入 zh_CN 纯 Rust 解析。
6. **NOT VERIFIED 保留**：B7 真实 IME、B8 Wayland 渲染、B9 可编辑 GPUI 视图在解锁前不得写成已验证；B9 为 M9 关键路径，M8 不承诺可编辑视图。
7. **差异与变更**：M8 发现与上游差异写入各任务报告/`known-diffs.md`（经 A0）；范围/阈值/依赖变更走计划 §16 变更说明 + AH 确认；M8 Gate 仍要求六条标准逐条证据 + C1/C2 独立复核 + 真实截图对照。

## 4. 自动化 Gate 与复核

- `bash scripts/gate.sh P0`：PASS（需 clean worktree；P0.1–P0.4 均 done、report 存在、last_check exit 0、无 open blocker、known-diffs/acceptance 在位、out 未入库、无 >1 MB 入库文件）。`scripts/gate.sh` 已扩展 `P0` / `M8` 任务集。
- `python3 scripts/check_decisions.py --require D1,D2,D3,D4,D5,D6,D7,D8`：PASS（D8 approved）。
- `bash scripts/check.sh`：本轮**未在收口窗口内跑完**（详见 §5）；P0 未改任何业务代码/依赖/测试，既有 clean commit `88ed06ad` 之前 M7 Gate 与文档校验保持；作为 M8 开工前 preflight 必须重跑并记录。
- 独立复核：P0.3 只读审计由独立子 Agent 执行并回报（未改业务/status/decisions）；P0.2 独立子 Agent 提取并给出可复跑统计；M8 卡片由独立子 Agent 起草后 A0 复核冻结。M8 实现阶段仍按 C/AV 独立复核执行。

## 5. 本地检查与已知环境说明

- `cargo test --workspace` 曾两次失败于 `crates/ct-ui/build.rs` `assets/icons directory exists: NotFound`：根因是此前 T7.1 在 `/tmp/ct-T71-c2` 工作树共享 `CARGO_TARGET_DIR` 打包留下的过期 build-script（`strings` 可见 `/tmp/ct-T71-c2/crates/ct-ui`），`cargo clean -p ct-ui` 清理后重建修复；非源码缺陷，未改业务代码。
- 清理后重跑再次失败于 linker `-lxkbcommon-x11`：`/tmp/ct-ui-lib` 被环境清理删除；按 gate-M6 既有方案重建 `libxkbcommon.so` / `libxkbcommon-x11.so` 符号链接（环境目录，不入库）后重跑。
- 最终状态（如实记录）：清理共享 target 后 `check.sh` 的 fmt / clippy / 依赖守卫 / unsafe 守卫均已完成（clippy `-D warnings` 通过，仅有既有 unused dependency manifest warnings），`cargo test --workspace` 进入 ct-ui 测试二进制逐个链接阶段（测试二进制约 722 MB/个，10 个 test + lib/bin，在 `CARGO_BUILD_JOBS=1` 下单测 30 分钟仍未完成），本轮 P0 文档收口时中止该后台检查并确认无残留 cargo/rustc 进程。**结论：P0 阶段未取得全量 `check.sh` exit 0 的新证据；P0 未改动 `crates/**`/`Cargo.toml`/`Cargo.lock`，因此不构成代码回归，但 M8 开工前必须重跑 `bash scripts/check.sh` 并记录 exit 0（不得以本说明替代）。** 环境修复：`/tmp/ct-ui-lib` 两个 xkbcommon 符号链接已恢复（/tmp 清理所致，不入库）。

## 6. 待 AH 确认事项（P0 Gate 人工确认点）

1. 基准截图/资产/矩阵/冻结清单是否接受（P0 Gate 放行）；
2. M8 七张任务卡范围与依赖边界（blocked B1–B6 留后续、M8 不含可编辑视图/对话框）是否确认；
3. 是否授权立即派发 T8.1（`agent/T8.1`）并随后并行 T8.2–T8.5；
4. 遗留待审批三方依赖（P0.3 §4.2）在 M9–M12 对应任务启动前需 AH 逐项批准。


## 7. AH 放行与发布记录（2026-12-29）

- **AH 决定**：北仑/AH 于 2026-12-29 授权放行 P0 Gate（`gates.P0 = passed / approved_by=AH`），接受 P0.1 基准截图、P0.2 设计资产、P0.3 parity matrix/风险审计与 P0.4 M8 冻结清单；立即启动 M8 波次（T8.1 先行 → T8.2/T8.3/T8.4/T8.5 并行 → T8.6 → T8.7）。
- **发布/同步**：`reimpl` 提交 P0 放行记录并推送；按流程合并 `reimpl → RustCT` 并推送（仅文档/status 更新，未改业务代码）；`ls-remote` 复核见提交说明/汇报。
- **P0 tag 决策**：本轮**不创建 P0 tag**——P0 为差异基线与设计资产冻结阶段，无发布构建产物；v3.0 阶段 tag 命名与发布节奏按计划 §16 由 AH 逐阶段确认（既有 `m7`/`m7-release` 不移动）。如需标签化基线，可按 AH 指定名称追加 annotated tag，不改写既有 tag。
- **M8 派发**：T8.1–T8.7 已冻结任务卡与写域；T8.1 先行，其余按依赖派发；M8 期间保持六条完成标准、统一 `scripts/m4-env.sh`、写域隔离、单轮聚焦 C/AV 独立复核；新增三方依赖（终端/文件选择器等）先登记提请审批，不自行引入。
- **质量门禁**：M8 开工前必须重跑 `bash scripts/check.sh` 取得 exit 0（P0 阶段因共享 target 重链接未完成，见 §5）；Gate 不降级，禁止 placeholder/静态图/logic-only 冒充界面完成。
