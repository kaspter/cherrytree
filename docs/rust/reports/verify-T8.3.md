# verify-T8.3 — 独立复核记录（C/AV 只读复核）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；本轮为**只读静态复核**，未编译、未运行
  cargo test / fmt / clippy / smoke，未修改任何业务代码、worktree 文件、status、既有报告或提交。
- 评审对象：
  - worktree：`/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T8.3`
  - 分支 `agent/T8.3`，复核 commit `5a14448230bf41260e1807bf0ec16e5c24444865`（短 `5a144482`），
    基线 `aa764079bec52c8a020f7c7707582432b67a2dcb`（短 `aa764079`）。
  - diff 命令：`git -C <worktree> diff aa764079..5a144482`。
- 任务卡：`docs/rust/plan/tasks/T8.3.md`；冻结规格：`docs/rust/spec/ui-assets/toolbars.md` §1、
  `actions.json`、`shortcuts.md`、`icons.md` §3、`ui-parity-matrix.md` 3.1–3.3。
- 上游参考（只读快照 `out/oracle-src/`）：`src/ct/ct_const.h:261-270` `TOOLBAR_VEC_DEFAULT`、
  `src/ct/ct_menu_ui.cc:29-109` `_get_ui_str_toolbars()`、`src/ct/ct_menu.cc:664-680`
  `build_toolbars`、`src/ct/ct_main_win.cc:267,305-306,1437-1455`。
- 复核口径：计划 §17.1 六条完成标准、§17.4 M8 表；任务卡「写域（严格隔离）」「禁止 / 边界」节；
  既有 T8.1 复核口径。未复跑的命令记 NOT RE-VERIFIED（静态核对），不冒充已执行。

## 1. 结论

**PASS WITH NOTES（通过，附观察项；无阻断项）。**

T8.3 在写域内交付了 display-free 的工具栏解析模型与真实 GPUI `ToolbarView` 视图投影：43 个
元素（37 按钮，含 1 个 Open File 分体按钮；6 个竖直分隔符；7 个分组）的顺序、分组、分隔符
与冻结表及上游 `TOOLBAR_VEC_DEFAULT` 逐项一致；tooltip 文案 + 归一化快捷键、`toolbarTooltips`
开关、图标名→内嵌 SVG 解析、上下文/可编辑禁用态均按既有注册表元数据派生；点击只把命令 id
交给适配器回调，未实现动作本体、未绑快捷键、未挂假处理器。工具栏尚未挂入主窗槽位（归 T8.6），
报告如实标注截图 blocked on T8.6 integration，未以静态图/占位图冒充对照。

不阻断本任务交接；观察项见 §4，其中 O1（全量测试 A0 Gate 前补跑）与 T8.1 O1 同口径。

## 2. 逐维度复核表

