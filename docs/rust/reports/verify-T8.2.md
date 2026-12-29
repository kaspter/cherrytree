# verify-T8.2 — 独立复核记录（C/AV 只读复核）

- 复核轮次：两轮静态只读复核（首轮 `4565725a`；follow-up `4d3a346a` + `a4c9b0e3`）。
- 日期/环境：2026-12-29（+08:00）；Linux x86_64；**只读静态复核**，未编译、未运行
  cargo test / fmt / clippy / smoke，未修改任何业务代码、worktree 文件、status、既有报告或提交。
- 复核对象（worktree `/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T8.2`，
  分支 `agent/T8.2`）：
  - 最终 commit：`a4c9b0e39e3444fba1302b5e4f267f5f5d2ab899`（短 `a4c9b0e3`）。
  - commit 链（`git log --oneline aa764079..HEAD` 实测）：
    - `a4c9b0e3` fix(ct-ui): paint menu dropdown via deferred draw above ordinary content
    - `4d3a346a` fix(ct-ui): float menu dropdown as overlay and add availability predicate
    - `4565725a` feat(ct-ui): implement real menu bar model and view assembly for T8.2
  - 基线：`aa764079bec52c8a020f7c7707582432b67a2dcb`（短 `aa764079`，已含 T8.1）；
    `4565725a^` 实测 == `aa764079`，父链正确。
  - diff 命令：`git -C <worktree> diff aa764079..4565725a`（首轮）、
    `git -C <worktree> diff 4565725a..HEAD`（follow-up 两轮）。
- 任务卡：`docs/rust/plan/tasks/T8.2.md`；交接：`docs/rust/plan/handoff/T8.2.md`；
  实现报告：`docs/rust/reports/T8.2.md`。
- 上游参考（只读）：`out/oracle-src/src/ct/ct_menu_ui.cc:111-400`（menubar MARKUP）、
  `ct_menu_actions.cc`（动作注册表/条件编译）、`ct_menu.cc:685` `build_menubar()`。
- 规格参考：`docs/rust/spec/ui-assets/menus.md`、`actions.json`、`shortcuts.md`、`icons.md`、
  `docs/rust/spec/ui-parity-matrix.md` §2.1–2.7。
- 复核口径：计划 §17.1 六条完成标准、§17.4 M8 表；任务卡「写域（严格隔离）」「禁止 / 边界」节。
  未复跑的命令记 NOT RE-VERIFIED（静态核对），不冒充已执行。

## 1. 最终结论

**PASS WITH NOTES（通过，附观察项；无阻断项；结论覆盖最终 commit `a4c9b0e3`）。**

follow-up 两轮在首轮模型 / 视图基础上完成两项 Gate 级修复，静态核对通过：

- **覆盖层绘制**：展开面板包入 `deferred(panel).with_priority(1)`，配合既有
  `absolute().top(26).left(0).w(300).occlude()`，脱离文档流并延迟到普通内容之后绘制；
  所引 `deferred / Deferred::with_priority / BoxShadow / point / occlude` 等符号在
  gpui-pre 0.3.12 源码中逐一核实在位，非静态图 / 占位。
- **可用性谓词**：新增 `AvailabilityCheck` 注入点；`Missing` 恒禁用；未注入谓词时
  注册表命中即可点击（向后兼容）；注入谓词后 `Available` 但谓词返回 false 的动作灰显、
  无点击处理器、快捷键随行灰显；无假处理器。
- **写域隔离**：follow-up 仅改动 `menu_bar.rs` / `tests/menu_bar.rs` / handoff / 报告；
  `app.rs`、命令 / 快捷键 / i18n / 主题 / 其他 crate、`Cargo.toml` / `lock`、`scripts/**`、
  `status.json`、spec、既有报告 diff 均为 0；无 `unsafe`、无新三方依赖。
- **测试证据**：headless 断言 **11** 条（新增谓词断言 1 条），lib 既有 **122** 条计数与基线
  相等；报告 follow-up 验证表（§10.4 / §11.4）声明 122 / 11，与代码静态计数一致。
