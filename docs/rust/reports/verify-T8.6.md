# verify-T8.6 — 独立复核记录（C/AV 只读复核）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；本轮为**单轮聚焦、只读静态复核**，
  未编译、未运行 cargo test / fmt / clippy / smoke，未启动 Xvfb/openbox/ct-ui，
  未修改任何业务代码、worktree 文件、`status.json`、既有报告、任务卡或 spec；
  本报告保持 untracked，未 `git add`。
- 复核对象（主仓库 `reimpl`，HEAD `e37681a8`）：
  - 复核 commit：`ef2e43c51c03e28a1e3b6dfccf8b777affd26d0e`（短 `ef2e43c5`，写域修正：
    main.rs 还原、焦点逻辑移入 app.rs）；已合并进 reimpl 的 merge `e37681a816ad6342a5f39ad321c9da5e5a9e6174`（短 `e37681a8`）。
  - 提交链：首版 `344c70a2f797ba4209cd526e1db9231c65de020b`（`344c70a2`）→
    follow1 `7b7803d90a6a5fdc91884e3e0c592d0a01eb057f`（`7b7803d9`）→
    最终集成 `c15c32da73b485f100af83d6fb7b276b394bc058`（`c15c32da`）→
    写域修正 `ef2e43c5` → merge `e37681a8`。
  - 基线：`3c0a4c8d90f9f69ca7cdf5e2603e66177cbc27bc`（短 `3c0a4c8d`，T8.7 follow-up
    合并点；首版与 follow1 已在基线内）。worker diff 口径：`git diff 3c0a4c8d..e37681a8`。
- 任务卡：`docs/rust/plan/tasks/T8.6.md`；交接：`docs/rust/plan/handoff/T8.6.md`；
  实现报告：`docs/rust/reports/T8.6.md`。
- 复核口径：任务卡「写域（严格隔离）」「验收命令 / 检查」「真实界面与固定尺寸截图对照要求」
  「真实交互证据」「禁止 / 边界」节；计划 §17.1 六条完成标准、§17.4 M8 T8.6 行。
  未复跑的命令记 NOT RE-VERIFIED（静态核对），不冒充已执行。

## 1. 结论

**PASS WITH NOTES（通过，附观察项；无阻断项）。**

T8.6 在 `wiring.rs` 建立菜单激活 / 工具栏点击 / 快捷键按下三条路径共用的 `CommandRouter`，
按 Ready / Pending / Unknown 分类并叠加文档/只读门禁；`app.rs` 收口挂载菜单栏、工具栏、
状态栏、标题、i18n 与 T8.7 命令面板 overlay，激活统一回 `ShellApp::dispatch`。静态核对：
写域干净（main.rs 相对基线零 diff，焦点逻辑全部落在 app.rs），无 `unsafe`、无新三方依赖、
无占位/假处理器；`READY_IDS` 共 6 项（含 `command_palette`），可用性投影、回调、
deferred overlay（priority 2）、根按键转发、首帧一次性焦点均与交接/报告描述一致；
headless 测试计数静态核对一致（`command_wiring` 13、lib 129、shell 8）。

9 张 1280×800 帧（T8.6 三帧 + T8.7 六帧）SHA-256 与 `manifest.sha256` 逐项核对 OK，
画面观察与报告 §9.3 走查表一致；鼠标点击 / 菜单展开 / tooltip 悬停已诚实标注 NOT VERIFIED，
未冒充 PASS。

**Gate 前置条件（非本任务代码缺陷，但 M8 Gate 前必须闭环）**：最终集成态全量
`cargo test -p ct-ui --offline --locked` 未跑完（timeout 124，停留在编译/链接阶段），
历史 292 passed 为 follow1 态结果，不构成最终态回归证据（O1）。

## 2. 逐维度复核表