| # | 维度 | 判定 | 证据与说明 |
| --- | --- | --- | --- |
| 1 | 正确性：43 元素顺序/分组/分隔符与冻结表一致 | **PASS** | `toolbar.rs:63-279` `LAYOUT: [LayoutEntry; 43]`。静态解析：按钮 37、分隔符 6、分体按钮仅 `ct_open_file`；分隔符 0-based 索引 `[2, 5, 10, 12, 18, 26]`（对应 1-based #3/#6/#11/#13/#19/#27）；分组大小 `[2, 2, 4, 1, 5, 7, 16]`，与 `toolbars.md` §1 表、上游 `ct_const.h:261-270` `TOOLBAR_VEC_DEFAULT` 字符串逐项比对一致。按钮 id 顺序与 `tests/toolbar.rs:15-53` `EXPECTED_BUTTON_IDS` 完全匹配（脚本核对 `order matches: True`）。 |
| 1a | 正确性：tooltip 文案 + 快捷键 + 开关 | **PASS** | `toolbar.rs:438-448` `resolve_tooltip`：`show_tooltips=false` → tooltip 空字符串；有快捷键 → `description (快捷键)`；无快捷键 → 描述原文。对齐上游 `ct_menu_ui.cc:48-67`（`toolbarTooltips` 关闭保持空；`kb_shortcut` 空用 `desc`；否则 `desc + " (" + shortcut + ")"`）。样例核对：`ct_save` → `Save File (Ctrl+S)`、`find_in_allnodes` → `Find in Multiple Nodes (Ctrl+Shift+F)`、`fmt_latest` → `Repeat Latest Text Format Type (F7)`、`export_pdf` → `Export To PDF`（无快捷键），与测试 `:121-138` 及 `actions.json` 一致。快捷键归一化复用 `keys.rs` `KeyBinding::display()`（Ctrl/Shift/Alt/Meta 前缀、方向键/命名键映射）。 |
| 1b | 正确性：图标名 → 内嵌 SVG 解析 | **PASS** | `toolbar.rs:468` `icon_available = icon_bytes(def.icon).is_some()`；视图侧 `:558-559` 以同一份 `tree::icon_bytes` 取内嵌字节构造 `Svg`。37 按钮去重图标 36 个（`ct_open` 被 `ct_open_folder`/`ct_open_file` 共用），在 `crates/ct-ui/assets/icons/` 372 个 SVG 中静态比对零缺失（`missing svg: set()`）；与 `icons.md` §3、`actions.json` `image` 字段一致。未新增图标二进制、未改资产索引（归 T8.5）。 |
| 1c | 正确性：禁用态（上下文 / editable / 敏感性） | **PASS（快照式，见 O5）** | `toolbar.rs:409-413` `is_enabled`：`Global` 上下文免文档门；非 `Global` 需 `document_open`；`editable` 命令还需 `node_editable`。注册表元数据静态比对：`ct_open_file`/`ct_open_folder`/`find_in_allnodes` = Global；`go_node_prev/next` = Tree、non-editable；`ct_save` = Document、editable；其余 Text 组命令均 editable。三档快照断言（无文档 / 只读节点 / 可编辑文档）与注册表分类自洽（`tests/toolbar.rs:187-237`）。 |
| 1d | 正确性：点击只交命令 id，无假处理器 | **PASS** | `toolbar.rs:510-514` `activate` 仅在 `on_activate` 回调存在时上交 `command_id`；`:572-574` 点击闭包经 `Entity::update` 调 `activate`。本模块无动作本体执行、无命令注册、无快捷键绑定、无 fallback 假处理器；未知 id 在构造期返回 `ToolbarError::UnknownCommand`（`:360-362`），不渲染占位。适配器回调签名 `Arc<dyn Fn(&str, &mut Window, &mut App) + 'static>`，接线归 T8.6。 |
| 2 | 真实界面：视图投影是否真实 GPUI 组件 | **PASS** | `ToolbarView`（`toolbar.rs:483-515`）为 `Render` 实体，`render`（`:517-542`）逐元素投影：分隔符为竖线 `Div`（`:545-553`），按钮为 `Div` + 内嵌 `Svg` + 标签 + 分体 chevron 文本 `▾`（`:556-595`），tooltip 经 `Interactivity::tooltip` 构造 `TooltipTipView` 实体（`:577-585, 598-606`）。未使用静态图片、位图、硬编码截图或 logic-only 假面板。gpui-kit 符号（`Div/Svg/svg/InteractiveElement/Entity/Rgba/AppContext` 等）均有既有模块先例（`tree/view.rs:14-17`、`app.rs:28-30`）；`impl<V: Render> From<Entity<V>> for AnyView` 在 gpui-pre 0.3.12 `view.rs:30` 在位。 |
| 2a | 真实界面：主窗 1280×800 截图 blocked 标注是否如实 | **PASS** | `app.rs:645-650` 工具栏槽位仍为 T8.1 预留的空 `div().flex().flex_row().w_full()`，未挂入 `ToolbarView`；本任务不新增二进制入口。报告 §6 如实记录 EN/ZH 主窗工具栏截图与 tooltip 悬停截图**未生成**，不以静态图冒充；T8.6 合并后的 Xvfb `1280x800x24` 采集命令、fixture 路径、oracle 对照路径（`out/ui-baseline/` 中 `oracle-main-1280x800-en/zh.png` 工具栏区段）与 manifest 登记方式写清；tooltip 基准截图 P0.1 未补采，记 NOT VERIFIED。 |
| 3 | 写域：仅允许文件，未越界 | **PASS** | `git diff --name-only aa764079..5a144482` 仅 5 个文件：`crates/ct-ui/src/toolbar.rs`（新增 615）、`crates/ct-ui/tests/toolbar.rs`（新增 248）、`crates/ct-ui/src/lib.rs`（+1 `pub mod toolbar;`）、`docs/rust/plan/handoff/T8.3.md`、`docs/rust/reports/T8.3.md`。未触碰 `app.rs`/`commands.rs`/`keys.rs`/`config.rs`/`i18n.rs`/`theme.rs`/`shell_state.rs`/`assets/icons/**`/其他 crate/`Cargo.toml`/`Cargo.lock`/`scripts/`/`status.json`/spec/fixtures/既有 Gate 报告/`known-diffs.md`/`decisions.md`/`blockers.md`（路径过滤扫描无命中）。 |
| 3a | 写域：unsafe / 新三方依赖 / 新图标二进制 | **PASS** | 新代码内无 `unsafe`、无 `#[no_mangle]`、无 `extern crate`、无 `include_bytes/include_str`；`Cargo.toml`/`Cargo.lock` diff 为 0；`thiserror`、`gpui-kit` 均为既有依赖（`crates/ct-ui/Cargo.toml:14,22`）；未新增 SVG/PNG/ICO 资产。`#![forbid(unsafe_code)]` 未在新模块解除（测试文件 `tests/toolbar.rs:9` 保留）。 |
| 4 | 测试证据：静态计数与报告一致 | **PASS（静态核对；运行结果 NOT RE-VERIFIED）** | `tests/toolbar.rs` `#[test]` 共 12 个，与报告 §5 清单 12 项一一对应（元素计数/顺序/分组/tooltip/开关/图标全量映射/mnemonic/分体标记/三档敏感性/冻结 id 在位）。`crates/ct-ui/src/` 内 `#[test]` 共 122（toolbar.rs 内联测试 0），与报告「lib 122 passed」一致；既有集成套件计数：`shell_wiring` 5、`statusbar_navigation` 11、`terminal_panel` 5、`tree_model` 8、`tree_perf` 1、`find_dialog` 6、`i18n` 14、`import_export` 12、`multi_node` 23、`shell` 8。diff 纯增量，既有断言无删除、无回退。 |
| 4a | 测试证据：全量未跑 / smoke 声明是否诚实 | **PASS（非阻断，条件见 O1）** | 报告 §5 如实记录全量 `cargo test -p ct-ui`（逐个 LTO 链接约 10 个测试二进制）本轮未复跑，由 A0 Gate 前补跑；`cargo fmt --check`、`cargo clippy --all-targets -D warnings`、`smoke.sh` exit 0 为本轮自述结果，本轮 NOT RE-VERIFIED。本轮不构成伪造 PASS；Gate 前必须补跑并留日志（O1）。 |
| 5 | 六条完成标准在 T8.3 的适用性 | **PASS（边界成立）** | 标准 1（真实界面可见）：模型 + 视图投影为真实组件；主窗挂载归 T8.6，报告未宣称已集成。标准 2（端到端可操作）：本任务只交付命令 id 上交入口，动作本体/快捷键绑定归 T8.6/M9，handoff Open items 逐项标 blocked。标准 3（菜单/工具栏/快捷键/主题/图标/i18n 与原版一致）：布局/tooltip/图标/快捷键对齐冻结表；i18n catalog 查询归 T8.6，主题变体归 T8.5，报告 §7 已列 known diffs。标准 4（固定尺寸截图对照）：截图 blocked on T8.6，未冒充对照。标准 5（门禁不降级）：未删断言、未跳失败测试、未放宽阈值。标准 6（禁止 placeholder 进 Gate）：工具栏代码非占位面板，空槽位仍由 T8.1 口径表述，报告未把空槽位表述为界面完成。 |

