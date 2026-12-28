# verify-T8.2 — 独立复核记录（C/AV 只读复核）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；本轮为**只读静态复核**，未编译、未运行
  cargo test / fmt / clippy / smoke，未修改任何业务代码、worktree 文件、status、既有报告或提交。
- 评审对象：
  - worktree：`/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T8.2`
  - 分支 `agent/T8.2`，复核 commit `4565725ad253cb38d28f42cadedaf37d7f7bc35c`（短 `4565725a`），
    基线 `aa764079bec52c8a020f7c7707582432b67a2dcb`（短 `aa764079`，已含 T8.1）；
    `git rev-parse 4565725a^` 实测 == `aa764079`，父链正确。
  - diff 命令：`git -C <worktree> diff aa764079..4565725a`。
- 任务卡：`docs/rust/plan/tasks/T8.2.md`；交接：`docs/rust/plan/handoff/T8.2.md`；
  实现报告：`docs/rust/reports/T8.2.md`。
- 上游参考（只读）：`out/oracle-src/src/ct/ct_menu_ui.cc:111-400`（menubar MARKUP）、
  `ct_menu_actions.cc`（动作注册表/条件编译）、`ct_menu.cc:685` `build_menubar()`。
- 规格参考：`docs/rust/spec/ui-assets/menus.md`、`actions.json`、`shortcuts.md`、`icons.md`、
  `docs/rust/spec/ui-parity-matrix.md` §2.1–2.7。
- 复核口径：计划 §17.1 六条完成标准、§17.4 M8 表；任务卡「写域（严格隔离）」「禁止 / 边界」节。
  未复跑的命令记 NOT RE-VERIFIED（静态核对），不冒充已执行。

## 1. 结论

**PASS WITH NOTES（通过，附观察项；无阻断项）。**

T8.2 在写域内交付了 display-free 菜单模型 `MenuModel`（从既有 `CommandRegistry` 解析标签 /
快捷键 / 图标名 / 描述 / 可编辑位，不建第二张命令表）与真实 GPUI 视图 `MenuBarView`
（顶层菜单行 + 展开面板、点击切换、`MenuSink` 适配器转发命令 id）。静态核对结果：

- 10 个顶层菜单顺序、子菜单层级、分隔符与上游 `ct_menu_ui.cc` MARKUP 及 `menus.md` §1 一致；
- 布局动作引用 **199** 条（无重复），其中 **153** 条 Available（与 `commands.rs` 内置注册表
  153 条一一对应，且注册表无遗漏未上屏的孤儿动作）、**46** 条 Missing（禁用、无快捷键、
  无假处理器）；Missing 清单与实现报告 §4.1 逐项一致；
- 菜单 / 子菜单 / 动作标签、描述经 `I18n::tr` 取值，GTK `_` 助记符剥离，缺译回退 msgid；
  快捷键复用 `KeyBinding::display()`，与 `keys.rs` 口径一致；
- 写域干净：仅新增 `menu_bar.rs` / `tests/menu_bar.rs`、`lib.rs` +1 行 mod 导出、本任务
  handoff / 报告；未触碰 `app.rs` / `commands.rs` / `keys.rs` / `i18n.rs` / `shell_state.rs` /
  其他 crate / `Cargo.toml` / `Cargo.lock` / `scripts/**` / `status.json` / spec / 既有报告；
  无 `unsafe`、无新三方依赖。

不阻断本任务交接；但 T8.6 壳层集成时须闭环观察项 O1–O5，A0 Gate 前按 O6 补跑全量测试并
采集 1280×800 菜单截图（当前报告已如实登记 blocked，未伪造截图 / 占位图）。

## 2. 逐维度复核表