- **真实窗口鼠标点击 / 菜单展开**：本 Xvfb/openbox 基线仍记 **NOT VERIFIED**（环境限制根因见
  T8.6 报告 §9.5：gpui-pre-linux 0.3.12 XTest 注入不产生 XI2 `ButtonPress`）；T8.2 报告
  §11.6 如实登记 deferred 修复后的面板可见性仍待 T8.6 真实主窗截图复核，未伪造 PASS。

首轮复核结论摘要：`4565725a` 轮即 **PASS WITH NOTES**——10 顶层菜单 / 16 子菜单 / 32 分隔符
对齐上游 XML；199 条动作引用（153 Available / 46 Missing）与注册表一致；i18n / 快捷键 / 禁用态
口径正确；写域干净。完整首轮记录见附录 A。

## 2. Follow-up 复核（`4d3a346a` + `a4c9b0e3`）

| # | 维度 | 判定 | 证据与说明 |
| --- | --- | --- | --- |
| 2.1 | 覆盖层：`deferred` + priority 1 绘制 | **PASS** | `render_top`（`menu_bar.rs:1502-1515`）：面板 `deferred(self.render_panel(...)).with_priority(1)`，外包 `div().relative().child(button).children(panel)`。`deferred` 为 gpui-pre `elements/deferred.rs:7` 公开构造器；`Deferred::with_priority(priority: usize)` 见同文件 `:25`；`prepaint` 调 `window.defer_draw(child, element_offset, self.priority, None)`（`deferred.rs:65`）；`prepaint_deferred_draws`（`window.rs:4104`）按 priority 排序后在 `dispatch_tree.set_active_node(parent_node)` 下重 prepaint（`window.rs:4146`，`set_active_node` 见 `key_dispatch.rs:178`），hitbox 正常注册进派发树。re-export 链：`elements/mod.rs:19 pub use deferred::*` → `gpui.rs:122 pub use elements::*` → gpui-kit `pub use ::gpui::*`，`menu_bar.rs:22-25` 导入路径成立。 |
| 2.2 | 覆盖层定位 / 遮挡 / 命中区 | **PASS（带观察项 F2）** | `render_panel`（`:1538-1554`）：`absolute().top(px(26.0)).left(px(0.0)).w(px(300.0))`，背景 / 1px 边框 / 基础阴影（`panel_shadow()` `:1491-1500`，`BoxShadow{color, offset, blur_radius, spread_radius, inset}` 字段与 `style.rs:349-359` 一致）/ `occlude()`。`occlude()` 实现为 `interactivity().occlude_mouse()`（`elements/div.rs:1297-1300`），只阻断鼠标穿透、不改绘制层级，与报告 §11.1 根因诊断一致。命中区常量 `TOP_PADDING_Y 4→5`、`TOP_BUTTON_HEIGHT 24→26`（`:1393, 1401`），面板 top 偏移复用该常量。 |
| 2.3 | 谓词类型 / 闭包约束 | **PASS** | `pub type AvailabilityCheck = Arc<dyn Fn(&str) -> bool + Send + Sync + 'static>`（`:1181`）；`Send + Sync + 'static` 约束满足视图实体跨线程持有要求。视图持有 `availability: Option<AvailabilityCheck>`（`:1416`）；新构造器 `new_with_availability(...)`（`:1441-1454`）与 `set_availability(...)`（`:1457-1459`）；`new(...)` 默认 `availability: None`（`:1426-1434`），保持既有行为。 |
| 2.4 | 谓词禁用语义：Missing 恒禁用 / 默认兼容 / 无假处理器 | **PASS** | `ResolvedAction::is_disabled(Option<&AvailabilityCheck>)`（`:1211-1213`）：`self.state == Missing \|\| availability.is_some_and(\|check\| !check(self.id))`。Missing 不论谓词如何恒禁用；无谓词时注册表命中即 enabled；谓词 false 时 Available 禁用。视图 `render_action_row`（`:1593-1622`）：`disabled = action.is_disabled(self.availability.as_ref())`，仅 `!disabled` 时挂 `on_click` 转发 `dispatch(action_id, cx)`（`:1612-1618`）；禁用行透明度 `DISABLED_ALPHA 0.45`，标签 / 快捷键随行灰显。子菜单行（`:1575-1588`）不挂点击处理器，无假处理器。 |
| 2.5 | 死字段清理 | **PASS（首轮 O1 闭环）** | `ResolvedSubmenu` 移除 `state` 字段（现字段：`id / label / icon / dynamic / children`，`:1217-1228`）；`resolve_nodes` 不再为子菜单查注册表赋死状态（`:1307-1321`）；全仓无残留对该字段的引用（测试仅读 `ResolvedAction.state`）。 |
| 2.6 | 写域文件隔离 | **PASS** | `git diff --name-only 4565725a..HEAD` 仅 4 个文件：`crates/ct-ui/src/menu_bar.rs`、`crates/ct-ui/tests/menu_bar.rs`、`docs/rust/plan/handoff/T8.2.md`、`docs/rust/reports/T8.2.md`。`app.rs / shell_state.rs / commands.rs / keys.rs / i18n.rs / theme.rs / 其他 crate / Cargo.toml / Cargo.lock / scripts/** / status.json / spec / 既有报告` 禁改路径 diff 行数为 **0**。`lib.rs` 在 follow-up 两轮未改（SHA 与首轮一致，见 §5.2）。 |
| 2.7 | unsafe / 新依赖 / 业务路径 panic | **PASS** | `menu_bar.rs` 无 `unsafe` / `#[no_mangle]` / `panic!` / `expect(` / `unwrap(`；仅 `unwrap_or` / `unwrap_or_default` 安全兜底。crate root `#![forbid(unsafe_code)]` 保留，测试文件首行 `#![forbid(unsafe_code)]`；未新增 `[dependencies]`，`Cargo.toml` / `Cargo.lock` 未改。 |
| 2.8 | 测试计数与代码一致性（静态核对） | **PASS（带观察项 F1）** | `tests/menu_bar.rs` `#[test]` 计数 **11**（首轮 10 + 新增 `availability_predicate_disables_pending_actions`，`:395-419`）；`crates/ct-ui/src/` 内 `#[test]` 计数 **122**，与基线 `aa764079` 相等。新断言覆盖：无谓词时 ct_save / act_undo enabled、Missing 禁用；注入谓词后 ct_save enabled、act_undo 禁用、Missing 仍禁用。报告 §10.4 / §11.4 验证表声明 122 / 11 与代码一致；报告 §3 / §5 旧段落仍残留「10 passed」旧计数（见 F1）。 |
| 2.9 | 模型计数 / 布局回归 | **PASS** | HEAD 静态复算：Action **199**（唯一 199）、Available **153**、Missing **46**；顶层菜单 **10**、二级子菜单 **16**、分隔符 **32**，与首轮核对及上游 XML 一致；follow-up 未改冻结布局。 |
| 2.10 | 真实窗口鼠标点击 / 菜单展开 NOT VERIFIED 如实性 | **PASS（如实登记）** | T8.2 报告 §11.6 明确：deferred 提升层级后面板可见性仍需 T8.6 真实主窗截图复核；未声称真实点击已成功。环境限制根因（gpui-pre-linux 0.3.12 在 Xvfb 下 XTest 注入不产生 XI2 `ButtonPress`，xev 未捕获按钮事件）记录在 T8.6 报告 §9.5 / §6.1；T8.2 本轮未把鼠标 / 展开路径记为已验证，未冒充 PASS。菜单覆盖层遮挡 / tooltip 悬停留待 A0 在桌面 / 真机环境复核。 |
| 2.11 | 六条完成标准适用性 | **PASS（边界成立）** | ① 真实可点击菜单栏：真实 GPUI 组件 + 点击切换 + 覆盖层面板；平台 popup grab / hover 跨级展开仍归 T8.6。② 端到端命令操作：仅 `MenuSink` 转发 id，谓词只控禁用，未挂假处理器、未实现动作本体。③ 资产一致：菜单树 / 图标名 / 快捷键沿用首轮核对。④ 固定尺寸截图：仍 blocked 待 T8.6。⑤ 门禁不降级：未放宽断言、未删既有测试。⑥ 未冒充真实窗口：主窗槽位仍空保留，`app.rs` 未改。 |