| # | 维度 | 判定 | 证据与说明 |
| --- | --- | --- | --- |
| 1 | 写域：worker diff 仅触碰允许文件；main.rs 还原基线；无越域改动 | **PASS** | 见 §2.1。`git diff --name-status 3c0a4c8d..e37681a8` 仅 5 个文件（app.rs、wiring.rs、command_wiring.rs、handoff、报告）；main.rs / keys.rs / lib.rs / commands.rs / Cargo.* / scripts / status.json / spec / fixtures / 其他视图组件 diff 为 0。 |
| 2 | 安全：无 unsafe、无新三方依赖、无 placeholder/假处理器/假日志 | **PASS** | 见 §2.8。`#![forbid(unsafe_code)]` 在 lib.rs/main.rs 及各测试二进制在位；生产路径无 `unsafe` 块；无 `todo!`/`unimplemented!`/`panic!`/`unreachable!`；Pending 项只进告警消息，不挂假处理器。 |
| 3 | wiring.rs：CommandRouter / READY_IDS(6) / Availability / is_ready 语义与测试 | **PASS** | 见 §2.2。Ready 集合含 `command_palette`；`is_ready` 只反映后端就绪态不叠门禁；`availability`/`classify` 在 Ready 上叠加文档/只读门禁；wiring.rs 内 7 个单测 + command_wiring.rs 13 个 headless 断言覆盖。 |
| 4 | app.rs 挂载：MenuBar/Toolbar/Title/StatusBar/I18n/PaletteView 构造、可用性投影、回调、打开/reset、deferred overlay、根转发、Esc 恢复 | **PASS** | 见 §2.3。模型单一来源自注册表；Availability→PaletteRowState 映射闭环；激活回 `dispatch`、关闭置 `palette_open=false`；`command_palette` 分支打开 + reset + notify；overlay deferred priority 2 列于根 children 末尾，不推主布局。 |
| 5 | 焦点修复：Focusable + track_focus + initial_focus_applied 首帧一次性 focus；重复抢焦点/窗口切换关闭风险 | **PASS（静态；运行期 NOT RE-VERIFIED）** | 见 §2.4。标志位保证后续帧不再 `window.focus`；焦点句柄/跟踪/实现均在 app.rs；main.rs 无 focus 调用。头less 测试不构造 ShellApp 实体，焦点链路仅静态 + 报告帧链佐证。 |
| 6 | 按键转发与 keys.rs：from_parts 映射、F12 / Ctrl+Shift+P / F9 / Ctrl+S 绑定往返 | **PASS（静态核对）** | 见 §2.5。`from_parts` 四修饰符 + key 归一化小写；注册表加速器与四命令 id 静态往返一致；面板打开期根处理器优先转发后 return。 |
| 7 | 测试计数与报告声称 | **PASS（静态计数一致；运行结果 NOT RE-VERIFIED）** | 见 §2.6。静态计数：command_wiring 13、lib 129、shell 8，与报告 §9.2/§9.6 一致；报告旧章节残留 12 的陈旧计数（O3）。 |
| 8 | 真实交互证据与截图哈希；NOT VERIFIED 诚实性 | **PASS（部分 NOT VERIFIED）** | 见 §2.7。9 帧 sha256 与 manifest 全部 OK、1280×800；鼠标/菜单展开/tooltip 诚实登记；Esc 帧未入库（O9）。 |
| 9 | 未决项识别与阻断/观察判定 | **无阻断；10 条观察项（O1–O10）** | 见 §3、§4。 |

### 2.1 提交链与写域扫描（`3c0a4c8d..e37681a8`）

`git diff --name-only 3c0a4c8d e37681a8`：

| 文件 | 状态 | 归属 |
| --- | --- | --- |
| `crates/ct-ui/src/app.rs` | M（+102/−7 量级） | T8.6 写域（接线收口挂载） |
| `crates/ct-ui/src/wiring.rs` | M（+3 净增） | T8.6 写域（新建，基线内已含主体） |
| `crates/ct-ui/tests/command_wiring.rs` | M（+55 净增） | T8.6 写域（新建集成测试） |
| `docs/rust/plan/handoff/T8.6.md` | M | T8.6 交付文档 |
| `docs/rust/reports/T8.6.md` | M | T8.6 交付文档 |

- **main.rs 还原核对**：`git diff 3c0a4c8d e37681a8 -- crates/ct-ui/src/main.rs` 为空（零 diff）。
  提交链复核：`c15c32da` 曾越域在 main.rs 开窗闭包内加 `window.focus(&shell.focus_handle(cx), cx)`
  并引入 `Focusable` import；`ef2e43c5` 将该改动整体还原（`window.focus` 调用删除、
  `Focusable` import 删除、闭包恢复为 `|_window, cx|`）。最终 main.rs 与基线逐字节一致。
- **keys.rs / lib.rs / commands.rs**：相对基线 diff 为 0。`from_parts` 与 `pub mod wiring;`
  均在基线内（首版/前序合并已入库），不属于本轮 worker 改动。
