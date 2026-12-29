# verify-T8.7 — 独立复核记录（C/AV 只读复核）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；本轮为**单轮聚焦、只读静态复核**，
  未编译、未运行 cargo test / fmt / clippy / smoke，未修改任何业务代码、worktree 文件、
  `status.json`、既有报告、任务卡或 spec。
- 复核对象：
  - worktree：`/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T8.7`
  - 分支 `agent/T8.7`，复核 commit `9eb25c5b6104e01461acdb6139eb632c86a81fb5`
    （短 `9eb25c5b`；含首版 `10d6ee81` + `handle_key` 公开转发 follow-up），
    基线 `84cf6873199ea0e00f4aaf7350db2d664974a92e`（短 `84cf6873`）。
  - 主仓库 HEAD `aeae4ae511901c771f64c1ac053db6b2f6af4b2a`（短 `aeae4ae5`），
    reimpl 已合并 T8.7 与 T8.6 最终集成（`app.rs` 挂载 palette overlay）。
  - worker diff：`git -C <worktree> diff 84cf6873..9eb25c5b`。
- 任务卡：`docs/rust/plan/tasks/T8.7.md`；交接：`docs/rust/plan/handoff/T8.7.md`；
  实现报告：`docs/rust/reports/T8.7.md`（worktree 与主仓库版本逐字节一致）。
- 规格/上游只读对照：`docs/rust/spec/command-palette-state-machine.md`、
  `docs/rust/spec/i18n.md`、`out/oracle-src/src/ct/ct_dialogs_cmd_palette.cc`、
  `ct_misc_utils.h:442-477`、`ct_misc_utils.cc`、`ct_menu_actions.cc:315-316`。
- 复核口径：任务卡「写域（严格隔离）」「验收命令 / 检查」「真实界面与固定尺寸截图对照要求」
  「真实交互证据」「禁止 / 边界」节；计划 §17.1 六条完成标准、§17.4 M8 T8.7 行。
  未复跑的命令记 NOT RE-VERIFIED（静态核对），不冒充已执行。

## 1. 结论

**PASS WITH NOTES（通过，附观察项；无阻断项）。**

T8.7 worker 在既有 `command_palette.rs` 纯模型上补齐上游对齐缺口（可用性投影、高亮区间、
`contains_words` 语义修正、`selected_id` 访问器），并新建真实 GPUI 可交互面板视图
`palette_view.rs`。模型过滤归一化、六级评分、词包含、稳定排序、选中/激活、可用性投影、
高亮区间与上游 `ct_dialogs_cmd_palette.cc` / `ct_misc_utils.h` 逐项核对一致；条目只从
`CommandRegistry` 派生，无第二命令表。视图为真实 GPUI 实体：搜索输入（`key_char`）、
实时过滤排序、↑↓ 选择、Enter 激活回调、Esc 关闭、非 Enabled 行无假处理器；激活只回传
命令 id，经 T8.6 同一 `dispatch` 链路分发。主仓库集成态真实挂载 `PaletteView`、根按键转发、
`command_palette` 进入 `READY_IDS`、deferred overlay（priority 2）不推移主布局。

6 张 1280×800 帧（EN/ZH 打开、过滤、激活）SHA-256 与 manifest 全部核对 OK；
测试计数静态核对一致（lib 129、`command_palette_i18n` 17、`i18n` 14）。
全量套件未在最终集成态复跑、Esc 关闭帧未采集，已如实登记 NOT VERIFIED，不阻断本任务交接；
M8 Gate 前须补全量回归（O5）。

## 2. 逐维度复核表