| # | 维度 | 判定 | 证据与说明 |
| --- | --- | --- | --- |
| 1.1 | 顶层菜单数量 / 顺序对齐上游 | **PASS** | `menu_bar.rs:1096-1159` `layout()` 顺序：`FileMenu / EditMenu / InsertMenu / FormatMenu / ToolsMenu / TreeMenu / SearchMenu / ViewMenu / BookmarksMenu / HelpMenu`，与 `ct_menu_ui.cc` MARKUP（`FileMenu`…`HelpMenu` 共 10 项）及 `menus.md` §1、矩阵 2.1 一致。`BookmarksMenu` 为 `dynamic: true`、静态子节点为空（`:1146-1151`），与上游空菜单一致。 |
| 1.2 | 子菜单 / 层级 / 顺序对齐上游 | **PASS** | 16 个二级子菜单（`RecentDocsSubMenu / ImportSubMenu / ExportSubMenu / PrefSubMenu / RowSubMenu / TableSubMenu / CodeBoxSubMenu / ListSubMenu / FontSubMenu / ChangeCaseSubMenu / HeadingSubMenu / JustifySubMenu / TreeDateSubMenu / BookmarksSubMenu / TreeMoveSubMenu / TreeSortSubMenu`）与上游 XML 一一对应；逐菜单静态比对 File / Edit / Insert / Format / Tools / Tree / Search / View / Help 子树，动作顺序、子菜单归属与 XML 一致。抽查 Import 18 项、Export 4 项、Table 23 项、CodeBox 12 项、Font 8 / Heading 6 / Justify 4、TreeDate 4 / TreeMove 5 / TreeSort 4，顺序均与 XML 吻合（测试 `tests/menu_bar.rs:103-141, 217-268, 271-299` 覆盖 File/Format/TreeSort）。 |
| 1.3 | 分隔符对齐上游 | **PASS** | 全树 32 处 `LayoutNode::Separator`；File 菜单 5 条分隔符（`menu_bar.rs:97, 202, 215, 224, 257`），TreeSort 内部 1 条（`:815`），与 XML / `menus.md` 一致；测试断言 File 5 条、TreeSort 1 条（`tests/menu_bar.rs:149-154, 281-286`）。 |
| 1.4 | 动作引用计数 / Available-Missing 判定 | **PASS** | 脚本静态解析：Action 节点 **199**、唯一 **199**；注册表（`commands.rs::builtin_rows`）**153** 条唯一动作；Available **153**、Missing **46**。153 条注册表动作全部上屏（无孤儿）；46 条 Missing 清单与实现报告 §4.1 集合完全相等（差集双向为空）。Missing 判定口径：`registry.by_id(id).is_some()`（`menu_bar.rs:1322-1343`），与注册表一致性核对通过。 |
| 1.5 | 动作 id 真实性（无伪造 id） | **PASS** | 199 条菜单 id 与 153 条注册表 id 全部能在 `ct_menu_actions.cc` 中按 `"id"` 命中，无编造动作。46 条 Missing 中含上游条件编译 / 配置条件动作：`toggle_show_vte` / `toggle_focus_vte_text`（`HAVE_VTE`，`ct_menu_actions.cc:421-425`）、`toggle_always_on_top`（GTK3，`:449-452`）、`menubar_in_titlebar`（`menubarInTitlebar` 配置双变体，`:453-460`）；注册表尚未收录属基线缺口，模型标 Missing 禁用口径成立。 |
| 1.6 | 标签 / 描述 i18n 与助记符剥离 | **PASS** | 顶层 / 子菜单 / 动作标签均走 `i18n.tr(...)` 后 `strip_mnemonic`（`menu_bar.rs:1244, 1305, 1325, 1335`）；描述走 `i18n.tr(def.description)`（`:1328`）。`strip_mnemonic`（`:71-73`）过滤 `_`，与上游 `use_underline` 口径一致；`I18n::tr` 缺译回退 msgid（`i18n.rs:322-327`）。zh 用例 `文件(_F)` → `文件(F)`、`Save` → `保存`、`Undo` → `撤销`，与 `zh_CN.po:598, 921, 1242` 实测一致（`tests/menu_bar.rs:337-363`）。 |
| 1.7 | 快捷键展示与 keys.rs 一致 | **PASS** | Available 项快捷键取 `def.binding.as_ref().map(|b| b.display())`（`menu_bar.rs:1326`），复用 `keys.rs::KeyBinding::display()`（`keys.rs:108-146`），未自造归一化规则。抽查 `ct_save` `<control>s` → `Ctrl+S`、`ct_save_as` `<control><shift>s` → `Ctrl+Shift+S`、`act_undo` `<control>z` → `Ctrl+Z`、`act_redo` `<control>y` → `Ctrl+Y`、`handle_link` `<control>l` → `Ctrl+L`、`tree_node_prop` `F2` → `f2`、`ct_help` `F1` → `f1`，与测试断言（`tests/menu_bar.rs:157-171`）及注册表 raw 串一致。功能键小写为题述 keys.rs 既有口径，见 O4。 |
| 1.8 | Missing 项禁用 / 无假处理器 | **PASS** | 视图 `render_action_row`（`menu_bar.rs:1488-1514`）：`disabled = action.state == Missing`；仅 `!disabled` 时挂 `on_click` 转发 `sink.dispatch(action_id)`；Missing 行不挂处理器。Missing 模型：`shortcut: None`、`icon: ""`、`description: String::new()`、`editable: false`、`checked: None`（`:1333-1342`），无伪 `implemented` 标志。`MenuSink` 为 trait 适配器（`:1372-1375`），视图持有 `Option<Arc<dyn MenuSink>>`，`None` 时不派发；动作本体执行归 T8.6，本任务未实现。 |
| 1.9 | 子菜单图标名 / 名称对齐 actions.json | **PASS** | 16 个子菜单 `icon` 与 `actions.json` 对应条目 `image` 字段逐一比对无差异；名称（`name`）含助记符剥除后均在源码内。图标 SVG 资产映射 / 渲染归 T8.5 / T8.3，模型只携带上游图标名，符合边界。 |
| 2.1 | 菜单视图是否真实 GPUI 组件（非静态图 / 占位） | **PASS** | `MenuBarView` 实现 `Render`（`menu_bar.rs:1517-1546`），使用 `gpui_kit` 的 `Div / InteractiveElement / ParentElement / Styled / div / px` 等真实组件与 `interactivity().on_click(...)` 交互原语（`:1435-1454, 1495-1510`）；gpui-kit 0.10.0 经 `pub use ::gpui::*` 导出这些符号，所引类型在 gpui 0.3.0 源码中均在位。无静态图片、无 placeholder 文案、无 `logic-only` 冒充菜单部件。 |
| 2.2 | 视图内面板 vs 平台 popup 边界 | **PASS（带观察项 O2）** | 当前面板为视图内纵向展开：`render()` 顶层行 + `open: Option<usize>` 驱动的单个纵向面板（`:1397, 1418-1424, 1527-1537`），非 GTK 平台 popup 窗口；无输入 grab、无 hover 跨级展开。该差距在 handoff §未决第 3 行与报告 §7 第 1 条如实登记，明确归 T8.6 壳层细化；本轮不构成「占位 / 冒充」。二级子菜单当前子节点内联常显（见 O2）。 |
| 2.3 | 主窗挂载状态 | **PASS（边界成立）** | `app.rs:639-643` 菜单槽位仍为空保留区域 `div().flex().flex_row().w_full()`；本轮未改 `app.rs`（diff 为空），模型 / 视图实体由 T8.6 构造并挂入（handoff §「T8.6 挂载片段」）。`MenuBarView::new(model, colors, sink)` 签名与该片段一致。 |
| 2.4 | 1280×800 截图证据 | **PASS（带观察项 O6）** | 报告 §6 明确「未生成、未伪造任何菜单截图」，未使用静态图冒充；列出 11 帧 oracle 对照图路径与 T8.6 合并后复跑命令（Xvfb :98 / 1280×800 / xdotool 调窗 / 逐帧 `import`）。rustct 菜单帧待 T8.6 挂载后采集并登记 `manifest.sha256`，本轮无截图哈希可核（见 O6）。 |
| 3.1 | 写域文件隔离 | **PASS** | `git diff --name-only aa764079..4565725a` 仅 5 个文件：`crates/ct-ui/src/lib.rs`（+1）、`crates/ct-ui/src/menu_bar.rs`（新增 1547 行）、`crates/ct-ui/tests/menu_bar.rs`（新增 391 行）、`docs/rust/plan/handoff/T8.2.md`、`docs/rust/reports/T8.2.md`。`app.rs / shell_state.rs / commands.rs / keys.rs / i18n.rs / theme.rs` 及其他 crate diff 行数为 0。 |
| 3.2 | 依赖 / 清单 / 脚本 / 状态 / spec / 既有报告 | **PASS** | `Cargo.toml`、`Cargo.lock` diff 为空；`scripts/**`、`docs/rust/plan/status.json`、`docs/rust/spec/**`、既有 Gate 报告 / known-diffs / decisions / blockers diff 均为空。`status.json` T8.2 条目仍为 `state: todo, au_spent: 0, blocker: null`，本轮未被改写。 |
| 3.3 | unsafe / 新三方依赖 / 业务路径 panic | **PASS** | 新源码与测试文件内无 `unsafe`、无 `#[no_mangle]`；crate root `lib.rs:22` `#![forbid(unsafe_code)]` 保留，workspace lints `unsafe_code = "forbid"`；测试文件 `tests/menu_bar.rs:8` 自带 `#![forbid(unsafe_code)]`。业务路径无 `panic!` / `expect` / `unwrap`；仅两处 `unwrap_or(false)` / `unwrap_or_default()` 安全兜底（`:1274, 1512`）。未新增 `[dependencies]` 条目。 |
| 4.1 | 测试数与代码一致性（静态核对） | **PASS** | `tests/menu_bar.rs` `#[test]` 计数 **10**，与报告 §5「10 passed」一致；`crates/ct-ui/src/` 内 `#[test]` 计数 **122**，与基线 `aa764079` 同口径计数 **122** 相等（无既有单测删除 / 回退），与报告「122 passed」一致。既有集成测试文件集合未变（仅新增 `menu_bar.rs`）。 |
| 4.2 | 全量测试未复跑 / smoke 声明 | **PASS（非阻断，条件见 O6）** | 报告 §5 如实记录：全量 `cargo test -p ct-ui`（逐个 LTO 链接测试二进制）本轮未复跑，由 A0 Gate 前补；`clippy --all-targets` 已编译全部测试目标无告警。smoke 脚本 `crates/ct-ui/scripts/smoke.sh` 在位且未改；「空启动存活 3s、无早期退出」结论本轮未复跑（NOT RE-VERIFIED），基于报告自述与静态代码核对，不构成伪造 PASS。 |
| 5.1 | 六条完成标准适用性 | **PASS（边界成立）** | ① 真实可点击菜单栏：视图为真实 GPUI 交互组件，面板点击切换已就位；平台 popup 行为留 T8.6。② 端到端命令操作：仅 `MenuSink` 转发 id，未挂假处理器、未实现动作本体。③ 资产一致：菜单树 / 图标名 / 快捷键均回溯上游 XML 与 `actions.json`；图标渲染留 T8.5/T8.3。④ 固定尺寸截图：本轮 blocked，已如实登记待 T8.6。⑤ 门禁不降级：未放宽断言、未删既有测试。⑥ 未冒充真实窗口：主窗槽位仍空保留，菜单未提前挂入 `app.rs`。 |