- **越域文件扫描**：`Cargo.toml`、`Cargo.lock`、`scripts/**`、`status.json`、
  `known-diffs.md`、`decisions.md`、`blockers.md`、`spec/`、`fixtures/`、
  `theme.rs`、`i18n.rs`、`statusbar.rs`、`tree/`、`menu_bar.rs`、`toolbar.rs`、
  `title_bar.rs`、`shell_state.rs`、`palette_view.rs`、`command_palette.rs` 在本轮 diff 中
  **均未出现**。
- 工作区另有其他 agent 的未提交改动（`verify-T8.2.md`、`verify-T8.3.md`  modified、
  `verify-T8.7.md` untracked），与 T8.6 提交链无关，本轮未触碰。

### 2.2 wiring.rs 语义与测试（`crates/ct-ui/src/wiring.rs`）

| 口径 | 实现位置 | 核对结论 |
| --- | --- | --- |
| Ready 集合 | `READY_IDS: &[&str]`（wiring.rs:105-112） | 共 6 项：`toggle_show_tree`、`toggle_show_menubar`、`toggle_show_toolbar`、`toggle_show_statusbar`、`ct_save`、`command_palette`；含命令面板，与 handoff §10.1 一致。 |
| 后端状态分类 | `backend_state`（:160-166） | 注册表无 → `Unknown`；在 Ready 集 → `Ready`；其余 → `Pending`。 |
| 就绪谓词 | `is_ready`（:174-176） | 仅判 `backend_state == Ready`，**不叠加**运行期门禁；作为菜单/工具栏可用性谓词注入，门禁仍由模型快照与 dispatch 复核。语义与 handoff §「is_ready」一致。 |
| 可用性门禁 | `availability` / `gate_ok`（:179-198） | Ready 上叠加：Global 或 `document_open`；`!editable` 或 `node_editable`；通过 → `Enabled`，否则 `Disabled`；Pending/Unknown 直通。 |
| 分发分类 | `classify`（:216-228） | Enabled → `Executed`；Ready 门禁失败 → `SkippedUnavailable`；在册未落地 → `SkippedPending`；未知 id → `SkippedUnknown`。 |
| 快捷键反查 | `lookup_binding`（:201-203） | 委托注册表；`shortcut_conflicts`（:235-250）按展示标签聚合，>1 id 判冲突，内置表应为空集。 |
| 快照同步 | `set_sensitivity` / `sensitivity`（:145-152） | 运行期快照可更新；`RuntimeSensitivity` 由 `ToolbarSensitivity` 直接转换（:41-48），保证三入口同一门禁。 |

- wiring.rs 内 `#[test]` 7 个：ready id 在册且 Ready、非 Ready 全部 Pending、Unknown 分类、
  文档/只读门禁三段、Global 开关无文档 Enabled、Ctrl+S 往返、内置表零冲突。
- 未发现把 Pending/Unknown id 映射到后端钩子的代码路径；未落地命令在分发层只产生告警消息。

### 2.3 app.rs 挂载核对（`crates/ct-ui/src/app.rs`）

| 挂载点 | 位置（diff 后行号） | 核对结论 |
| --- | --- | --- |
| I18n 构造 | app.rs:258-260 | 环境解析，失败回退 en identity catalog；失败即 panic（既有兜底语义，非本轮新增）。 |
| 菜单模型/sink/可用性 | app.rs:269-278 | `MenuModel::build(registry, &i18n)`；`ShellMenuSink` 把 id 入队；可用性谓词 = Ready 集包含判定；`MenuBarView::new_with_availability`。 |
| 工具栏模型/可用性/激活 | app.rs:280-303 | `ToolbarModel::from_registry_localized`；模型层 `apply_availability` + 视图层 `set_availability` 同一 Ready 判定；`set_on_activate` 回调 `app.dispatch(command_id, cx)`。 |
| 面板模型/视图/回调 | app.rs:310-327 | `PaletteModel::from_registry(router.registry())` 单一来源；`PaletteView::new(model, colors, i18n.clone())`；可用性闭包把 `Availability` 逐项映射 `PaletteRowState::{Enabled,Disabled,Pending,Unknown}`；激活回调回 `dispatch`；关闭回调置 `palette_open = false`。 |
| 唯一分发入口 | `dispatch`（app.rs:443-464） | 先 `router.classify`；仅 `Executed` 进 `dispatch_ready`；Pending/Unavailable/Unknown 分别告警/报错并 notify。 |
| 打开面板钩子 | `dispatch_ready` `command_palette` 臂（app.rs:490-496） | `palette_open = true` → `palette.update(|v, cx| v.reset(cx))` 清框 → `cx.notify()`；`dispatch_ready` 末尾统一 `refresh_sensitivity()`。 |
| 标题/状态栏 | app.rs:934-1006 | 标题经 `compose_title` 派生，变化时 `set_window_title`；状态栏节点信息走 `node_info_text_localized`，标记前缀/最新消息在既有投影上拼接。 |
| Overlay 层级 | app.rs:1051-1055, 1069 | `deferred(palette).with_priority(2)`；根 children 顺序 menu_bar → toolbar → body → statusbar → palette_overlay；deferred 绘制不推移主布局，优先级高于 T8.2 菜单弹层 priority 1（menu_bar.rs:1513）。 |
| 根按键转发 | app.rs:1019-1046 | `palette_open` 且实体存在时优先 `palette.handle_key(event, window, cx)` 并 `return`；否则 `KeyBinding::from_parts` → 注册表反查 → `dispatch`。 |