| # | 维度 | 判定 | 证据与说明 |
| --- | --- | --- | --- |
| 1 | 正确性：过滤归一化、六级评分、`contains_words` 上游语义、稳定排序、选中/高亮区间/激活/可用性投影、条目单一来源 | **PASS** | 见 §2.1。模型层与上游 `get_command_score` / `set_filter` / `contains_words` / `highlight_words` 口径逐项对应；排序 score 升序、注册表 `order` 平局兜底；激活返回 id，模型不执行动作。 |
| 2 | 真实界面/交互：真实 GPUI 视图（key_event、实时过滤、↑↓、Enter 回调、Esc 关闭、非 Enabled 禁用无假处理器）、`handle_key` 转发 API；主窗 overlay 真实挂载、根按键转发、Ready 分发、deferred overlay 不推布局；截图/哈希/尺寸/证书核对 | **PASS（部分 NOT VERIFIED）** | 见 §2.2、§2.3、§2.5。视图为真实 `Render` 实体；`handle_key` 为公开转发入口，私有 `on_key_down` 委托同一实现。6 张帧经 `xdotool key/type/Return` 真实键盘路径采集（无鼠标伪造）；Esc 帧未采集（O6），鼠标 XI2 限制已诚实登记。 |
| 3 | 写域：worker diff 仅触碰允许文件；未触碰 `app.rs`/`commands.rs`/`keys.rs`/视图组件/其他 crate/Cargo/scripts/status/spec/既有报告；无 unsafe/新三方依赖/占位弹窗/静态图 | **PASS** | 见 §2.6。`git diff --name-only 84cf6873..9eb25c5b` 仅 6 个文件（2 源码 + 1 lib.rs 一行 + 1 集成测试 + handoff + 报告）；`Cargo.toml`/`Cargo.lock`/`scripts/**`/`status.json`/spec/fixtures diff 为 0；生产路径无 `unsafe`；crate `#![forbid(unsafe_code)]` 与测试 `#![forbid(unsafe_code)]` 在位。 |
| 4 | 测试证据：静态核对报告测试数与代码一致；全量未跑是否登记 Gate 前补跑；截图 sha256 核对 | **PASS（静态核对；运行结果 NOT RE-VERIFIED）** | 见 §2.7、§2.5。静态计数：lib `#[test]` 129、`tests/command_palette_i18n.rs` 17、`tests/i18n.rs` 14，与报告 §5/handoff 表一致。全量 `cargo test -p ct-ui` 未在最终集成态复跑（日志仅 1 行编译记录、无 test result），报告已登记 A0/M8 Gate 前补跑。 |
| 5 | 六条完成标准适用性：真实可见/可交互，未验证项如实标 NOT VERIFIED/环境限制 | **PASS（边界成立）** | 见 §2.8。面板为真实可交互组件而非占位弹窗；Pending/Disabled 行降透明度并标 `(not implemented)`，不挂假处理器；未落地项（滚动视口、IME、粘贴、右键菜单、目录键补齐）均在 handoff/report 登记后续波次，未冒充完成。 |
| 6 | 阻断项与观察项判定 | **无阻断项；9 条非阻断观察项（O1–O9）** | 见 §3、§4。 |

### 2.1 模型正确性对照（`command_palette.rs` ↔ `ct_dialogs_cmd_palette.cc`）

| 口径 | 上游 | Rust 实现 | 判定 |
| --- | --- | --- | --- |
| 过滤归一化 | 正则折叠 2+ 空格 → 单空格；trim；lowercase；按空格分词（`cc:113-119`） | `normalize_filter`：压缩空白跑、trim、`to_lowercase`、按空格分词（`command_palette.rs:340-364`） | 对齐（空白口径略宽，见 O3） |
| 六级评分 | 前缀 0 / 子串 1 / label all-words 2 / label any-words 3 / path all-words 4 / path any-words 5，否则 -1（`cc:49-65`） | `score()`：`starts_with` 0、`contains` 1、`contains_words(label, true)` 2、`(label, false)` 3、`(path, true)` 4、`(path, false)` 5，否则 -1（`command_palette.rs:307-335`） | 一致 |
| `contains_words` | 命中且 `!require_all` → true；未命中且 `require_all` → false；尾返回 `require_all`（`ct_misc_utils.h:442-452`） | 同构循环，尾返回 `require_all`（`command_palette.rs:370-381`） | 一致 |
| 稳定排序 | score 优先，`order` 原始序号兜底（TreeModelSort 不稳定，`cc:125-135`） | `sort_by(score, order)`，显式平局兜底（`command_palette.rs:199-210`） | 一致 |
| 选中移动 | 首项 / 上移 / 下移，越界停留（`cc:137-167`） | `select_first/previous/next`，边界不越界（`command_palette.rs:241-258`） | 一致 |
| 激活 | 取选中行 id；空列表无动作（`cc:196-210`） | `selected_id()` / `activate()` 返回 id；空列表 `None`；`NoOp`（`command_palette.rs:261-275, 298-301`） | 一致 |
| 高亮区间 | 大小写不敏感正则拆分匹配段（`highlight_words`，`ct_misc_utils.h:462-477`） | `highlight_intervals()`：小写双向匹配、区间排序、重叠/相邻合并（`command_palette.rs:386-414`） | 语义一致（译文偏移限制见 O2） |
| 可用性投影 | 上游无此概念（GTK 对话框全量可点）；T8.6 扩展 | `PaletteRowState` Enabled/Disabled/Pending/Unknown + `AvailabilityCheck` 注入；`entries()` 投影 state，`is_enabled()` 判定（`command_palette.rs:32-77, 214-238`） | T8.6 扩展，隔离在模型/视图层，不回渗注册表 |
| 条目来源 | 遍历 `get_actions()`；跳过空 category（`cc:67-77`） | `PaletteModel::from_registry` 遍历 `registry.all()`，无第二命令表（`command_palette.rs:150-178`） | 单一来源；空 category 跳过口径为 KD-PAL-01/OBS-02 登记差异（当前 `MenuCategory` 枚举无空类别，注册表内不存在可丢弃行） |

