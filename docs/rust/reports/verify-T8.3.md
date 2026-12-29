# verify-T8.3 — 独立复核记录（C/AV 只读复核）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；两轮均为**只读静态复核**，未编译、未运行
  cargo test / fmt / clippy / smoke，未修改任何业务代码、worktree 文件、status、既有报告或提交。
- 评审对象（两轮）：
  - 首轮：worktree `/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T8.3`，
    分支 `agent/T8.3`，commit `5a14448230bf41260e1807bf0ec16e5c24444865`（短 `5a144482`），
    基线 `aa764079bec52c8a020f7c7707582432b67a2dcb`（短 `aa764079`）。
  - Follow-up：同一 worktree，commit `b7059aef1b20ef33bea9f48af429c84fef7865ee`（短 `b7059aef`），
    父提交 `5a144482`；diff 命令 `git -C <worktree> diff 5a144482..b7059aef`。该 commit 已并入
    主仓库 `reimpl`（`git merge-base --is-ancestor` 在位）。
- 任务卡：`docs/rust/plan/tasks/T8.3.md`；冻结规格：`docs/rust/spec/ui-assets/toolbars.md` §1、
  `actions.json`、`shortcuts.md`、`icons.md` §3、`ui-parity-matrix.md` 3.1–3.3。
- 上游参考（只读快照 `out/oracle-src/`）：`src/ct/ct_const.h:261-270` `TOOLBAR_VEC_DEFAULT`、
  `src/ct/ct_menu_ui.cc:29-109` `_get_ui_str_toolbars()`、`src/ct/ct_menu.cc:664-680`
  `build_toolbars`、`src/ct/ct_main_win.cc:267,305-306,1437-1455,1485`。
- 复核口径：计划 §17.1 六条完成标准、§17.4 M8 表；任务卡「写域（严格隔离）」「禁止 / 边界」节；
  既有 T8.1 复核口径。未复跑的命令记 NOT RE-VERIFIED（静态核对），不冒充已执行。

## 1. 最终结论（覆盖最新 commit `b7059aef`）

**PASS WITH NOTES（通过，附观察项；无阻断项，BLOCKER = 0）。**

Follow-up `b7059aef` 在不改 `app.rs` / 其他模块的前提下，修复了 T8.6 主窗截图暴露的三个 Gate 级
问题：按钮改为上游 `TOOLBAR_ICONS` 口径的图标-only 形态（label 仅进 tooltip，图标缺失时防御性回退
标签），Svg 着色/零宽问题通过 Svg 自身 `.text_color(fg)` + `.flex_none()` + 16px 修复；新增
`from_registry_localized` 经 `I18n::tr` 翻译 label/description、缺译回退英文 msgid，`from_registry`
兼容保留；`apply_availability`（模型层）与 `set_availability`（视图层）以 AND 语义接入路由器
可用性谓词，禁用按钮不挂点击回调、无假处理器。写域仅触及 toolbar.rs / tests/toolbar.rs /
handoff / report；无 `unsafe`、无新三方依赖；静态测试计数 lib 122、toolbar 15 与报告一致。

不阻断交接；Follow-up 观察项见 §3.4（O7–O10），首轮观察项 O1–O6 保留于 §2.3。

### 1.1 首次复核结论摘要（commit `5a144482`）

首轮判定 **PASS WITH NOTES**：T8.3 在写域内交付 display-free 工具栏解析模型与真实 GPUI
`ToolbarView` 视图投影；43 元素（37 按钮含 1 个 Open File 分体按钮；6 分隔符；7 分组）顺序/分组/
分隔符与冻结表及上游 `TOOLBAR_VEC_DEFAULT` 逐项一致；tooltip 文案 + 归一化快捷键、
`toolbarTooltips` 开关、图标名→内嵌 SVG 解析、上下文/可编辑禁用态按既有注册表元数据派生；点击
只交命令 id，未实现动作本体、未绑快捷键、未挂假处理器。工具栏当时未挂主窗（归 T8.6），截图
blocked 标注如实，未以静态图冒充对照。首轮逐维度证据与 O1–O6 见 §2。

## 2. 首次复核（commit `5a144482`，基线 `aa764079`）

### 2.1 逐维度复核表

