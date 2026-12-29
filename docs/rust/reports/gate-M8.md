# Gate M8 记录（主窗口真实外壳）— 自动判定 PASS / 已获 AH/北仑放行

- 时间：2026-12-29（UTC+8）；阶段：M8（T8.1–T8.7）；计划：`docs/rust/REIMPLEMENTATION_PLAN.md` v3.0 §17.4；P0.4 冻结清单：`docs/rust/reports/gate-P0.md` §3。
- 结论：**M8 Gate PASS（AH/北仑已放行，2026-12-29）**——`status.json` 中 T8.1–T8.7 均 `done`、`gates.M8 = passed / approved_by: AH`；释放 `reimpl → RustCT` `--no-ff` 合并、annotated tag `m8` 与推送（见 §8）。
- 集成分支：`reimpl`，放行前最终集成提交 `e37681a8`（含 T8.6 写域修正 merge `ef2e43c5`）+ 文档提交 `a6be0c2f`；`RustCT` M7 基线 `c9485fd0`。既有 `m7`/`m7-release` 全程未移动。
- 任务卡/报告：`docs/rust/plan/tasks/T8.1–T8.7.md`、`docs/rust/plan/handoff/T8.1–T8.7.md`、`docs/rust/reports/T8.1–T8.7.md`、`docs/rust/reports/verify-T8.1–T8.7.md`。

## 1. 任务、提交与独立复核

| 任务 | AU | 关键提交（实现 → follow-up → merge） | 独立 C/AV 复核 | 复核报告 SHA-256 |
| --- | --- | --- | --- | --- |
| T8.1 五区域真实布局与窗口/文档生命周期 | 3/3 | `ccd41985` → merge `e7d4af9e`；文档 `aa764079` | PASS WITH NOTES（0 阻断） | `daba15f053440f3ca138816400e6be15e078b4fffe804f80f064f396a2cc3c52` |
| T8.2 菜单栏 | 3/3 | `4565725a` → `4d3a346a`（覆盖层/谓词） → `a4c9b0e3`（deferred 延迟绘制） → merge `9fde9e4c` / `701a2b4e` | PASS WITH NOTES（0 阻断） | `2f64dded7672cc5e88a45cbb05efc1f42a5610668f4ad75bfdc26428ae96880d` |
| T8.3 工具栏 | 3/3 | `5a144482` → `b7059aef`（icon-only/本地化/Svg 着色/availability） → merge `84cf6873` | PASS WITH NOTES（0 阻断） | `4d8c5e8a7f5e2a4550261072e0a204068a80c16122b6da9ab6d050b60bf48fc2` |
| T8.4 状态栏与标题栏 | 2/2 | `c0f875ed` → merge `a139996b` | PASS WITH NOTES（0 阻断） | `e3a4315c9903ef37ccd160d062cb5ff5ed1ebe1d0c1508b186a7c3d6c9d58bd9` |
| T8.5 主题/样式/资产 | 3/3 | `41901768` → merge `d10386d3`；文档 `1dc82d67` | PASS WITH NOTES（0 阻断） | `cd3848823593d75fee70dee9021f417526ca496681f77ee5e7bb536786a9ab95` |
| T8.6 命令接线与主窗挂载 | 3/3 | `344c70a2` → `7b7803d9` → `c15c32da`（palette overlay/焦点） → `ef2e43c5`（还原 main.rs，焦点移入 app.rs） → merge `aeae4ae5` / `e37681a8` | PASS WITH NOTES（0 阻断） | `f89f000b2b97a59dd3061f4bb199ae69700d9012f05e72f0aa2adab5d04e627f` |
| T8.7 命令面板与 i18n | 3/3 | `10d6ee81` → `9eb25c5b`（公开 handle_key 转发） → merge `3c0a4c8d` | PASS WITH NOTES（0 阻断） | `b57dbf6567451463a4d9b142e3dcfe36e73b9da5836858164297fa8a54626e6f` |