- **Availability 投影闭环**：`AvailabilityCheck` 类型为 `Arc<dyn Fn(&str) -> PaletteRowState + Send + Sync>`（command_palette.rs:50）；app.rs 闭包返回类型匹配，无跨持 `&self.router`（用 `router.clone()` 快照，app.rs:314）。
- **激活隔离**：面板侧 `activate_selected` / `activate_by_id` 复核 `is_enabled()`，非 Enabled 行不触发回调；Pending 行不挂假处理器。
- **菜单 sink 排空**：`ShellMenuSink::dispatch` 无 GPUI 上下文，仅入队；`render` 开头 `drain_pending` 以活上下文排空分发（app.rs:120-130, 430-438），与报告 §4 一致。

### 2.4 焦点修复核对

| 要素 | 位置 | 核对结论 |
| --- | --- | --- |
| FocusHandle | `focus_handle: FocusHandle`（app.rs:154）；构造期 `cx.focus_handle()`（app.rs:198） | 句柄实体归属 ShellApp。 |
| Focusable 实现 | app.rs:913-917 | `fn focus_handle(&self, _cx) -> FocusHandle` 返回句柄克隆；未新增其他 trait 方法。 |
| 根跟踪焦点 | `div().track_focus(&self.focus_handle)`（app.rs:1018） | 根 div 挂在焦点句柄上，按键沿聚焦元素祖先链可达。 |
| 一次性首帧 focus | `initial_focus_applied: bool`（app.rs:157）；render 首帧置位并 `window.focus(&self.focus_handle, cx)`（app.rs:929-932） | 标志位在 ShellApp 状态内；首次 render 后置 true，后续帧直接跳过，**不会每帧抢焦点**。 |
| main.rs 边界 | main.rs diff 为空（§2.1） | 开窗闭包无 `window.focus`、无 `Focusable` import；焦点逻辑全部在 app.rs 写域内。 |

- **重复抢焦点风险**：静态上标志位保证只聚焦一次；render 重入（notify 触发的后续帧）不重复调用 `window.focus`。
- **窗口切换/关闭**：未实现焦点句柄释放/解绑逻辑，沿用 GPUI 默认行为；本轮禁止编译与实窗运行，关闭/失焦路径 NOT RE-VERIFIED。头less 测试（shell.rs、shell_wiring.rs）不构造 GPUI 实体，焦点链路无 headless 断言覆盖，运行期正确性以报告帧链（F12、Ctrl+Shift+P、type/Enter/Esc 真实触达）与 Gate 回归为准。
- 未见 `Switchable` 类型/特征出现在 ct-ui 源码中（grep 无命中）；视图显隐由 `ShellState` 可见性标志 + render 条件分支实现。

### 2.5 按键转发与 keys.rs

- **`KeyBinding::from_parts`**（keys.rs:115-127）：`(control, shift, alt, meta, key)` 构造，key `to_ascii_lowercase()`，与 `parse` 归一化口径一致。
- **app.rs 修饰符映射**（app.rs:1031-1037）：`control`、`shift`、`alt`、`platform` 依次传入；GPUI `Modifiers` 字段为 `control/alt/shift/platform/function`（gpui-pre 0.3.12 `platform/keystroke.rs:492-512`），`platform` 即 Linux super/meta，映射到 `KeyBinding.meta`，语义对应。
- **绑定往返（静态，注册表 commands.rs）**：