## 3. 阻断项（BLOCKER）

无阻断项（BLOCKER = 0）。

## 4. 非阻断观察项（Non-blocking observations）

- **O1 — `ResolvedSubmenu.state` 恒为 `Missing`，字段当前未被消费。**
  现状：`resolve_nodes` 对子菜单同样按 `registry.by_id(id)` 判定 `Available/Missing`
  （`menu_bar.rs:1297-1302`）；16 个子菜单 id 均非注册表动作 id（脚本实测命中为空），故
  `ResolvedSubmenu.state` 恒为 `Missing`。视图渲染未读取该字段（子节点独立解析），测试也未
  断言。建议 T8.6 收口时：移除该字段，或改为「子树是否全部可用」之类有语义的派生状态，避免
  误导后续消费方。

- **O2 — 二级子菜单子节点内联常显，无独立展开 / 收起与悬停弹层。**
  现状：`render_nodes` 递归把子菜单子节点直接铺在同一纵向面板内（`menu_bar.rs:1470-1483`），
  子菜单行本身无点击 / hover 处理器；上游 GTK 二级子菜单为 hover 弹出的独立 popup。handoff /
  报告已登记 popup grab 与 hover 跨级展开归 T8.6。建议 T8.6 接线时补齐：子菜单行交互态、二级
  面板定位与展开/收起状态、面板外点击关闭。