### 2.2 视图交互与 API（`palette_view.rs`）

- **构造/挂载 API**：`PaletteView::new(model, colors, i18n)`；`set_on_activate` /
  `set_on_close` / `set_availability`；`model()` / `query()` / `entries()` / `reset(cx)`
  访问与复位（`palette_view.rs:67-115`）。
- **公开转发入口**：`pub fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window,
  cx: &mut Context<Self>)`（`palette_view.rs:154-199`）；私有 `on_key_down` 保留并委托
  `handle_key`（`palette_view.rs:203-205`）。follow-up `9eb25c5b` 把该入口公开，供 ShellApp
  根节点在面板打开期间转发事件——GPUI 不会向未获焦点的子视图派发按键。
- **按键路由**：Ctrl/Alt/Super/Function 组合键放过壳层；`escape` 关闭；`enter` 激活；
  `tab`/`iso_left_tab` 拦截不转移焦点；`up`/`down` 移动选中；`backspace`/`delete` 回退；
  其余可打印字符走 `key_char` 写入搜索框并实时过滤（`palette_view.rs:160-198`）。
- **激活隔离**：`activate_selected` / `activate_by_id` 均重新解析当前行并复核 `is_enabled()`；
  非 Enabled 行回调不触发；激活后 `close`（`palette_view.rs:119-134, 322-333`）。
  回调签名 `Fn(&str, &mut Window, &mut App)`，视图不持有后端钩子。
- **禁用态渲染**：非 Enabled 行降透明度（`DISABLED_ALPHA 0.45`）并追加 `(not implemented)`
  标记；点击处理器仅对 Enabled 行注册（`palette_view.rs:270-317`）。
- **健壮性**：高亮分段按 UTF-8 字符边界钳制（`floor_boundary`），译文回退标签不在多字节
  字符上切片 panic（`palette_view.rs:218-251`）。
- **核对结论**：未发现占位弹窗、静态列表或 logic-only 冒充视图；Pending 行未挂假处理器。

### 2.3 主窗集成核对（主仓库 `aeae4ae5+`，A0/T8.6 最终集成）

| 集成点 | 位置 | 核对结论 |
| --- | --- | --- |
| 面板实体构造 | `app.rs:290-306` | `PaletteModel::from_registry(router.registry())` 单一来源；`cx.new` 构造 `PaletteView`；可用性闭包把 `Availability` 映射为 `PaletteRowState`；激活回调回到 `app.dispatch(id, cx)`；关闭回调置 `palette_open = false` |
| Ready 集合 | `wiring.rs:105-116` | `command_palette` 已加入 `READY_IDS`；`router.availability(id)` 投影到面板行状态 |
| 打开钩子 | `app.rs:486-492`（`dispatch_ready`） | `command_palette` 分支：`palette_open = true`、`reset(cx)` 清框、`cx.notify()`；`dispatch` 先经 `router.classify`，Ready 才进 `dispatch_ready`（`app.rs:439-460`） |
| 根按键转发 | `app.rs:1002-1013` | 面板打开期间根 `on_key_down` 优先把事件转发 `palette.handle_key(...)` 并 `return`；关闭后回到原快捷键反查分发 |
| 焦点跟踪 | `app.rs:195, 344, 907-912, 1005`；`main.rs:103-110` | `Focusable` 实现 + `track_focus`；`main.rs` 打开窗口后 `window.focus(...)`，保证根按键监听器在焦点祖先链上可达 |
| Overlay 层级 | `app.rs:1035-1042, 1056` | `deferred(palette).with_priority(2)`，列在 menu_bar/toolbar/编辑区/statusbar 之后；deferred 绘制不推移主布局，浮于普通内容之上（优先级高于 T8.2 菜单弹层 priority 1） |
| 快捷键入口 | 注册表 `commands.rs:1061-1070` | `command_palette`、Tools、Global、`<control><shift>p`，与上游 `ct_menu_actions.cc:315-316` 一致 |