| 命令 id | 加速器 | 注册表位置 | 往返核对 |
| --- | --- | --- | --- |
| `ct_save` | `<control>s` | commands.rs:268-275 | 往返一致；Document + editable 门禁 |
| `toggle_show_tree` | `F9` | commands.rs:1425-1432 | 往返一致；Global |
| `toggle_show_menubar` | `F12` | commands.rs:1435-1442 | 往返一致；Global |
| `command_palette` | `<control><shift>p` | commands.rs:1062-1070 | 往返一致；Global、非 editable |
| `toggle_show_toolbar` / `toggle_show_statusbar` | None（无加速器） | commands.rs:1445-1454 | 无绑定，经菜单/面板/工具栏入口 |

- 集成测试 `accelerator_round_trips_to_same_id`（command_wiring.rs:351-366）覆盖上述四组往返。
- **转发边界观察**：面板打开期间根处理器无条件 `return`；`PaletteView::handle_key` 对 Ctrl/Alt/Platform/Function 组合键早退（palette_view.rs:163-169），即面板打开时组合键不会回到壳层反查（详见 O2）。

### 2.6 测试计数核对（静态）

| 套件 | 报告 §9.2/§9.6 声称 | 静态计数（`grep -c "#[test]"`） | 判定 |
| --- | --- | --- | --- |
| `--test command_wiring` | 13 passed / 0 failed | 13 | 一致 |
| `--lib` | 129 passed / 0 failed | 129（src 内 `#[test]` 合计） | 一致 |
| `--test shell` | 8 passed / 0 failed | 8 | 一致 |
| `--test menu_bar` | 11 | 11 | 一致 |
| `--test toolbar` | 15 | 15 | 一致 |
| `--test statusbar_title` | 24 | 24 | 一致 |
| `--test statusbar_navigation` | 11 | 11 | 一致 |
| `--test command_palette_i18n` | 17 | 17 | 一致 |
| `--test i18n` | 14 | 14 | 一致 |
| 其余二进制（find_dialog/import_export/multi_node/shell_wiring/terminal_panel/theme_assets/tree_model/tree_perf） | §5 清单 | 6/12/23/5/5/8/8/1 | 与 §5 清单一致 |

- 声明命令（`--offline --locked`、`fmt --check`、`clippy --all-targets -D warnings`、smoke.sh）与任务卡验收命令对应；**本轮均未复跑**（NOT RE-VERIFIED），计数一致不等于运行通过。
- 报告内部陈旧计数：§5 表、§6.1、§3 交付文件说明仍写 `command_wiring` 12 passed / 12 个断言；最终态代码实为 13（O3）。

### 2.7 截图与 manifest 核对（`out/ui-baseline/rustct/`，不入库）

`sha256sum -c out/ui-baseline/rustct/manifest.sha256` 全部 OK；9 张 T8.6/T8.7 帧均为 1280×800 PNG。