- **O3 — 覆盖率断言使用弱下界，未精确锁定 199 / 153 / 46。**
  现状：`model_covers_registry_actions_without_duplicates`（`tests/menu_bar.rs:365-391`）
  仅断言 `available >= 90`、`missing >= 10`；精确计数 199 / 153 / 46 只写在报告中。
  建议后续把断言改为精确等值（含 Missing 集合子集），避免注册表增删动作时覆盖率漂移而测试仍绿。

- **O4 — 功能键快捷键展示为小写 `f1` / `f2`，上游为 `F1` / `F2`。**
  现状：`keys.rs::display()` 对非单字母 / 非命名词键名原样小写输出（`keys.rs:134-142`），
  菜单复用该结果；报告 §7 第 4 条已登记为 `keys.rs` 口径问题，不在本任务写域内。建议 T12 快捷键
  收口时统一功能键大小写口径（含 `shortcuts.md` 对照表）。

- **O5 — `menubar_in_titlebar` 上游双条件变体被收成单条目。**
  现状：上游按 `menubarInTitlebar` 配置注册两条变体（禁用 / 启用，图标 `ct_mb_in_tb_no` /
  `ct_mb_in_tb_yes`，标签不同，`ct_menu_actions.cc:453-460`）；布局仅保留一条
  `menubar_in_titlebar`（`menu_bar.rs:1019-1022`）。模型当前无配置上下文，双变体切换归 T8.6 /
  首选项收口；命令表增删须有上游依据，本轮未补注册表条目属边界内。