## 3. 阻断项

无阻断项（BLOCKER = 0）。

## 4. 非阻断观察项（Non-blocking observations）

- **O1 — 全量 ct-ui 测试未在最终重构后复跑（须 A0 收口）。**
  现状：本轮仅静态核对计数；`--lib` 122、`--test toolbar` 12、fmt、clippy、smoke 的 exit 0 均为
  报告自述。建议：M8 Gate 前由 A0 执行
  `source scripts/m4-env.sh && flock /tmp/ct-cargo.lock cargo test -p ct-ui --offline --locked`，
  留退出码与日志；任一 display-free 套件回归，按根因回到本任务分支处理。与 T8.1 O1 同口径。

- **O2 — 功能键大写归一化根因在 `keys.rs`，toolbar 内为表层兜底。**
  现状：`keys.rs:107-146` `display()` 对 `f1`–`f12` 落到 `other.to_string()` 输出小写 `f7`；
  `toolbar.rs:422-431` `accelerator_label` 对 `f`+数字前缀表层上托为 `F7`。`keys.rs` 在本任务
  写域内只读，未改。建议 keys 模块统一修复 F1–F12 大写，消除菜单/命令面板重复兜底（handoff
  Open items 已登记）。

- **O3 — 颜色 → Rgba 辅助函数与 `tree/view.rs` 重复（DRY）。**
  现状：`toolbar.rs:608-615` 本地 `rgba(colors, alpha)` 与 `tree/view.rs:198-205`
  `color_to_rgba` 同构；后续可上提为 theme 层共享转换函数，避免口径漂移。不影响本轮正确性。