## 3. 阻断项（BLOCKER）

无阻断项（BLOCKER = 0）。

## 4. 非阻断观察项（Non-blocking observations）

### 4.1 首轮观察项闭环状态

- **O1 — ~~`ResolvedSubmenu.state` 恒为 Missing 死字段~~ —— 已闭环。**
  `4d3a346a` 已移除该字段（见 §2.5）；子菜单可用性后续如需按子项聚合判定，再补正确语义。
- **O2 — 二级子菜单子节点内联常显，无独立展开 / 收起与悬停弹层。**（保留）
  `render_nodes` 递归把子菜单子节点直接铺在同一面板内（`:1575-1588`），子菜单行无点击 / hover
  处理器；上游 GTK 二级子菜单为 hover 弹出的独立 popup。归 T8.6 壳层细化：子菜单行交互态、
  二级面板定位与展开/收起、面板外点击关闭。
- **O3 — 覆盖率断言使用弱下界，未精确锁定 199 / 153 / 46。**（保留）
  `model_covers_registry_actions_without_duplicates`（`:367-393`）仍仅断言
  `available >= 90`、`missing >= 10`；建议后续改为精确等值（含 Missing 集合子集）。
- **O4 — 功能键快捷键小写 `f1` / `f2`。**（保留，归 keys.rs / T12 收口）
- **O5 — `menubar_in_titlebar` 上游双条件变体收成单条目。**（保留，归 T8.6 / 首选项收口）
- **O6 — 全量测试与 1280×800 菜单截图待 A0 / T8.6 闭环。**（保留，更新）
  全量 `cargo test -p ct-ui` 未复跑；rustct 菜单帧（en / zh，10 顶层 + 多级子菜单）未采集；
  deferred 修复后面板可见性待 T8.6 截图复核并登记 `manifest.sha256`。