| # | 维度 | 判定 | 证据与说明 |
| --- | --- | --- | --- |
| 1 | 正确性：43 元素顺序/分组/分隔符与冻结表一致 | **PASS** | `toolbar.rs:63-279` `LAYOUT: [LayoutEntry; 43]`。静态解析：按钮 37、分隔符 6、分体按钮仅 `ct_open_file`；分隔符 0-based 索引 `[2, 5, 10, 12, 18, 26]`（对应 1-based #3/#6/#11/#13/#19/#27）；分组大小 `[2, 2, 4, 1, 5, 7, 16]`，与 `toolbars.md` §1 表、上游 `ct_const.h:261-270` `TOOLBAR_VEC_DEFAULT` 字符串逐项比对一致。按钮 id 顺序与 `tests/toolbar.rs:15-53` `EXPECTED_BUTTON_IDS` 完全匹配（脚本核对 `order matches: True`）。 |
| 1a | 正确性：tooltip 文案 + 快捷键 + 开关 | **PASS** | `resolve_tooltip`：`show_tooltips=false` → tooltip 空字符串；有快捷键 → `description (快捷键)`；无快捷键 → 描述原文。对齐上游 `ct_menu_ui.cc:48-67`（`toolbarTooltips` 关闭保持空；`kb_shortcut` 空用 `desc`；否则 `desc + " (" + shortcut + ")"`）。样例核对：`ct_save` → `Save File (Ctrl+S)`、`find_in_allnodes` → `Find in Multiple Nodes (Ctrl+Shift+F)`、`fmt_latest` → `Repeat Latest Text Format Type (F7)`、`export_pdf` → `Export To PDF`（无快捷键），与测试及 `actions.json` 一致。快捷键归一化复用 `keys.rs` `KeyBinding::display()`（Ctrl/Shift/Alt/Meta 前缀、方向键/命名键映射）。 |
| 1b | 正确性：图标名 → 内嵌 SVG 解析 | **PASS** | `icon_available = icon_bytes(def.icon).is_some()`；视图侧以同一份 `tree::icon_bytes` 取内嵌字节构造 `Svg`。37 按钮去重图标 36 个（`ct_open` 被 `ct_open_folder`/`ct_open_file` 共用），在 `crates/ct-ui/assets/icons/` 372 个 SVG 中静态比对零缺失（`missing svg: set()`）；与 `icons.md` §3、`actions.json` `image` 字段一致。未新增图标二进制、未改资产索引（归 T8.5）。 |
| 1c | 正确性：禁用态（上下文 / editable / 敏感性） | **PASS（快照式，见 O5）** | `is_enabled`：`Global` 上下文免文档门；非 `Global` 需 `document_open`；`editable` 命令还需 `node_editable`。注册表元数据静态比对：`ct_open_file`/`ct_open_folder`/`find_in_allnodes` = Global；`go_node_prev/next` = Tree、non-editable；`ct_save` = Document、editable；其余 Text 组命令均 editable。三档快照断言（无文档 / 只读节点 / 可编辑文档）与注册表分类自洽。 |
| 1d | 正确性：点击只交命令 id，无假处理器 | **PASS** | `activate` 仅在 `on_activate` 回调存在时上交 `command_id`；点击闭包经 `Entity::update` 调 `activate`。本模块无动作本体执行、无命令注册、无快捷键绑定、无 fallback 假处理器；未知 id 在构造期返回 `ToolbarError::UnknownCommand`，不渲染占位。适配器回调签名 `Arc<dyn Fn(&str, &mut Window, &mut App) + 'static>`，接线归 T8.6。 |
| 2 | 真实界面：视图投影是否真实 GPUI 组件 | **PASS** | `ToolbarView` 为 `Render` 实体，`render` 逐元素投影：分隔符为竖线 `Div`，按钮为 `Div` + 内嵌 `Svg` + 标签 + 分体 chevron 文本 `▾`，tooltip 经 `Interactivity::tooltip` 构造 `TooltipTipView` 实体。未使用静态图片、位图、硬编码截图或 logic-only 假面板。gpui-kit 符号均有既有模块先例（`tree/view.rs:14-17`、`app.rs:28-30`）；`impl<V: Render> From<Entity<V>> for AnyView` 在 gpui-pre 0.3.12 `view.rs:30` 在位。 |
| 2a | 真实界面：主窗 1280×800 截图 blocked 标注是否如实 | **PASS** | `app.rs:645-650` 工具栏槽位当时仍为 T8.1 预留的空 `div().flex().flex_row().w_full()`，未挂入 `ToolbarView`；首轮报告如实记录 EN/ZH 主窗工具栏截图与 tooltip 悬停截图**未生成**，不以静态图冒充；T8.6 合并后的 Xvfb `1280x800x24` 采集命令、fixture 路径、oracle 对照路径与 manifest 登记方式写清；tooltip 基准截图 P0.1 未补采，记 NOT VERIFIED。 |
| 3 | 写域：仅允许文件，未越界 | **PASS** | `git diff --name-only aa764079..5a144482` 仅 5 个文件：`crates/ct-ui/src/toolbar.rs`（新增 615）、`crates/ct-ui/tests/toolbar.rs`（新增 248）、`crates/ct-ui/src/lib.rs`（+1 `pub mod toolbar;`）、`docs/rust/plan/handoff/T8.3.md`、`docs/rust/reports/T8.3.md`。未触碰 `app.rs`/`commands.rs`/`keys.rs`/`config.rs`/`i18n.rs`/`theme.rs`/`shell_state.rs`/`assets/icons/**`/其他 crate/`Cargo.toml`/`Cargo.lock`/`scripts/`/`status.json`/spec/fixtures/既有 Gate 报告/`known-diffs.md`/`decisions.md`/`blockers.md`（路径过滤扫描无命中）。 |
| 3a | 写域：unsafe / 新三方依赖 / 新图标二进制 | **PASS** | 新代码内无 `unsafe`、无 `#[no_mangle]`、无 `extern crate`、无 `include_bytes/include_str`；`Cargo.toml`/`Cargo.lock` diff 为 0；`thiserror`、`gpui-kit` 均为既有依赖；未新增 SVG/PNG/ICO 资产。`#![forbid(unsafe_code)]` 未在新模块解除（测试文件保留）。 |
| 4 | 测试证据：静态计数与报告一致 | **PASS（静态核对；运行结果 NOT RE-VERIFIED）** | 首轮 `tests/toolbar.rs` `#[test]` 共 12 个，与报告清单 12 项一一对应；`crates/ct-ui/src/` 内 `#[test]` 共 122（toolbar.rs 内联测试 0），与报告「lib 122 passed」一致。diff 纯增量，既有断言无删除、无回退。 |
| 4a | 测试证据：全量未跑 / smoke 声明是否诚实 | **PASS（非阻断，条件见 O1）** | 首轮报告如实记录全量 `cargo test -p ct-ui` 未复跑，由 A0 Gate 前补跑；fmt/clippy/smoke exit 0 为报告自述，首轮 NOT RE-VERIFIED。不构成伪造 PASS；Gate 前必须补跑并留日志（O1）。 |
| 5 | 六条完成标准在 T8.3 的适用性 | **PASS（边界成立）** | 标准 1（真实界面可见）：模型 + 视图投影为真实组件；主窗挂载归 T8.6，报告未宣称已集成。标准 2（端到端可操作）：只交付命令 id 上交入口，动作本体/快捷键绑定归 T8.6/M9。标准 3（一致性）：布局/tooltip/图标/快捷键对齐冻结表；i18n catalog 查询归 T8.6，主题变体归 T8.5。标准 4（固定尺寸截图对照）：截图 blocked on T8.6，未冒充对照。标准 5（门禁不降级）：未删断言、未跳失败测试、未放宽阈值。标准 6（禁止 placeholder 进 Gate）：工具栏代码非占位面板。 |