- **O4 — 上游源码行号引用与本快照存在轻微漂移。**
  现状：报告 §2 / 代码注释引用 `ct_menu.cc:267` `build_toolbars`；本快照中该函数在
  `ct_menu.cc:664-680`，`ct_main_win.cc:267` 调用它，`ct_main_win.cc:305-306` 打包。属文档
  精度问题，上游证据点（toolbar 生成、挂载、重建）均在位，不影响结论。建议后续任务卡引用
  同步到当前快照行号。

- **O5 — 敏感性为快照式两档门，细粒度上下文刷新归 T8.6。**
  现状：`ToolbarSensitivity { document_open, node_editable }` 为渲染快照；上游随节点上下文/
  编辑态实时更新 Gio action 使能。Text/Table/Codebox/Link 等细粒度上下文门与刷新节奏由 T8.6
  接入（报告 §7 known diffs 已列）。本任务模型不承诺实时敏感性。

- **O6 — parity 矩阵 3.1 状态滞后于当前代码。**
  现状：`ui-parity-matrix.md:57` 3.1 仍记 `missing` 并描述 `app.rs:483` 占位文本；当前空槽位
  在 `app.rs:645-650`。矩阵更新不在 T8.3 写域，归后续 wave；本任务不在矩阵中记 `implemented`，
  口径正确。

## 5. 证据清单

### 5.1 代码与文档（worktree `5a144482`）

| 项 | 位置 |
| --- | --- |
| 冻结布局表 `LAYOUT`（43 元素） | `crates/ct-ui/src/toolbar.rs:63-279` |
| 模型构造 / 注册表解析 / UnknownCommand | `crates/ct-ui/src/toolbar.rs:350-378` |
| 敏感性判定 `is_enabled` | `crates/ct-ui/src/toolbar.rs:409-413` |
| tooltip 组装 / 快捷键兜底 | `crates/ct-ui/src/toolbar.rs:422-448` |
| 按钮解析 `resolve_button` | `crates/ct-ui/src/toolbar.rs:450-470` |
| GPUI 视图投影 `ToolbarView` / `TooltipTipView` | `crates/ct-ui/src/toolbar.rs:483-606` |
| 12 个 headless 断言 | `crates/ct-ui/tests/toolbar.rs:77-248` |
| 模块导出 | `crates/ct-ui/src/lib.rs:44`（`pub mod toolbar;`，相对基线 +1） |
| 任务卡 / 交接 / 实现报告 | `docs/rust/plan/tasks/T8.3.md`、`docs/rust/plan/handoff/T8.3.md`、`docs/rust/reports/T8.3.md` |