| 文件 | 字节 | SHA-256（manifest/磁盘实测一致） | 画面观察核对 |
| --- | --- | --- | --- |
| `T8.6-main-1280x800-en.png` | 45083 | `a3fdca52e730cd7508fb879b19ee38a169471378241cabee656c43b874a1e996` | EN 主窗：菜单栏 File/Edit/Insert/Format/Tools/Tree/Search/View/Bookmarks/Help；icon-only 工具栏；树侧栏 + 编辑区；状态栏底部可见；标题含文档名/目录/品牌。 |
| `T8.6-main-1280x800-zh.png` | 53370 | `e1b92fbfafdfdc0441d20cdd0bfccdcc74a1bb4537757a424ab5be39f1959098` | zh_CN：菜单栏  文件(F)/编辑(E)/插入(I)/格式化(o)/工具(I)/树型(T)/搜索(S)/查看(V)/书签(B)/帮助(H)；工具栏 icon-only；状态栏中文。 |
| `T8.6-toggle-menubar-1280x800-en.png` | 41103 | `f208bc72610f96a8521b9702c344ac08c071a8554356542eb43d0f498bda0fb5` | F12 后菜单栏整行消失，工具栏保留，状态栏可见；标题后缀 `Show Menubar: F12`。与 §9.3 走查表一致。 |
| `T8.7-palette-1280x800-en.png` | 114003 | `efcc6357264e7f9ecf5d51dbd7edcd21063dc3004abc68e1458e3a99f35612de` | Ctrl+Shift+P 打开：占位 `Type a command to search…`；全量注册表行，标签/分类/加速器；`Save File`（ct_save）Enabled 无 `(not implemented)`，其余 Pending 降透明度并标注。 |
| `T8.7-palette-filter-save-1280x800-en.png` | 56285 | `3c6c8d0f07265cd2b95b8588e8fcc0cf736c8ab29b4f17bfc73f457943464125` | 输入 `save`：收敛为 Save File（Enabled，Ctrl+S，选中）、Save and Vacuum、Save As...（Pending，not implemented）。 |
| `T8.7-palette-activated-1280x800-en.png` | 33821 | `2cff7c67df9c04cfc1a66ae25b09ee9a6f0c78dbca7e984652523d5e34e00998` | Enter 激活 `toggle_show_statusbar`：面板关闭，状态栏隐藏，菜单栏/工具栏保留。 |
| `T8.7-palette-1280x800-zh.png` | 127478 | `9a40901f96bd29eda667a5d30a939aa03a0b72107bbda8ecd1e03161a3d3a48a` | zh_CN 打开：菜单中文；面板分类部分命中目录，其余 label 回退英文。 |
| `T8.7-palette-filter-statusbar-1280x800-zh.png` | 58192 | `7a34aea8dc7fc71d0222039f80fb4049b8d41d8f17c555b260d9b6717b843b38` | 英文 query `statusbar`：单行 `Show/Hide Statusbar`，分类 `视图`，选中；按英文 msgid 子串命中。 |
| `T8.7-palette-activated-1280x800-zh.png` | 39230 | `25cacdd060749b5ff117b2aaea6a0b36406ba7ea8c6114989c180ff6ec261e6a` | Enter 激活后：面板关闭，状态栏隐藏，菜单/工具栏保留。 |

- manifest 复现命令：Xvfb `:98 1280x800x24` + openbox，`xdotool key ctrl+shift+p` /
  `xdotool type <query>` / `Return` / `Escape`，`import -window root` 截根窗；交互证据一律走键盘路径。
- **诚实性核对**：报告 §9.5 / handoff §10.5 明确登记鼠标 NOT VERIFIED（gpui-pre-linux 0.3.12
  在 Xvfb 下 XTest 不产生 XI2 `ButtonPress`，xev 未捕获按钮事件）；菜单下拉展开、子菜单、
  tooltip 悬停未采集帧；未在报告中冒充 PASS。旧 NOT VERIFIED 帧未保留在 manifest。

### 2.8 安全 / 占位处理器扫描

- `crates/ct-ui/src/lib.rs:26`、`main.rs:17`、`tests/command_wiring.rs:14` 均有 `#![forbid(unsafe_code)]`。
- `grep -nE "unsafe" crates/ct-ui/src crates/ct-ui/tests`：命中仅为 forbid 属性与测试内
  “无 unsafe”断言串（command_palette.rs、prefs/tests.rs），**生产路径无 `unsafe` 块**。
- `grep -nE "todo!|unimplemented!|panic!|unreachable!" app.rs wiring.rs`：无命中。
- 无 `Cargo.toml` / `Cargo.lock` 改动，无新三方依赖；`Cargo.lock` diff 为空。
- 未落地命令：菜单/工具栏/面板三入口均置灰或降透明度；分发路径只记录 warning/error 消息，
  未挂假处理器、假日志或 `logic-only` 冒充已接线。

## 3. 阻断项（BLOCKER = 0）

无。代码静态结构、写域、门禁隔离与证据哈希均不构成阻断。

## 4. 非阻断观察项（Non-blocking observations）

- **O1 — 最终集成态全量 ct-ui 测试未复跑（M8 Gate 前必须闭环）。** 现状：`cargo test -p ct-ui --offline --locked`
  在 T8.6 最终集成态两次尝试（`/tmp/ct-ui-fulltest-T8.7-followup.log`、`/tmp/ct-ui-fulltest-m8-final.log`）
  均只留 `Compiling ct-ui` 一行，无 `test result` 块；报告 §9.2 如实登记 timeout 124、未伪造 PASS。
  历史 292 passed（`/tmp/ct-ui-fulltest-T8.6-followup.log`，18 个 test result 块合计 292）为 follow1 态，
  不代表最终态。建议：M8 Gate 前由 A0 在最终 reimpl 态串行跑全量并留存退出码与日志；任一 display-free
  套件回归，按根因回 T8.6 分支处理。任务卡 §47 把全量 `cargo test -p ct-ui` 列为验收命令，该证据缺口在 Gate 前不能跳过。