- **O7 — 无实体级 GPUI headless 测试。**（保留，test-support feature 未启用，未改清单）
- **O8 — Missing 动作丢弃上游描述 / 图标，tooltip 为空。**（保留，归 T8.6 命令表收口）

### 4.2 Follow-up 新增观察项

- **F1 — 报告 / handoff 残留旧测试计数，未同步为 11。**
  实现报告 §3 文件表（「10 个 headless 模型断言」）、§5 验证表第 2 行（「10 passed」）与
  handoff §「验证命令与结果」第 2 行仍写 10；follow-up §10.4 / §11.4 已更新为 11。文档内部
  计数不一致，非代码缺陷；建议收口时把旧段落同步为 11，避免 A0 复核读数歧义。
- **F2 — 覆盖层面板固定 300px 宽、未做右边缘对齐。**
  面板 `left(0)` 锚定在所属顶层按钮左侧、宽 300px（`:1543-1545`）；右侧菜单（如 `HelpMenu`）
  面板可能超出视口右缘。当前布局宽度在 1280×800 下未实测；建议 T8.6 popup 细化时按视口 /
  按钮位置做右对齐或宽度收敛。
- **F3 — T8.2 报告未复述 XI2/XTest 环境限制，建议交叉引用 T8.6 §9.5。**
  真实鼠标点击不可达的根因（XTest 不产生 XI2 `ButtonPress`）写在 T8.6 报告；T8.2 报告 §11.6
  仅写「待 T8.6 截图复核」。建议补一行交叉引用，便于独立复核者定位 NOT VERIFIED 的环境依据。
- **F4 — deferred 面板在嵌套 / 裁剪场景下的边界未由测试覆盖。**
  gpui-pre 源码测试 `test_nested_deferred_draws_with_reused_views`（`deferred.rs:269`）佐证
  嵌套 deferred popover 可出 bounds、key_context 生效；ct-ui 侧无对应实体级断言（同 O7）。
  deferred 复用 / 嵌套边界留待壳层测试基建就位后补。

## 5. Follow-up 证据清单（HEAD `a4c9b0e3`）

### 5.1 commit 与基线

| 项 | 值 |
| --- | --- |
| 最终 commit | `a4c9b0e39e3444fba1302b5e4f267f5f5d2ab899` |
| follow-up 1 | `4d3a346aa35f488dabf3c57e90bc5053f0211b74`（覆盖层 + 谓词 + 死字段清理） |
| 首轮 commit | `4565725ad253cb38d28f42cadedaf37d7f7bc35c` |
| 基线 | `aa764079bec52c8a020f7c7707582432b67a2dcb` |
| worktree 状态 | 干净（`git status --short` 为空） |

### 5.2 交付文件 SHA-256（`sha256sum` 实测）