### 2.2 首轮阻断项

无阻断项（BLOCKER = 0）。

### 2.3 首轮非阻断观察项（保留）

- **O1 — 全量 ct-ui 测试未在最终重构后复跑（须 A0 收口）。** 首轮仅静态核对计数；`--lib` 122、
  `--test toolbar`、fmt、clippy、smoke 的 exit 0 均为报告自述。建议 M8 Gate 前由 A0 执行
  `source scripts/m4-env.sh && flock /tmp/ct-cargo.lock cargo test -p ct-ui --offline --locked`，
  留退出码与日志；任一 display-free 套件回归，按根因回到本任务分支处理。与 T8.1 O1 同口径。
- **O2 — 功能键大写归一化根因在 `keys.rs`，toolbar 内为表层兜底。** `keys.rs` `display()` 对
  `f1`–`f12` 落到 `other.to_string()` 输出小写 `f7`；`toolbar.rs` `accelerator_label` 对
  `f`+数字前缀表层上托为 `F7`。`keys.rs` 写域内只读未改；建议 keys 模块统一修复 F1–F12 大写。
- **O3 — 颜色 → Rgba 辅助函数与 `tree/view.rs` 重复（DRY）。** 本地 `rgba(colors, alpha)` 与
  `tree/view.rs:198-205` `color_to_rgba` 同构；后续可上提为 theme 层共享转换函数。不影响正确性。