> 说明：`app.rs`/`wiring.rs`/`main.rs`/`menu_bar.rs`/`tests/command_wiring.rs` 的改动属
> A0/T8.6 最终集成范围，不在 T8.7 worker 写域内（worker diff 见 §2.6）；本轮仅核对其集成
> 真实性，未把这些改动记为 T8.7 worker 产物。

### 2.4 i18n 查询/回退（`i18n.rs` 基线，worker diff 为 0）

- worker 未改 `i18n.rs`、目录资源与解析器；面板标签、分类、状态标记、占位文本均经既有
  `I18n::tr` 查询（`palette_view.rs:280-281, 304, 347`）。
- 回退口径符合 `docs/rust/spec/i18n.md` §3.2/§3.3：空 msgstr/缺条目/fuzzy 回退 msgid；
  `En` 身份；`Other` 归英文。集成测试 `i01–i05` 覆盖 zh 命中（`Undo→撤销`、`Save→保存`、
  `Online Manual→在线手册`）、en identity、缺译 msgid 回退、分类回退、未知 locale（`fr_FR`）
  回退英文（`tests/command_palette_i18n.rs:273-333`）。
- 合成字符串（`Type a command to search…`、`(not implemented)`）v1 无目录键，zh 下回退
  英文 msgid，`i03` 已断言；批量补译归后续 i18n 波次（O8）。

### 2.5 截图与 manifest 核对（`out/ui-baseline/rustct/`，不入库）

`sha256sum -c out/ui-baseline/rustct/manifest.sha256` 全部 OK；6 张 T8.7 帧尺寸均为
1280×800。manifest 复现命令：Xvfb `:98 1280x800x24` + openbox，`xdotool key
ctrl+shift+p` / `xdotool type <query>` / `Return` / `Escape`，`import -window root` 截根窗；
未使用鼠标点击作为交互证据。

| 文件 | 尺寸 | 字节 | SHA-256 | 画面观察 |
| --- | --- | --- | --- | --- |
| `T8.7-palette-1280x800-en.png` | 1280×800 | 114003 | `efcc6357264e7f9ecf5d51dbd7edcd21063dc3004abc68e1458e3a99f35612de` | EN 打开：占位文本 `Type a command to search…`；全量注册表行；标签/分类/加速器；选中行高亮；Pending 行标 `(not implemented)`；`Save File`（ct_save）Enabled 无标记 |
| `T8.7-palette-filter-save-1280x800-en.png` | 1280×800 | 56285 | `3c6c8d0f07265cd2b95b8588e8fcc0cf736c8ab29b4f17bfc73f457943464125` | 输入 `save`：列表收敛为 Save / Save and Vacuum / Save As...；选中 `Save File`，Ctrl+S |
| `T8.7-palette-activated-1280x800-en.png` | 1280×800 | 33821 | `2cff7c67df9c04cfc1a66ae25b09ee9a6f0c78dbca7e984652523d5e34e00998` | Enter 激活 `toggle_show_statusbar`：面板已关闭，状态栏隐藏，菜单栏/工具栏保留 |
| `T8.7-palette-1280x800-zh.png` | 1280×800 | 127478 | `9a40901f96bd29eda667a5d30a939aa03a0b72107bbda8ecd1e03161a3d3a48a` | zh_CN 打开：菜单栏中文；面板分类 `文件`；`保存`/`撤销`/`设置` 命中目录，其余 label 回退英文；占位文本回退英文 |
| `T8.7-palette-filter-statusbar-1280x800-zh.png` | 1280×800 | 58192 | `7a34aea8dc7fc71d0222039f80fb4049b8d41d8f17c555b260d9b6717b843b38` | 输入 `statusbar`：单行 `Show/Hide Statusbar`，分类 `视图`，选中；状态栏仍可见 |
| `T8.7-palette-activated-1280x800-zh.png` | 1280×800 | 39230 | `25cacdd060749b5ff117b2aaea6a0b36406ba7ea8c6114989c180ff6ec261e6a` | Enter 激活后：面板关闭，状态栏隐藏，菜单/工具栏保留 |