| 文件 | SHA-256 |
| --- | --- |
| `crates/ct-ui/src/menu_bar.rs` | `6c88af1e73bd28e2b0697fd6f63c0539f03c807462bebbc384a00f076dc0aab7` |
| `crates/ct-ui/tests/menu_bar.rs` | `41f0125a8bb003af533ea0615533826001a6a76562bb8bbb7cae4bcb1e5cbfb9` |
| `crates/ct-ui/src/lib.rs` | `a10f9036b252d822de71e94d4aa1b425860071e60aa41e6cb0297fe08cb9bf87`（follow-up 未改，与首轮一致） |
| `docs/rust/plan/handoff/T8.2.md` | `677232c5cf0be265ad2eaa6b5ceedcd51dfe15874533f385e29175c70aebb4c5` |
| `docs/rust/reports/T8.2.md` | `ccc4a266c682a29bb9ef229b3a613beb6a69ae7861a89218c474f17792f24cde` |

### 5.3 gpui-pre 0.3.12 源码核对位置（只读）

| 核对点 | 位置 |
| --- | --- |
| `pub fn deferred(child: impl IntoElement) -> Deferred` | `gpui-pre-0.3.12/src/elements/deferred.rs:7` |
| `Deferred::with_priority(usize) -> Self` | 同文件 `:25`；`priority()` 别名 `:92` |
| `defer_draw(element, offset, priority, content_mask)`，记录 `parent_node` | `gpui-pre-0.3.12/src/window.rs:4753-4762` |
| `prepaint_deferred_draws`（按 priority 排序、`set_active_node` 重 prepaint） | `window.rs:4104-4146`；`set_active_node` 见 `key_dispatch.rs:178` |
| 主 prepaint 流程调用 deferred 轮次 | `window.rs:3950` |
| `BoxShadow{color, offset, blur_radius, spread_radius, inset}` | `style.rs:349-359` |
| `point(x, y)` 构造器 | `geometry.rs:111` |
| `occlude()` → `occlude_mouse()`（仅阻断穿透） | `elements/div.rs:1297-1300` |
| deferred 符号 re-export 链 | `elements/mod.rs:19` → `gpui.rs:122` → gpui-kit `pub use ::gpui::*` |
| 嵌套 deferred 源码测试 | `elements/deferred.rs:269 test_nested_deferred_draws_with_reused_views` |

### 5.4 本轮执行的只读核对命令

```bash
git -C <worktree> log --oneline aa764079..HEAD
git -C <worktree> rev-parse HEAD 4565725a 4d3a346a aa764079 4565725a^
git -C <worktree> diff --name-only 4565725a..HEAD
git -C <worktree> diff --name-only aa764079..HEAD
git -C <worktree> diff 4565725a..HEAD -- app.rs shell_state.rs commands.rs keys.rs \
    i18n.rs theme.rs Cargo.toml Cargo.lock scripts/ status.json spec/ | wc -l   # 0
git -C <worktree> status --short
grep -nE 'unsafe|no_mangle|panic!|expect\(|unwrap\(' crates/ct-ui/src/menu_bar.rs
grep -rc '#\[test\]' crates/ct-ui/src/ crates/ct-ui/tests/
git show 4d3a346a --stat && git show a4c9b0e3 --stat
git show a4c9b0e3 -- crates/ct-ui/src/menu_bar.rs
sha256sum crates/ct-ui/src/menu_bar.rs crates/ct-ui/tests/menu_bar.rs crates/ct-ui/src/lib.rs \
         docs/rust/plan/handoff/T8.2.md docs/rust/reports/T8.2.md
# 只读脚本（/tmp）：HEAD 复算 Action/子菜单/分隔符计数与注册表交集（199 / 153 / 46 / 10 / 16 / 32）。
```

### 5.5 未复跑 / 未验证项（NOT RE-VERIFIED）

- `cargo test -p ct-ui --lib`、`--test menu_bar`、全量 `cargo test -p ct-ui`、`cargo fmt --check`、
  `cargo clippy -D warnings`、`smoke.sh`：本轮未执行；计数与报告 follow-up 表一致（§2.8），绿结果
  待 A0 前补跑（O6）。