- **O2 — 面板打开期间组合键被吞掉，无壳层回退。** 现状：根 `on_key_down` 在 `palette_open` 时
  无条件 `palette.handle_key(...)` 后 `return`；`handle_key` 对 Ctrl/Alt/Platform/Function 组合键早退
  （palette_view.rs:163-169），不回传壳层。后果：面板打开时再次按 `Ctrl+Shift+P` 不能关闭/切换面板，
  其他壳层组合快捷键也不可达。建议：面板内把组合键回传壳层分发，或为 `command_palette` 增加 toggle 语义。

- **O3 — 报告旧章节残留陈旧测试计数与旧快照哈希。** 现状：T8.6.md §5 表（12 passed）、§6.1（12 个）、
  §3（12 个断言）仍为 follow1 口径；§6 正文内嵌帧哈希/字节（`a751479…` 49258 B、`9504d9a…` 56619 B）
  与当前 manifest/磁盘（`a3fdca52…` 45083 B、`e1b92fbf…` 53370 B，A0 重采后）不一致；现行权威值为 §9.4 表与 §7 补记。
  属文档回填项，不影响代码判定；建议 Gate 前把旧章节计数/哈希同步到最终态口径。

- **O4 — 菜单/工具栏可用性谓词为启动快照，不随文档/节点选择实时刷新。** 现状：谓词只判后端 Ready 集；
  运行期文档/只读门禁由 `dispatch` 复核。文档打开/只读切换后，`ToolbarView` 无模型更新 API，
  菜单项逐项置灰沿用 T8.2 follow-up。建议后续波次补可用性实时刷新通路（handoff Unresolved 已登记）。

- **O5 — 面板中文过滤按英文 msgid/label 子串匹配。** 现状：zh_CN 下输入中文标签（如“状态栏”）未命中，
  英文 query `statusbar` 命中英文 label；占位串、部分标签/分类缺译回退英文 msgid。归后续 i18n 波次（沿用 OBS-02）。

- **O6 — 面板无滚动视口、IME 组合输入、剪贴板粘贴、右键编辑菜单；编辑器/树原生焦点未接管。** 现状：
  搜索框经 `key_char` 接收文本，全量注册表行直出未接滚动视口；后续文本控件/滚动组件波次补齐（handoff §10.5、T8.7 O7 同口径）。

- **O7 — c15c32da 曾越域修改 main.rs，已由 ef2e43c5 还原。** 历史偏差记录在案：越域内容为开窗后
  `window.focus` + `Focusable` import；最终 main.rs 与基线 `3c0a4c8d` 零 diff，焦点逻辑全部移入 app.rs。
  建议后续 A0 集成在合并前跑一次 `git diff <基线> -- <禁止文件>` 把关。

- **O8 — 鼠标点击 / 菜单展开 / 子菜单 / tooltip 悬停 NOT VERIFIED。** 现状：gpui-pre-linux 0.3.12 + Xvfb
  基线 XTest 注入不产生 XI2 `ButtonPress`；报告已诚实登记（§9.5、handoff §10.5），未冒充 PASS。
  菜单 deferred 覆盖层正确性由模型测试 + 静态核对覆盖；桌面/真机环境复核留待 A0。

- **O9 — Esc 关闭帧未入库。** 现状：Esc → `close` 回调路径在 `handle_key`/`close()` 静态可读，
  报告 §9.3 记录 Esc 临时帧（`/tmp/ct87-palette-esc.png`）未进 manifest；Esc 后壳层快捷键恢复仅静态核对。
  建议 A0 补采 Esc 帧（打开 → Esc → 面板关闭、主窗恢复）并入 manifest。

- **O10 — 命令面板目录键 `_` 前缀缺口（沿用 OBS-02）。** 现状：注册表 label 去助记符后与部分 `_` 形式
  目录键不匹配；补译归后续 i18n 波次。

## 5. 证据清单

### 5.1 代码与文档（主仓库 HEAD `e37681a8`）