诚实登记的环境限制：gpui-pre-linux 0.3.12 在 Xvfb 下 XTest 鼠标点击不产生 XI2
`ButtonPress`，面板交互证据一律走键盘路径；帧中无鼠标点击已验证的标注。
上游面板基准截图（P0.1 原版对话框帧）缺失，本轮未做原版帧逐项像素对照，仅做结构/行为
对照。

### 2.6 写域扫描（worker `84cf6873..9eb25c5b`）

`git diff --numstat 84cf6873..9eb25c5b`：

| 文件 | + | − |
| --- | --- | --- |
| `crates/ct-ui/src/command_palette.rs` | 156 | 3 |
| `crates/ct-ui/src/lib.rs` | 1 | 0 |
| `crates/ct-ui/src/palette_view.rs` | 396 | 0 |
| `crates/ct-ui/tests/command_palette_i18n.rs` | 333 | 0 |
| `docs/rust/plan/handoff/T8.7.md` | 242 | 0 |
| `docs/rust/reports/T8.7.md` | 155 | 0 |

- 未触碰：`app.rs`、`commands.rs`、`keys.rs`、`menu_bar.rs`、`toolbar.rs`、`statusbar.rs`、
  `title_bar.rs`、`theme.rs`、`shell_state.rs`、其他 crate、`Cargo.toml`、`Cargo.lock`、
  `scripts/**`、`status.json`、spec、fixtures、`known-diffs.md`、`decisions.md`、`blockers.md`、
  既有 Gate/任务报告。
- `lib.rs`  worker 侧仅追加 `pub mod palette_view;` 一行。
- 生产代码无 `unsafe`；`unsafe` 字样仅出现在 `#[cfg(test)]` 断言串与 forbid 属性内；
  无新三方依赖；`Cargo.lock` diff 为空。
- 复核：worker 三源码文件在主仓库 HEAD `aeae4ae5` 与 `9eb25c5b` 逐字节一致。

### 2.7 测试计数核对（静态）

| 套件 | 报告声明 | 静态计数（`grep -c "#[test]"`） | 判定 |
| --- | --- | --- | --- |
| `cargo test -p ct-ui --lib` | 129 passed / 0 failed | 129 | 一致 |
| `--test command_palette_i18n` | 17 passed / 0 failed | 17（p01–p10、v01–v02、i01–i05） | 一致 |
| `--test i18n` | 14 passed / 0 failed | 14 | 一致 |

- 声明命令（`--offline --locked`、`fmt --check`、`clippy --all-targets -D warnings`、
  smoke.sh）与任务卡验收命令对应；本轮均未复跑（NOT RE-VERIFIED）。
- 全量 `cargo test -p ct-ui`：T8.7 handoff/report §5 明确登记「未跑全量测试（A0 Gate 前补跑）」；
  `/tmp/ct-ui-fulltest-T8.7-followup.log` 仅 1 行 `Compiling` 记录、无 `test result` 行，
  不构成通过证据。Gate 前必须补全量回归并留退出码与日志（O5）。

### 2.8 六条完成标准适用性

1. **真实界面可见**：面板为真实 GPUI 实体，EN/ZH 打开帧已入 `out/`（§2.5）；非文本占位/空壳。
2. **端到端可操作**：键盘打开→过滤→选中→Enter 激活→面板关闭→状态栏显隐变化，帧链完整；
   激活经 T8.6 同一 `dispatch`；Esc 路径帧未采集（O6）。
3. **与原版一致**：评分/归一化/词包含/快捷键/命令 id 对齐上游；图标列未渲染（O1）、
   译文高亮偏移（O2）、目录键缺口（O8）已登记差异，未静默降级。
4. **固定尺寸截图对照**：1280×800、Xvfb、openbox、fixture 文档、EN/ZH 两语言；manifest
   登记路径/尺寸/字节/哈希/复现命令；原版基准帧缺失项未冒充对照。