- 独立复核均只读静态核对 + 提交/写域/diff/哈希证据，0 阻断；观察项均已登记到 `docs/rust/spec/known-diffs.md` §4.13 与各报告。
- T8.6 历史偏差：`c15c32da` 曾越域修改 `main.rs`；`ef2e43c5` 已将 `main.rs` 还原至基线 `3c0a4c8d`（零 diff），首帧聚焦逻辑移入 `app.rs`（`initial_focus_applied` 一次性 `window.focus`）。

## 2. 最终集成态检查与证据

环境：`source scripts/m4-env.sh`（`CARGO_TARGET_DIR=spikes/gpui_linux/target`、`RUSTFLAGS="-L /tmp/ct-ui-lib"`、`CARGO_BUILD_JOBS=1`、`CARGO_NET_OFFLINE=true`）；cargo 经 `flock /tmp/ct-cargo.lock` 串行。

| # | 命令 | exit | 实测结果 / 日志 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --offline --locked`（最终 `e37681a8` 集成态全量） | 0 | **310 passed / 0 failed / 0 ignored（19 个 test result 行：lib 129、main 0、16 个集成测试、doc-tests 0）**；日志 `/tmp/ct-ui-fulltest-m8-final.log`。各套件：command_palette_i18n 17、command_wiring 13、find_dialog 6、i18n 14、import_export 12、menu_bar 11、multi_node 23、shell 8、shell_wiring 5、statusbar_navigation 11、statusbar_title 24、terminal_panel 5、theme_assets 8、toolbar 15、tree_model 8、tree_perf 1 |
| 2 | `bash scripts/check.sh`（依赖守卫/unsafe 守卫/fmt/clippy/workspace 全量测试） | 0 | 依赖守卫 OK、unsafe 守卫 OK、`cargo fmt --check` 通过、`cargo clippy --workspace --all-targets -D warnings` 通过、`cargo test --workspace` **1074 passed / 0 failed / 0 ignored（71 个 test result 行）**；日志 `/tmp/ct-m8-check.log` |
| 3 | `CT_UI_SMOKE_SECONDS=3 bash crates/ct-ui/scripts/smoke.sh` | 0 | `process alive after 3s: OK`，零残留 ct-ui/Xvfb；日志 `/tmp/ct-m8-smoke.log` |
| 4 | `python3 scripts/check_decisions.py --require D1,D2,D3,D4,D5,D6,D7,D8` | 0 | `PASS: 8 项决策记录齐备` |
| 5 | `sha256sum -c out/ui-baseline/rustct/manifest.sha256` | 0 | 12/12 OK（T8.1 3 张 + T8.6/T8.7 9 张，均 1280×800） |
| 6 | `bash scripts/gate.sh M8`（提交后 clean worktree） | 0 | `PASS M8: 7 个任务均 done 且检查通过` / `GATE M8: PASS`（提交后 clean worktree 复核） |

> 全量 ct-ui 测试为最终态直接证据（修正了历史 `2400s` 超时停在编译/链接阶段、无最终态 test result 的缺口；旧态 292 passed 不替代本结果）。T8.6/T8.7 的 `last_check` 命令为各任务写域验收命令，最终态证据以本表 #1/#2 为准。

## 3. 六条完成标准逐条证据