- **O6 — 全量测试与 1280×800 菜单截图待 A0 / T8.6 闭环。**
  现状：全量 `cargo test -p ct-ui --offline --locked` 未在本轮复跑；菜单 rustct 截图（en / zh，
  10 个顶层菜单 + 多级子菜单）未采集。建议：① A0 Gate 前补跑全量测试并留退出码 / 日志；
  ② T8.6 挂载后按报告 §6 命令在 Xvfb 1280×800 逐帧采集，登记 `manifest.sha256`，与
  `oracle-menu-*-en.png` 逐帧比对顺序 / 层级 / 分隔符 / 快捷键 / 禁用态；③ 未采集帧在矩阵中保持
  `missing`，不得记 `implemented`。

- **O7 — 无实体级 GPUI headless 测试。**
  现状：ct-ui 未启用 gpui-kit `test-support` feature（`ct-ui/Cargo.toml` 未列 features，本轮未改
  清单）；视图装配以编译 / clippy + Xvfb 冒烟验证，模型断言走 headless。与报告 §8 末行一致。建议
  壳层测试基建就位后补 `MenuBarView` 实体级渲染 / 点击切换用例。

- **O8 — Missing 动作丢弃上游描述 / 图标，tooltip 为空。**
  现状：布局 const 仅携带 `label`（`menu_bar.rs:44-47`），Missing 分支 `description: ""`、
  `icon: ""`（`:1337-1338`）；`actions.json` / `menus.md` 中这些动作的上游 desc / image 未被
  模型保留。Available 项不受影响。建议 T8.6 命令表收口时从规格补全 fallback 描述 / 图标名，
  便于禁用态 tooltip 与后续图标渲染。

## 5. 证据清单

### 5.1 代码与文档（worktree `4565725a`）

| 项 | 位置 |
| --- | --- |
| 冻结菜单布局（10 顶层 / 16 子菜单 / 分隔符） | `crates/ct-ui/src/menu_bar.rs:77-266, 270-488, 507-559, 563-729, 733-760, 764-933, 937-985, 989-1058, 1062-1093, 1096-1159` |
| 模型解析（注册表命中 / Missing 口径） | `crates/ct-ui/src/menu_bar.rs:1237-1344` |
| `MenuSink` 适配器 trait | `crates/ct-ui/src/menu_bar.rs:1372-1375` |
| `MenuBarView` 视图组装 / 点击切换 / 禁用渲染 | `crates/ct-ui/src/menu_bar.rs:1381-1547` |
| 模块导出（+1 行） | `crates/ct-ui/src/lib.rs:35`（`pub mod menu_bar;`） |
| 10 个 headless 模型断言 | `crates/ct-ui/tests/menu_bar.rs:39-391` |
| 任务卡 / 交接 / 实现报告 | `docs/rust/plan/tasks/T8.2.md`、`docs/rust/plan/handoff/T8.2.md`、`docs/rust/reports/T8.2.md` |

### 5.2 上游对照（只读快照 `out/oracle-src/`）

| 口径 | 位置 |
| --- | --- |
| 主菜单栏 MARKUP（10 顶层菜单 / 子菜单 / 分隔符顺序） | `src/ct/ct_menu_ui.cc:113-407` |
| 动作注册表 / 条件编译（VTE / GTK3 / 标题栏配置） | `src/ct/ct_menu_actions.cc:38-618`（`toggle_show_vte` :421-425、`toggle_always_on_top` :449-452、`menubar_in_titlebar` :453-460） |
| menubar 装配入口 | `src/ct/ct_menu.cc:685` `build_menubar()` |
| 动态子菜单填充（RecentDocs / Bookmarks） | `src/ct/ct_menu.cc:694-776` |