5. **门禁不降级**：未删断言、未跳失败测试；未放宽阈值；未验证项如实标注。
6. **禁止 placeholder 进 Gate**：Pending/Disabled 行明确标 `(not implemented)`；
   未实现动作未挂假处理器；后续波次项（滚动/IME/粘贴/补译）已列跟进任务。

## 3. 阻断项（BLOCKER = 0）

无。

## 4. 非阻断观察项（Non-blocking observations）

- **O1 — 面板图标列未渲染。** 现状：上游 `ct_dialogs_cmd_palette.cc` 有独立 pixbuf 图标列
  （`cc:86-92`）；`PaletteEntry.icon` 已携带图标名，但 `palette_view.rs` `render_row`
  仅渲染标签分段、分类、加速器，未输出图标列。建议：后续波次接入图标资产后补图标列；
  不影响过滤/选择/激活正确性。

- **O2 — 译文标签上的高亮区间基于英文 msgid 字节偏移。** 现状：`highlight_intervals` 在
  英文 `command.label` 上计算字节区间，渲染文本为 `i18n.tr(label)` 译文；中文行上区间可能
  错位。代码已按 UTF-8 字符边界钳制防 panic（`segments`/`floor_boundary`），非稳定性风险；
  建议后续在译文层补匹配或对非 identity locale 退化为不高亮。

- **O3 — 归一化空白口径比上游更宽。** 现状：上游正则 `/\s{2,}/` 仅折叠 2+ 空格；Rust
  `normalize_filter` 把任意空白跑（含 Tab/换行）压缩为单空格。当前过滤词均为可打印字符，
  实际影响可忽略；建议与上游口径对齐或在 known-diffs 登记。

- **O4 — `Delete` 与 `Backspace` 同处理。** 现状：`handle_key` 对 `backspace`/`delete`
  均执行 `query.pop()`；上游仅特判搜索框原生编辑，未区分两键。建议后续文本输入控件落地时
  按原生光标行为区分。

- **O5 — 全量 ct-ui 测试未在最终集成态复跑（Gate 前必须补）。** 现状：静态计数与报告一致，
  但 `cargo test -p ct-ui --offline --locked` 全量套件、fmt、clippy、smoke 本轮未执行；
  `/tmp/ct-ui-fulltest-T8.7-followup.log` 无 test result。建议：M8 Gate 前由 A0 在
  最终 reimpl 态串行跑全量并留日志；任一 display-free 套件回归，按根因回 T8.7 分支处理。

- **O6 — Esc 关闭帧未采集，Esc 路径仅静态核对。** 现状：激活帧间接证明 Enter 分发与面板
  关闭；`escape` → `close` 回调在 `handle_key` 与 `close()` 中静态可读，但无 Esc 帧。
  建议：A0 补采 Esc 帧（打开→Esc→面板关闭、主窗恢复），入 manifest。

- **O7 — 面板无滚动视口、IME 组合输入、剪贴板粘贴、右键编辑菜单。** 现状：handoff OBS-03/
  OBS-04 已登记；本 gpui 版本无 `TextField`/`Editor`，搜索框经 `key_char` 接收文本；当前
  渲染全部注册表行，未接滚动视口。建议随滚动组件/文本控件波次补齐。

- **O8 — 面板合成字符串未入 zh 目录。** 现状：`Type a command to search…`、
  `(not implemented)` 非 catalog 键，zh 下回退英文 msgid（`i03` 已断言）；注册表 label
  去助记符后与部分 `_` 形式目录键不匹配（沿用 T8.6 OBS-02）。建议后续 i18n 波次批量补目录键。

- **O9 — T8.6 报告正文内嵌截图哈希为旧快照（跨任务观察）。** 现状：`docs/rust/reports/T8.6.md`
  §6 正文记录的 T8.6 帧哈希/字节（`a751479…` 49258 B、`9504d9a…` 56619 B）与当前
  `manifest.sha256`（`6cf8a529…` 35583 B、`03653e32…` 41937 B）不一致；manifest 与磁盘
  文件核对 OK，报告正文为前一版帧快照。属 T8.6 文档回填项，不影响 T8.7 判定。

## 5. 证据清单

### 5.1 代码与文档（worktree `9eb25c5b`）