| 项 | 位置 |
| --- | --- |
| 三入口分发器 / Ready 集 / 门禁 / 冲突扫描 | `crates/ct-ui/src/wiring.rs` |
| 接线收口挂载 / 面板 overlay / 焦点 / 根转发 / 标题状态栏 | `crates/ct-ui/src/app.rs` |
| 加速器归一化与 `from_parts` | `crates/ct-ui/src/keys.rs`（基线内，本轮无 diff） |
| headless 接线断言 13 个 | `crates/ct-ui/tests/command_wiring.rs` |
| 任务卡 / 交接 / 实现报告 | `docs/rust/plan/tasks/T8.6.md`、`docs/rust/plan/handoff/T8.6.md`、`docs/rust/reports/T8.6.md` |

### 5.2 上游 / 规格只读对照

| 口径 | 位置 |
| --- | --- |
| 动作按 id 注册 / 前缀 `win.` | `out/oracle-src/src/ct/ct_menu_actions.cc:538-542` |
| app 动作与 `set_accels_for_action` | `out/oracle-src/src/ct/ct_main_win.cc:56-90` |
| 快捷键绑定 `app.<id>` | `out/oracle-src/src/ct/ct_menu.cc:397` |
| 工具栏 `action-name = win.<id>` / 菜单 `<menuitem action>` | `out/oracle-src/src/ct/ct_menu_ui.cc:29-110, 111-400` |
| 内置快捷键表 | `docs/rust/spec/ui-assets/shortcuts.md` §2；`actions.json` |

### 5.3 本轮执行的只读核对命令

```bash
git rev-parse HEAD
git log --oneline 3c0a4c8d..e37681a8
git diff --name-status 3c0a4c8d e37681a8
git diff 3c0a4c8d e37681a8 -- crates/ct-ui/src/main.rs   # 空（零 diff）
git show c15c32da -- crates/ct-ui/src/main.rs
git show ef2e43c5 -- crates/ct-ui/src/main.rs
grep -nE "unsafe|todo!|unimplemented!|panic!|unreachable!" crates/ct-ui/src/app.rs crates/ct-ui/src/wiring.rs
grep -rc '#[test]' crates/ct-ui/src/ crates/ct-ui/tests/
sha256sum -c out/ui-baseline/rustct/manifest.sha256
sha256sum out/ui-baseline/rustct/T8.6-*.png out/ui-baseline/rustct/T8.7-palette-*.png
file out/ui-baseline/rustct/T8.6-*.png out/ui-baseline/rustct/T8.7-palette-*.png
git diff 3c0a4c8d e37681a8 -- Cargo.toml Cargo.lock crates/ct-ui/Cargo.toml   # 空
git status --short
```

### 5.4 未复跑 / 未验证项（NOT RE-VERIFIED / NOT VERIFIED）

- `cargo test -p ct-ui`（全量与各二进制）、`cargo fmt --check -p ct-ui`、
  `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings`、`smoke.sh`：
  本轮禁止编译/执行，结论基于静态代码、计数与报告自述（O1）。
- 最终态全量回归退出码与 test result 日志：缺失（O1）。
- Esc 关闭帧、↑↓ 选择独立帧、鼠标点击激活、菜单展开帧、tooltip 帧：未采集（O8、O9）。
- 焦点链路在窗口切换/关闭时的行为：头less 不构造 ShellApp 实体，仅静态核对（§2.4）。
- 原版 CherryTree 主窗基准帧像素对照：以 P0.1 基准与结构/行为对照为准。

## 6. 复核产物哈希

- 复核 commit：`ef2e43c51c03e28a1e3b6dfccf8b777affd26d0e`；merge `e37681a816ad6342a5f39ad321c9da5e5a9e6174`；
  基线 `3c0a4c8d90f9f69ca7cdf5e2603e66177cbc27bc`。
- 本复核报告：`docs/rust/reports/verify-T8.6.md`（主仓库，保持 untracked，未 `git add`）；
  SHA-256 见交付摘要（落盘后 `sha256sum` 实测）。


## §7 AV 后帧重采补记（2026-12-29，A0）

- 复核后 A0 发现 `T8.6-main-1280x800-en.png` / `-zh.png` 两帧在 openbox 下以 client 1280x800 采集，20px 标题栏导致底部状态栏被裁切（T8.6-toggle 与 T8.7-palette 7 帧无此问题）。
- 已按同一口径（client 1280x780 + openbox 20px 标题栏 = root 1280x800，完整状态栏可见）重采两帧：`a3fdca52…a1e996`（45083 B，EN）、`e1b92fbf…1959098`（53370 B，ZH）；仅帧尺寸口径变化，未改代码/结论。
- manifest、`T8.6.md` §9.4 与上方哈希表已同步；其余 7 帧与所有结论不变。