- 真实 GUI 走查：鼠标点击顶层菜单展开、二级子菜单 hover 展开、面板遮挡 / 裁剪、tooltip 悬停：
  NOT VERIFIED（环境限制见 §2.10 / T8.6 §9.5）；视图真实性基于 GPUI 组件 / 交互原语 / deferred
  源码路径静态核对。
- 上游 oracle 菜单帧并排像素级比对：未执行；菜单顺序 / 层级 / 分隔符已对照 XML 源码与规格文本。
- 图标 SVG 渲染、勾选态、运行期只读门控、动态子菜单内容填充：按边界归 T8.5/T8.3/T8.6/数据层。

---

## 附录 A 首次复核记录（commit `4565725a`）

> 以下为首轮（`4565725a`）只读复核原文，按原样保留；其中 O1 已由 `4d3a346a` 闭环，
> 计数以本报告 §2.8 / §4.1 为准。

### A.1 结论（首轮）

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

### A.2 首轮逐维度复核表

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
| 2.1 | 菜单视图是否真实 GPUI 组件（非静态图 / 占位） | **PASS** | `MenuBarView` 实现 `Render`（`menu_bar.rs:1517-1546`），使用 `gpui_kit` 的 `Div / InteractiveElement / ParentElement / Styled / div / px` 等真实组件与 `interactivity().on_click(...)` 交互原语（`:1435-1454, 1495-1510`）；gpui-kit 0.10.0 经 `pub use ::gpui::*` 导出这些符号，所引类型在 gpui 源码中均在位。无静态图片、无 placeholder 文案、无 `logic-only` 冒充菜单部件。 |
| 2.2 | 视图内面板 vs 平台 popup 边界 | **PASS（带观察项 O2）** | 当前面板为视图内纵向展开：`render()` 顶层行 + `open: Option<usize>` 驱动的单个纵向面板（`:1397, 1418-1424, 1527-1537`），非 GTK 平台 popup 窗口；无输入 grab、无 hover 跨级展开。该差距在 handoff §未决第 3 行与报告 §7 第 1 条如实登记，明确归 T8.6 壳层细化；本轮不构成「占位 / 冒充」。二级子菜单当前子节点内联常显（见 O2）。 |
| 2.3 | 主窗挂载状态 | **PASS（边界成立）** | `app.rs:639-643` 菜单槽位仍为空保留区域 `div().flex().flex_row().w_full()`；本轮未改 `app.rs`（diff 为空），模型 / 视图实体由 T8.6 构造并挂入（handoff §「T8.6 挂载片段」）。`MenuBarView::new(model, colors, sink)` 签名与该片段一致。 |
| 2.4 | 1280×800 截图证据 | **PASS（带观察项 O6）** | 报告 §6 明确「未生成、未伪造任何菜单截图」，未使用静态图冒充；列出 11 帧 oracle 对照图路径与 T8.6 合并后复跑命令（Xvfb :98 / 1280×800 / xdotool 调窗 / 逐帧 `import`）。rustct 菜单帧待 T8.6 挂载后采集并登记 `manifest.sha256`，本轮无截图哈希可核（见 O6）。 |
| 3.1 | 写域文件隔离 | **PASS** | `git diff --name-only aa764079..4565725a` 仅 5 个文件：`crates/ct-ui/src/lib.rs`（+1）、`crates/ct-ui/src/menu_bar.rs`（新增 1547 行）、`crates/ct-ui/tests/menu_bar.rs`（新增 391 行）、`docs/rust/plan/handoff/T8.2.md`、`docs/rust/reports/T8.2.md`。`app.rs / shell_state.rs / commands.rs / keys.rs / i18n.rs / theme.rs` 及其他 crate diff 行数为 0。 |
| 3.2 | 依赖 / 清单 / 脚本 / 状态 / spec / 既有报告 | **PASS** | `Cargo.toml`、`Cargo.lock` diff 为空；`scripts/**`、`docs/rust/plan/status.json`、`docs/rust/spec/**`、既有 Gate 报告 / known-diffs / decisions / blockers diff 均为空。`status.json` T8.2 条目仍为 `state: todo, au_spent: 0, blocker: null`，本轮未被改写。 |
| 3.3 | unsafe / 新三方依赖 / 业务路径 panic | **PASS** | 新源码与测试文件内无 `unsafe`、无 `#[no_mangle]`；crate root `lib.rs:22` `#![forbid(unsafe_code)]` 保留，workspace lints `unsafe_code = "forbid"`；测试文件 `tests/menu_bar.rs:8` 自带 `#![forbid(unsafe_code)]`。业务路径无 `panic!` / `expect` / `unwrap`；仅两处 `unwrap_or(false)` / `unwrap_or_default()` 安全兜底（`:1274, 1512`）。未新增 `[dependencies]` 条目。 |
| 4.1 | 测试数与代码一致性（静态核对） | **PASS** | `tests/menu_bar.rs` `#[test]` 计数 **10**（首轮口径；follow-up 后为 11，见 §2.8）；`crates/ct-ui/src/` 内 `#[test]` 计数 **122**，与基线 `aa764079` 同口径计数 **122** 相等（无既有单测删除 / 回退）。既有集成测试文件集合未变（仅新增 `menu_bar.rs`）。 |
| 4.2 | 全量测试未复跑 / smoke 声明 | **PASS（非阻断，条件见 O6）** | 报告 §5 如实记录：全量 `cargo test -p ct-ui`（逐个 LTO 链接测试二进制）本轮未复跑，由 A0 Gate 前补；`clippy --all-targets` 已编译全部测试目标无告警。smoke 脚本 `crates/ct-ui/scripts/smoke.sh` 在位且未改；「空启动存活 3s、无早期退出」结论本轮未复跑（NOT RE-VERIFIED），基于报告自述与静态代码核对，不构成伪造 PASS。 |
| 5.1 | 六条完成标准适用性 | **PASS（边界成立）** | ① 真实可点击菜单栏：视图为真实 GPUI 交互组件，面板点击切换已就位；平台 popup 行为留 T8.6。② 端到端命令操作：仅 `MenuSink` 转发 id，未挂假处理器、未实现动作本体。③ 资产一致：菜单树 / 图标名 / 快捷键均回溯上游 XML 与 `actions.json`；图标渲染留 T8.5/T8.3。④ 固定尺寸截图：本轮 blocked，已如实登记待 T8.6。⑤ 门禁不降级：未放宽断言、未删既有测试。⑥ 未冒充真实窗口：主窗槽位仍空保留，菜单未提前挂入 `app.rs`。 |