### 5.3 规格对照（入库文本）

| 口径 | 位置 |
| --- | --- |
| 菜单树 / 动作清单（§1 主菜单栏、§3 动态填充、§4 条件动作） | `docs/rust/spec/ui-assets/menus.md:15-261, 511-528` |
| 264 条动作索引（id / image / name / shortcut / desc / line） | `docs/rust/spec/ui-assets/actions.json` |
| 内置快捷键表 | `docs/rust/spec/ui-assets/shortcuts.md` |
| 动作图标对照 | `docs/rust/spec/ui-assets/icons.md` |
| 菜单覆盖度矩阵 2.1–2.7 | `docs/rust/spec/ui-parity-matrix.md:41-51` |

### 5.4 交付文件 SHA-256（worktree `4565725a`，`sha256sum` 实测）

| 文件 | SHA-256 |
| --- | --- |
| `crates/ct-ui/src/menu_bar.rs` | `35f57a63773547ba958b0dd69590079d9400c5c5f31058c2cd1995bedf8d1c44` |
| `crates/ct-ui/tests/menu_bar.rs` | `ac019f6513cc6916d194e1d2800cd457fc39663ded5c7b94bebc9331e9948b7d` |
| `crates/ct-ui/src/lib.rs` | `a10f9036b252d822de71e94d4aa1b425860071e60aa41e6cb0297fe08cb9bf87` |
| `docs/rust/plan/handoff/T8.2.md` | `4ce03a5026592962c972d26ef1cbe9641a4c508f00c2e378798f3a34e86db29e` |
| `docs/rust/reports/T8.2.md` | `991e147ada74dbeb0b0f04f2afdb21a7e9afbe0503883110c7c8e1c0939ba2cd` |

### 5.5 本轮执行的只读核对命令

```bash
git -C <worktree> rev-parse HEAD            # 4565725ad253cb38d28f42cadedaf37d7f7bc35c
git -C <worktree> rev-parse aa764079 4565725a^
git -C <worktree> diff --name-only aa764079..HEAD
git -C <worktree> diff --stat aa764079..HEAD
git -C <worktree> status --short            # 空（worktree 干净）
git -C <worktree> diff aa764079..HEAD -- Cargo.toml Cargo.lock crates/ct-ui/Cargo.toml
git -C <worktree> diff aa764079..HEAD -- scripts/ docs/rust/spec/ docs/rust/plan/status.json
grep -nE 'unsafe|no_mangle|panic!|expect\(|unwrap\(' crates/ct-ui/src/menu_bar.rs
grep -rc '#\[test\]' crates/ct-ui/src/ crates/ct-ui/tests/
sha256sum crates/ct-ui/src/menu_bar.rs crates/ct-ui/tests/menu_bar.rs crates/ct-ui/src/lib.rs \
         docs/rust/plan/handoff/T8.2.md docs/rust/reports/T8.2.md
# 只读脚本（/tmp）：解析布局 Action/Submenu/Separator 计数，与注册表、actions.json、
# ct_menu_actions.cc 做交集/差集核对（199 / 153 / 46；Missing 清单与报告 §4.1 相等）。
```

### 5.6 未复跑 / 未验证项（NOT RE-VERIFIED）

- `cargo test -p ct-ui --lib`、`--test menu_bar`、全量 `cargo test -p ct-ui`、`cargo fmt --check`、
  `cargo clippy -D warnings`、`smoke.sh`：本轮未执行，结论基于静态代码 / 计数与报告自述；
  测试计数与报告声明一致（§2 维度 4.1），全量绿结果待 A0 前补跑（O6）。
- 真实 GUI 视觉走查：未在 Xvfb 下启动窗口展开菜单；视图真实性基于 GPUI 组件 / 交互原语静态核对。
- 上游 oracle 菜单帧并排像素级比对：未执行；菜单顺序 / 层级 / 分隔符已对照 XML 源码与规格文本核对。
- 图标 SVG 渲染、勾选态、运行期只读门控、动态子菜单内容填充：均按边界归 T8.5/T8.3/T8.6/数据层，
  本轮不在复核范围内。