### 5.2 上游对照（只读快照 `out/oracle-src/`）

| 口径 | 位置 |
| --- | --- |
| 默认工具栏元素串（顺序/分隔符/`*` 分体） | `src/ct/ct_const.h:261-270` `TOOLBAR_VEC_DEFAULT` |
| 按钮/分体按钮/分隔符生成、icon-name/label/tooltip、`toolbarTooltips` 开关 | `src/ct/ct_menu_ui.cc:29-109` |
| 工具栏构建（GtkToolButton / GtkMenuToolButton RecentDocs） | `src/ct/ct_menu.cc:664-680` |
| 主窗打包 / 工具栏重建 | `src/ct/ct_main_win.cc:267, 305-306, 1437-1455` |
| 显隐动作 `toggle_show_toolbar` | `src/ct/ct_menu_actions.cc:429` |

### 5.3 静态哈希（`sha256sum`，worktree HEAD）

| 文件 | SHA-256 |
| --- | --- |
| `crates/ct-ui/src/toolbar.rs` | `759642527fc6131ab26ef271780ad049db17e1410334c7282855b67433dc9783` |
| `crates/ct-ui/tests/toolbar.rs` | `8f62f546382ce09d8b5c66a0e14586559ec4fc79a3a8601c48567f4b50d34f7e` |
| `crates/ct-ui/src/lib.rs` | `664709719fa463c03b8ef33df90a0b265cb5409a37b9d0039b2fab5a8f532a45` |
| 复核 commit | `5a14448230bf41260e1807bf0ec16e5c24444865` |
| 基线 commit | `aa764079bec52c8a020f7c7707582432b67a2dcb` |

本复核报告文件自身的 SHA-256 在落盘后计算，随交付回复给出；报告保持 untracked，未 git add/commit。

### 5.4 本轮执行的核对命令

```bash
git -C <worktree> rev-parse HEAD            # 5a14448230bf41260e1807bf0ec16e5c24444865
git -C <worktree> diff --name-only aa764079 HEAD
git -C <worktree> diff --stat aa764079 HEAD
git -C <worktree> status --short           # 空（worktree 干净，无未提交改动）
grep -rn '#\[test\]' crates/ct-ui/src/ crates/ct-ui/tests/
# Python 静态比对：LAYOUT 序列 ↔ toolbars.md §1 ↔ actions.json（label/desc/icon/shortcut）
# assets/icons/*.svg 36 个去重图标名存在性比对
sha256sum crates/ct-ui/src/toolbar.rs crates/ct-ui/tests/toolbar.rs crates/ct-ui/src/lib.rs
diff -rq docs/rust/spec out/worktrees/T8.3/docs/rust/spec   # SPEC_MATCH
```

### 5.5 未复跑/未验证项（NOT RE-VERIFIED）

- `cargo test -p ct-ui --lib`、`--test toolbar`、全量 `cargo test -p ct-ui`、`cargo fmt --check`、
  `cargo clippy --all-targets -D warnings`、`smoke.sh`：本轮未执行，结论基于静态代码/计数与报告自述；
  计数与报告声明一致（§2 维度 4）。
- 编译期类型检查：本轮未编译；gpui-kit/gpui-pre 符号、`Entity<V>: Into<AnyView>`、tooltip 闭包
  签名均按既有先例与依赖源码静态核对，类型正确性以 Gate 前 cargo 编译为准。
- 真实 GUI 视觉走查、EN/ZH/tooltip 截图与 oracle 并排像素比对：未执行（T8.6 挂载后采集）。