| 项 | 位置 |
| --- | --- |
| 模型增量：可用性投影、高亮区间、`contains_words` 修正、`selected_id` | `crates/ct-ui/src/command_palette.rs` |
| 真实 GPUI 面板视图 + 公开 `handle_key` 转发入口 | `crates/ct-ui/src/palette_view.rs` |
| 模块最小导出 | `crates/ct-ui/src/lib.rs`（`pub mod palette_view;`） |
| headless 断言 17 个 | `crates/ct-ui/tests/command_palette_i18n.rs` |
| 任务卡 / 交接 / 实现报告 | `docs/rust/plan/tasks/T8.7.md`、`docs/rust/plan/handoff/T8.7.md`、`docs/rust/reports/T8.7.md` |
| 主窗集成（A0/T8.6 范围，非 worker 产物） | `crates/ct-ui/src/app.rs`、`crates/ct-ui/src/wiring.rs`、`crates/ct-ui/src/main.rs` |

### 5.2 上游对照（只读快照 `out/oracle-src/`）

| 口径 | 位置 |
| --- | --- |
| 面板构造/条目列/激活关闭 | `src/ct/ct_dialogs_cmd_palette.cc:31-83, 86-150` |
| 六级评分 | `src/ct/ct_dialogs_cmd_palette.cc:49-65` |
| 归一化 | `src/ct/ct_dialogs_cmd_palette.cc:113-119` |
| 激活 / Esc / Tab 拦截 / ↑↓ | `src/ct/ct_dialogs_cmd_palette.cc:196-210, 213-222` |
| `contains_words` all/any 语义 | `src/ct/ct_misc_utils.h:442-452` |
| `highlight_words` 区间 | `src/ct/ct_misc_utils.h:462-477`；`src/ct/ct_misc_utils.cc:1265` |
| 菜单项 `command_palette` / `Ctrl+Shift+P` | `src/ct/ct_menu_actions.cc:315-316` |
| 面板状态机 / i18n 规格 | `docs/rust/spec/command-palette-state-machine.md`、`docs/rust/spec/i18n.md` |

### 5.3 本轮执行的只读核对命令

```bash
git -C <worktree> rev-parse HEAD
git -C <worktree> diff --name-only 84cf6873..9eb25c5b
git -C <worktree> diff --numstat 84cf6873..9eb25c5b
git -C <worktree> diff 84cf6873 9eb25c5b -- crates/ct-ui/ docs/
git show 10d6ee81:crates/ct-ui/src/palette_view.rs
grep -nE 'unsafe|unwrap\(\)|\.expect\(|panic!|unreachable!|todo!|unimplemented!' \
    crates/ct-ui/src/command_palette.rs crates/ct-ui/src/palette_view.rs
grep -rc '#[test]' crates/ct-ui/src/ crates/ct-ui/tests/
sha256sum -c out/ui-baseline/rustct/manifest.sha256
python3 -c "struct PNG w/h"  # 六张 T8.7 帧尺寸核对
git -C <worktree> status --short   # 空（worktree 干净）
```

### 5.4 未复跑 / 未验证项（NOT RE-VERIFIED / NOT VERIFIED）

- `cargo test -p ct-ui --test command_palette_i18n`、`--test i18n`、`--lib`、全量
  `cargo test -p ct-ui`、`cargo fmt --check`、`cargo clippy -D warnings`、smoke.sh：
  本轮未执行，结论基于静态代码/计数与报告自述（O5）。
- Esc 关闭帧、↑↓ 选择独立帧、鼠标点击激活：未采集；鼠标 XI2 限制已登记（O6、O7）。
- 原版 CherryTree 面板对话框基准帧：P0.1 未补采，未做原版像素级对照。
- 主窗集成态（`app.rs` overlay/转发）的编译与运行行为：本轮禁止编译，仅静态核对；
  其运行期正确性以 A0 帧链与 Gate 全量回归为准。

## 6. 复核产物哈希

- 复核 commit：`9eb25c5b6104e01461acdb6139eb632c86a81fb5`（分支 `agent/T8.7`，
  基线 `84cf6873199ea0e00f4aaf7350db2d664974a92e`）。
- 主仓库 HEAD：`aeae4ae511901c771f64c1ac053db6b2f6af4b2a`。
- 本复核报告：`docs/rust/reports/verify-T8.7.md`（主仓库，保持 untracked，未 `git add`）；
  SHA-256 见交付摘要（落盘后 `sha256sum` 实测）。