- **O4 — 上游源码行号引用与本快照存在轻微漂移。** 报告/注释引用 `ct_menu.cc:267` `build_toolbars`；
  快照中该函数在 `ct_menu.cc:664-680`，`ct_main_win.cc:267` 调用它。属文档精度问题，不影响结论。
- **O5 — 敏感性为快照式两档门，细粒度上下文刷新归 T8.6。** `ToolbarSensitivity` 为渲染快照；
  上游随节点上下文/编辑态实时更新 Gio action 使能；Text/Table/Codebox/Link 等细粒度上下文门与
  刷新节奏由 T8.6 接入。
- **O6 — parity 矩阵 3.1 状态滞后于当前代码。** 矩阵 3.1 仍记 `missing` 并描述旧占位文本；
  矩阵更新不在 T8.3 写域，归后续 wave。

## 3. Follow-up 复核（commit `b7059aef`，父 `5a144482`）

### 3.1 复核范围与 diff

`git diff --name-only 5a144482..b7059aef` 共 4 个文件：
`crates/ct-ui/src/toolbar.rs`（+114/−19）、`crates/ct-ui/tests/toolbar.rs`（+83/−3）、
`docs/rust/plan/handoff/T8.3.md`、`docs/rust/reports/T8.3.md`。无 `lib.rs` 本轮变更（首轮 `pub mod
toolbar;` 保留）。

### 3.2 逐维度判定表