1. **真实 GPUI 界面可见**：真实二进制在 `Xvfb 1280x800x24 + openbox` 启动，输出 `T8.6-main-1280x800-en/zh.png`、`T8.6-toggle-menubar-1280x800-en.png`、`T8.7-palette-*` 共 9 帧；标题栏（文档名/目录/品牌 0.1.0）、10 顶层菜单（中英）、icon-only 工具栏（43 元素布局/16px SVG/chevron）、树侧栏、只读编辑区、状态栏均真实渲染，无静态图/placeholder 冒充。T8.1 另留 3 张五区域帧。
2. **端到端可操作**：真实键盘路径 `xdotool key/type` 在根视图 `Focusable` + 首帧 `focus` 后生效——F12 隐藏/恢复菜单栏；`Ctrl+Shift+P` 打开命令面板；输入 `save` 实时过滤出 Save File（Enabled，Ctrl+S）与两个 `(not implemented)` Pending 灰显；输入 `statusbar` + Enter 激活 `toggle_show_statusbar` 并关闭面板、状态栏隐藏，再次激活恢复；Esc 关闭后面板外快捷键恢复；面板关闭/激活行为中英各一组证据帧。
3. **资产/文案与原版一致**：T8.5 接入 `theme.rs` 默认方案/`TreePalette`、22 类 42 条 CSS 声明、6 FontRole、254 条动作→图标映射、372 SVG 提取资产；T8.7 中文菜单/工具栏/状态栏/面板经 `I18n::tr` 取值，缺译回退英文；T8.2/T8.3 菜单树/工具栏布局计数（10 顶层 / 16 子菜单 / 32 分隔符 / 199 动作引用 / 153 Available + 46 Missing；43 元素）与 P0.2 资产一致；中文主窗与 `oracle-main-1280x800-zh.png` 并排核对（WK/深色编辑区/原生真鼠标/编辑器交互归后续波次）。
4. **固定 1280x800 截图对照**：全部 RustCT 帧 1280×800，`manifest.sha256` 12/12 OK；`T8.6-main` 两帧在 Gate 前按 openbox client 1280x780 + 20px 标题栏重采，完整状态栏可见（详见 `T8.6.md` §9.4 补记与 `verify-T8.6.md` §7）；`out/ui-baseline/` 原版 15 张基准在位，`out/` 未入库。
5. **门禁不降级**：`scripts/check.sh` 守卫/fmt/clippy/test、`check_decisions.py`、`gate.sh M8` 规则未改；`#![forbid(unsafe_code)]` 全 crate 保留，无 `unsafe`、无新三方依赖；`gate.sh M8` 校验 7 任务 done/report/last_check/无 open blocker/known-diffs/acceptance/clean worktree/out 未入库/无 >1MB 入库文件。
6. **禁止 placeholder/静态图/logic-only 进 Gate**：面板/菜单/工具栏/状态栏/标题均为真实 GPUI 视图与真实命令分发；未落地命令统一 `Missing`/`(not implemented)` 灰显且无假处理器；`ct_save` 仅接既有保存路径（覆盖确认/另存为归 M11）；鼠标点击/菜单展开/tooltip 因环境限制诚实记 `NOT VERIFIED`，未冒充 PASS。

## 4. 真实截图与交互证据

- 截图目录：`out/ui-baseline/rustct/`（manifest 12 项全部 OK，详表见 `manifest.sha256`）：
  - `T8.6-main-1280x800-en.png`（45083 B，`a3fdca52…a1e996`）
  - `T8.6-main-1280x800-zh.png`（53370 B，`e1b92fbf…1959098`）
  - `T8.6-toggle-menubar-1280x800-en.png`（41103 B，`f208bc72…da0fb5`）
  - `T8.7-palette-1280x800-en.png` / `-filter-save-en` / `-activated-en` / `-zh` / `-filter-statusbar-zh` / `-activated-zh`（6 帧，哈希见 manifest）
  - `T8.1-main-1280x800-en/zh/empty.png`（3 帧）
- 对照基准：`out/ui-baseline/oracle-main-1280x800-en.png`、`oracle-main-1280x800-zh.png` 等 15 张 P0.1 原版帧。
- 环境限制：`gpui-pre-linux 0.3.12` 在 Xvfb 下不处理 XTest 鼠标事件（仅 XI2 `ButtonPress`），鼠标点击/菜单下拉展开/子菜单/tooltip 悬停记 `NOT VERIFIED`；菜单 deferred 覆盖层由模型测试+静态核对+可见帧佐证。面板弹窗无原版基准截图，亦记 `NOT VERIFIED`。