### A.3 首轮证据与未复跑项

**首轮交付文件 SHA-256（`4565725a`，`sha256sum` 实测）**

| 文件 | SHA-256 |
| --- | --- |
| `crates/ct-ui/src/menu_bar.rs` | `35f57a63773547ba958b0dd69590079d9400c5c5f31058c2cd1995bedf8d1c44` |
| `crates/ct-ui/tests/menu_bar.rs` | `ac019f6513cc6916d194e1d2800cd457fc39663ded5c7b94bebc9331e9948b7d` |
| `crates/ct-ui/src/lib.rs` | `a10f9036b252d822de71e94d4aa1b425860071e60aa41e6cb0297fe08cb9bf87` |
| `docs/rust/plan/handoff/T8.2.md` | `4ce03a5026592962c972d26ef1cbe9641a4c508f00c2e378798f3a34e86db29e` |
| `docs/rust/reports/T8.2.md` | `991e147ada74dbeb0b0f04f2afdb21a7e9afbe0503883110c7c8e1c0939ba2cd` |

**首轮未复跑 / 未验证项（NOT RE-VERIFIED）**

- `cargo test -p ct-ui --lib`、`--test menu_bar`、全量 `cargo test -p ct-ui`、`cargo fmt --check`、
  `cargo clippy -D warnings`、`smoke.sh`：本轮未执行，结论基于静态代码 / 计数与报告自述；全量绿结果
  待 A0 前补跑（O6）。
- 真实 GUI 视觉走查：未在 Xvfb 下启动窗口展开菜单；视图真实性基于 GPUI 组件 / 交互原语静态核对。
- 上游 oracle 菜单帧并排像素级比对：未执行；菜单顺序 / 层级 / 分隔符已对照 XML 源码与规格文本核对。
- 图标 SVG 渲染、勾选态、运行期只读门控、动态子菜单内容填充：均按边界归 T8.5/T8.3/T8.6/数据层。