| # | 维度 | 判定 | 证据与说明 |
| --- | --- | --- | --- |
| F1 | 按钮是否真正 icon-only（label 仅 tooltip / 缺失图标防御回退） | **PASS** | `button_element`（`toolbar.rs:637-690`）不再渲染可见 label：图标在位时仅挂 `Svg`；`match icon { Some => 图标, None => 回退 button.label }`，缺失图标防御性回退对齐 `toolbars.md` §3（上游无图标回退标签按钮）。上游默认工具栏形态为 `Gtk::ToolbarStyle::TOOLBAR_ICONS`（`ct_main_win.cc:1485`），icon-only 与上游口径一致；tooltip 仍由翻译后 description + 快捷键构成，label 不进入可视行。 |
| F1a | Svg `.text_color(fg)` / `.flex_none()` / 16px 修复是否合理 | **PASS** | Svg 构造链（`:647-651`）：`svg().data(bytes).w(px(16)).h(px(16)).flex_none().text_color(fg)`；chevron（`:687`）同样 `.flex_none().text_color(fg)`。根因核对：gpui-pre 0.3.12 `svg.rs` paint 分支仅在自身 `style.text.color` 为 `Some` 时携带颜色（`svg.rs:150-184`），父级 `Div` 文字色不继承到 Svg；故把 `text_color` 设在 Svg 自身、`flex_none()` 防止 flex 行把图标压零宽，与 handoff 记录的根因一致。按钮容器 `.justify_center()` + `.min_w(px(ICON_PX + 8.0))`（24px 命中区），禁用态前景 alpha 0.40 口径不变。 |
| F2 | `from_registry_localized` 翻译 / 缺译回退 / 兼容保留 | **PASS** | 新增 `from_registry_localized(registry, i18n: &I18n, sensitivity, show_tooltips)`（`:363-370`），与 `from_registry`（`:352-358`）共用私有 `build(..., i18n: Option<&I18n>)`（`:372-402`）；`from_registry` 行为不变（英文 msgid），兼容保留。`resolve_button`（`:493-509`）：label/description 经 `I18n::tr` 翻译；`I18n::tr` 缺译回退 msgid（`i18n.rs:322-330` `translate` 缺条目/空译文回退 msgid）。tooltip 基于翻译后 description 拼接快捷键（`resolve_tooltip` `:477-491`）。测试核对：zh_CN 下 `tree_add_node` tooltip 含中文描述 + `(Ctrl+N)`，label 因注册表已剥离 mnemonic、po 中无剥离形态条目而回退 `Add Node...`；`ct_save` tooltip = `保存文件 (Ctrl+S)`；en locale 保持 `Save File (Ctrl+S)`（`tests/toolbar.rs:252-279`、`281-297`）。po 条目在位：`Save File`→`保存文件`、`Add a Node having the same Parent...`→中文（`zh_CN.po:1353-1355, 2013-2015`）。 |
| F3 | `apply_availability` / `set_availability` 禁用态、AND 语义、无假处理器 | **PASS** | 模型层 `apply_availability<F: Fn(&str) -> bool>`（`:410-416`）：`button.enabled = button.enabled && predicate(id)`，与基础敏感性 AND，谓词不能把基础禁用按钮放开。视图层 `AvailabilityPredicate = Arc<dyn Fn(&str) -> bool + 'static>`（`:536`），`set_availability`（`:566`）注入；`is_enabled`（`:577-579`）= `button.enabled && 谓词`；点击回调仅在 `enabled` 时挂接（`button_element` 内 `if enabled { …on_click… }`），禁用态不挂点击。`activate` 仍只上交命令 id，无动作本体、无命令注册、无假处理器；未知 id 构造期 `UnknownCommand` 路径不变。测试：谓词禁用 `ct_save`；AND 语义下谓词 `|_| true|` 无法放开无文档基础禁用项（`tests/toolbar.rs:299-326`）。 |
| F4 | 写域 / unsafe / 新依赖 / 新资产 | **PASS** | 4 个变更文件均在允许范围；未触碰 `app.rs`/`commands.rs`/`keys.rs`/`config.rs`/`theme.rs`/`shell_state.rs`/`assets/icons/**`/其他 crate/`Cargo.toml`/`Cargo.lock`/`scripts/`/`status.json`/spec/fixtures/既有报告。`i18n.rs` 仅只读引用（`use crate::i18n::I18n`）。新代码无 `unsafe`/`no_mangle`/`extern crate`/`include_bytes/include_str`；无新增三方依赖；未新增图标二进制。`#![forbid(unsafe_code)]` 保留（测试文件 `tests/toolbar.rs:10`）。 |
| F5 | 测试计数与报告一致 | **PASS（静态核对；运行结果 NOT RE-VERIFIED）** | `tests/toolbar.rs` `#[test]` 共 15 个（首轮 12 + 本轮 3：`localized_model_translates_description_and_falls_back_label`、`localized_en_locale_keeps_english_msgid`、`availability_predicate_restricts_enabled_buttons`），与报告 §10.3 清单一一对应；`crates/ct-ui/src/` 内联 `#[test]` 仍为 122，与报告「lib 122 / toolbar 15」一致。diff 纯增量，首轮 12 项断言无删除。 |
| F6 | 截图证据是否如实标注 | **PASS（观察项 O10）** | 报告 §10.5 如实记录：本轮未在独立入口重渲主窗，复测截图待 T8.6 重新集成后按 §6 命令核对图标可见、无文字溢出、分体 chevron 在位；T8.6 基线截图 `out/ui-baseline/rustct/T8.6-main-1280x800-en.png`（预修复态，工具栏行可见图标字形与一处黑块）在位，作为本轮问题来源证据；未在本轮把未复测截图表述为已通过视觉对照。 |

### 3.3 Follow-up 阻断项

无阻断项（BLOCKER = 0）。

### 3.4 Follow-up 非阻断观察项

- **O7 — label 本地化查找使用 mnemonic 剥离后的 msgid，zh 标签可能回退英文。**
  现状：注册表 label 已剥离 `_`（如 `Add _Node...` → `Add Node...`），而 po 目录按上游带 `_` 形态
  登记；`tr("Add Node...")` 查不到条目即回退英文。description 翻译链路在位（tooltip 中文可出）。
  建议 T8.6 i18n 接线时统一 msgid 形态（保留/剥离在同一层处理），使标签与描述共用同一 catalog 键；
  不阻断本轮，handoff 已将 ShellApp 传入 `&I18n` 留作 T8.6 接入点。