## 5. 已知差异与 AH/北仑放行确认

**AH/北仑确认（2026-12-29）**：

1. 接受 `docs/rust/spec/known-diffs.md` §4.13 M8 全部非阻断差异（KD-M8-01..07、KD-ENV-04/05，含鼠标 NOT VERIFIED、中文面板过滤按英文 msgid、目录键 `_` 前缀缺口、面板无滚动/IME/粘贴、组合键被吞、工具栏可用性启动快照、编辑器深色主题归 M12 等）。
2. 确认 M8 范围仅主窗口真实外壳（不含 M9 可编辑视图/树操作、M10 富内容、M11 对话框/终端/文件选择器、M12 全量视觉）。
3. 确认鼠标点击/菜单展开/tooltip 及面板弹窗基准以 NOT VERIFIED 如实记录，不阻断 Gate。
4. 批准 M8 Gate 放行，授权 `reimpl → RustCT` `--no-ff` 合并、创建 annotated tag `m8`、推送 `RustCT`/`reimpl`/`m8` 并 `ls-remote` 复核。
5. 放行收口后立即按计划 v3.0 启动 M9「树侧栏与编辑交互闭环」波次：拆分并冻结 M9 任务规格/任务卡，核对真实可编辑视图关键路径（KD-ED-10/B9）；M9 若需新增三方依赖或发现关键阻塞先登记报 AH，不得自行引入。

## 6. 未决 / 后续波次

- 鼠标点击、菜单下拉/子菜单 hover、tooltip 悬停的真实走查待 XI2 可用环境补测（KD-ENV-04）。
- 命令面板：中文标签过滤、目录键 `_` 前缀、滚动视口、IME/粘贴/右键、面板打开时组合键让渡（O2）归后续 i18n/交互波次。
- 编辑器/树原生焦点、真实置脏/保存 GUI 走查、状态栏光标行列/进度条、深色编辑器主题、多文件目录标题归 M9–M12。
- `RustCT` 同步、M8 tag、飞书在线计划文档同步均未执行，待 AH/北仑放行。

## 7. 环境与进程清理

- `source scripts/m4-env.sh` 串行构建；`/tmp/ct-ui-lib` 两个 xkbcommon 符号链接在位。
- 本次截图重采与各 worker 启动的 `Xvfb :97/:98`、`openbox --sm-disable`、`ct-ui` 进程均已清理；仅保留环境自带系统 `openbox`（pid 359）未触碰。

## 8. AH/北仑放行与发布记录（2026-12-29）

- **AH 决定**：北仑/AH 于 2026-12-29 授权放行 M8 Gate；`status.json` `gates.M8 = passed / approved_by: AH`；确认事项见 §5。
- **实现基线**：`reimpl` 放行前 `e37681a8` + `a6be0c2f`；`status.json` 的 T8.1–T8.7 均 `done`，各任务 handoff/report/verify/last_check(exit 0) 在位；`known-diffs.md` §4.13 已获确认。
- **发布动作**：`reimpl` 以 `--no-ff` 合并入 `RustCT`；在合并提交创建 annotated tag `m8`；推送 `RustCT`、`reimpl`、tag `m8` 并 `git ls-remote` 复核一致；工作树干净、无遗留 `ct-ui`/`Xvfb`/cargo 进程。放行提交、合并提交、tag 对象/指向 SHA 与远端复核记录见飞书在线计划文档 §45 及发布汇报。
- **后续**：M8 放行后立即启动 M9「树侧栏与编辑交互闭环」波次（任务规格/任务卡拆分冻结、B9 可编辑 GPUI 视图关键路径核对，3 worker 并行）；M8 遗留 NOT VERIFIED 与 §4.13 非阻断项按计划留待后续波次补测。