- **O8 — 模型层与视图层可用性谓词重复，AND 幂等但谓词会被求值两次。**
  `apply_availability` 改写模型 `enabled`，`set_availability` 在视图渲染时再 AND 一次；两层同时
  接线时同一谓词对每按钮求值两次。语义幂等、无正确性问题；后续可二选一收口（建议保留视图层
  实时谓词，模型层供 display-free 测试/快照断言）。
- **O9 — 新增 GPUI 方法 `min_w` / `justify_center` 编译期未复跑。**
  本轮未编译；`justify_center`、`flex_none`、`text_color`、`w/h` 在 gpui-pre 0.3.12 `styled.rs`
  与 `svg.rs` 在位，`min_w` 有 gpui-pre 示例 `examples/anchor.rs:161` 先例。类型正确性以 Gate 前
  cargo 编译 / clippy 为准；报告 §10.4 clippy exit 0 为自述结果，NOT RE-VERIFIED。
- **O10 — 复测截图仍待 T8.6 重新集成。**
  icon-only 16px 可见性、无文字溢出、分体 chevron、EN/ZH 本地化 tooltip 悬停的真实主窗对照，
  须 T8.6 挂载后按任务卡 §真实界面与固定尺寸截图对照要求补采；tooltip 基准截图 P0.1 未补采项
  延续 NOT VERIFIED。

### 3.5 证据哈希（`sha256sum`，worktree `b7059aef`）

| 文件 / 提交 | SHA-256 |
| --- | --- |
| `crates/ct-ui/src/toolbar.rs` | `ffe3fdeab9f3ab86a2b5575eb6760e29d2f679388172391652cc65a37b123229` |
| `crates/ct-ui/tests/toolbar.rs` | `67ca47a5ec52c91f4d4e8e66f65ac5a8c1058982d747a2609802133e25fbb3f9` |
| `crates/ct-ui/src/lib.rs`（首轮导出，本轮未变） | `664709719fa463c03b8ef33df90a0b265cb5409a37b9d0039b2fab5a8f532a45` |
| Follow-up commit | `b7059aef1b20ef33bea9f48af429c84fef7865ee` |
| 首轮 commit | `5a14448230bf41260e1807bf0ec16e5c24444865` |
| 基线 commit | `aa764079bec52c8a020f7c7707582432b67a2dcb` |

主仓库 `reimpl` HEAD 下 `toolbar.rs` / `tests/toolbar.rs` 与 `b7059aef` 无 diff（`git diff
b7059aef HEAD -- <两文件>` 为空）。

### 3.6 未复跑 / 未验证项（NOT RE-VERIFIED）

- `cargo test -p ct-ui --lib`（122）、`--test toolbar`（15）、全量 `cargo test -p ct-ui`、
  `cargo fmt --check`、`cargo clippy --all-targets -D warnings`、`smoke.sh`：本轮未执行，结论基于
  静态代码/计数与报告自述；计数与报告声明一致（§3.2 F5）。
- 编译期类型检查：本轮未编译；gpui-kit/gpui-pre 符号、`min_w`/`justify_center`、tooltip 闭包
  签名、`I18n::tr`/`StdEnv` 路径均按依赖源码与既有先例静态核对，类型正确性以 Gate 前 cargo
  编译为准。
- 真实 GUI 视觉走查、EN/ZH/tooltip 截图与 oracle 并排像素比对：未执行（待 T8.6 重新集成后补采）。

## 4. 核对命令记录

```bash
git -C <worktree> rev-parse HEAD                        # b7059aef1b20ef33bea9f48af429c84fef7865ee
git -C <worktree> diff --name-only 5a144482 HEAD
git -C <worktree> diff --stat 5a144482 HEAD
git -C <worktree> status --short                       # 空（worktree 干净）
git merge-base --is-ancestor b7059aef <reimpl HEAD>     # 已并入
grep -rn '#\[test\]' crates/ct-ui/src/ crates/ct-ui/tests/
sha256sum crates/ct-ui/src/toolbar.rs crates/ct-ui/tests/toolbar.rs crates/ct-ui/src/lib.rs
# 静态比对：po 条目 ↔ 测试断言；gpui-pre svg.rs paint color 分支；styled.rs 方法在位
```

本复核报告工作区修改未暂存、未 git add/commit；报告文件自身 SHA-256 随交付回复给出。
