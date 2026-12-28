# verify-T8.4 — 独立复核记录（C/AV 只读复核）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；本轮为**单轮聚焦、只读静态复核**，
  未编译、未运行 cargo test / fmt / clippy / smoke，未修改任何业务代码、worktree 文件、
  status、既有报告、任务卡或 spec。
- 评审对象：
  - worktree：`/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T8.4`
  - 分支 `agent/T8.4`，复核 commit `c0f875edbeb2a665619263114522d1b40087e6cb`（短 `c0f875ed`），
    基线 `aa764079`（T8.1 收口后 `reimpl`）。
  - diff 命令：`git -C <worktree> diff aa764079..c0f875ed`。
- 任务卡：`docs/rust/plan/tasks/T8.4.md`；交接：`docs/rust/plan/handoff/T8.4.md`；
  实现报告：`docs/rust/reports/T8.4.md`；规格索引：`docs/rust/spec/statusbar-navigation.md`、
  `docs/rust/spec/i18n.md`、`docs/rust/spec/config-keys.md`、
  `docs/rust/spec/ui-assets/actions.json`、`docs/rust/spec/ui-assets/shortcuts.md`、
  `docs/rust/spec/ui-parity-matrix.md`。
- 上游只读对照：`out/oracle-src/src/ct/ct_main_win.cc:1618-1680`
  （`update_selected_node_statusbar_info`）、`ct_main_win_file.cc:29-102`
  （`window_title_update`）、`:34` 脏态不反推注释、`:119/:168` 脏标记口径、
  `ct_config.h:269`、`ct_config.cc:430-445, 790-810`、`ct_treestore.cc:480-512`。
- 复核口径：任务卡「写域（严格隔离）」「验收命令 / 检查」「真实界面与固定尺寸截图对照要求」
  「六条完成标准适用性」「禁止 / 边界」节；计划 §17.1 六条完成标准、§17.4 M8 表。
  未复跑的命令记 NOT RE-VERIFIED（静态核对），不冒充已执行。

## 1. 结论

**PASS WITH NOTES（通过，附观察项；无阻断项）。**

T8.4 在写域内把状态栏从 app 内联投影升级为 `statusbar.rs` 独立、可复用的 display-free
组件模型（段模型 `StatusBarSection` / 段访问器 / `StatusBarViewModel` / 可见性开关），
并新建 `title_bar.rs` 承担上游 `window_title_update()` 等价的窗口标题派生。字段顺序、
条件段开关、时间戳口径、i18n 回退与上游 `ct_main_win.cc:1618-1680` 逐项对齐；标题派生
覆盖空文档 / 干净带路径 / 目录隐藏 / 脏前缀 / 保存清前缀 / 新建无路径 / 菜单栏隐藏带快捷键 /
无快捷键延迟 / 本地化 / ShellState 派生各分支；脏态只从 `DocumentLifecycle` 读取，
未从标题文本反推。两个组件均不持有 GPUI 类型，真实视图挂载与 1280×800 截图如实标注
blocked on T8.6，未以占位文本 / 静态图冒充。

不阻断本任务交接；A0 在 M8 Gate 前须补跑全量 `cargo test -p ct-ui`（见 O5），
并在 T8.6 集成时顺带核对观察项 O1–O4。

## 2. 逐维度复核表

| # | 维度 | 判定 | 证据与说明 |
| --- | --- | --- | --- |
| 1 | 正确性：状态栏字段/顺序/配置开关/时间戳/i18n 回退对齐上游；标题派生各分支正确；脏态只从 DocumentLifecycle 读取而非标题文本反推 | **PASS** | 见 §2.1–§2.3。七段顺序与条件跳过规则、分隔符、类型标签映射、子节点 direct/total 口径、时间戳 `> 0` 守卫与 `timestamp_format`、i18n 缺译回退 msgid 均与上游一致；标题四段派生顺序、`win_title_doc_dir` 开关、品牌/版本、菜单栏隐藏提示与上游一致；`title_prefix()`/`save_needed()` 直读生命周期，无标题文本解析路径。 |
| 2 | 真实界面：是否仅为 display-free 模型/视图数据；挂载与 1280×800 截图是否如实标 blocked on T8.6；有无占位/静态图冒充 | **PASS** | 两个模块源码无 `gpui` 导入、无窗口/实体构造、无静态图片资产引用；`title_bar.rs` 模块头注释明确 display-free、T8.6 挂槽位。报告 §5、handoff Open items 首条、报告 §7 均把主窗真实挂载（状态栏 vbox 槽位、标题进 `WindowOptions`）标为 blocked on T8.6；本轮未采集帧、未写 `out/ui-baseline/rustct/T8.4-*`，未以静态图冒充对照。 |
| 3 | 写域：是否仅改允许文件（含 lib.rs 最小 mod 导出）；有无触碰 app.rs/shell_state.rs 结构/commands/keys/theme/其他 crate/Cargo.toml/lock/scripts/status/spec/既有报告；有无 unsafe/新依赖 | **PASS** | `git diff --name-only aa764079..c0f875ed` 仅 6 个文件：`crates/ct-ui/src/lib.rs`（+1，`pub mod title_bar;`）、`crates/ct-ui/src/statusbar.rs`（增量）、`crates/ct-ui/src/title_bar.rs`（新建）、`crates/ct-ui/tests/statusbar_title.rs`（新建）、`docs/rust/plan/handoff/T8.4.md`、`docs/rust/reports/T8.4.md`。`app.rs`、`lifecycle.rs`、`shell_state.rs`、`config.rs`、`commands.rs`、`keys.rs`、`theme.rs`、其他 crate、`Cargo.toml`、`Cargo.lock`、`scripts/**`、`status.json`、spec、fixtures、`decisions.md`/`known-diffs.md`/`blockers.md`、既有 Gate 报告 diff 行数均为 0。生产代码无 `unsafe`；crate 级 `#![forbid(unsafe_code)]` 保留；未新增三方依赖（`ct-storage` 为基线既有依赖）。 |
| 4 | 测试证据：静态核对报告声明测试数与代码一致；全量未跑与 A0 Gate 前补跑登记 | **PASS（静态核对；运行结果 NOT RE-VERIFIED）** | 静态计数：`tests/statusbar_title.rs` 共 24 个 `#[test]`，与报告/handoff「24 passed / 0 failed」一致；`crates/ct-ui/src/` 内 `#[test]` 共 122，与报告「122 passed（既有 lib 测试无回退）」一致；既有 `tests/statusbar_navigation.rs` 共 11 个 `#[test]`，与「11 passed 无回退」一致。声明命令（`--test statusbar_title`、`--test statusbar_navigation`、`--lib`、`fmt --check`、`clippy --all-targets -D warnings`）与任务卡验收命令对应。报告 §4 末段如实登记全量 `cargo test -p ct-ui` 本轮未跑（LTO 逐个链接测试二进制），归 A0 Gate 前补；理由（改动仅限新增纯逻辑模块与集成测试，不触及其他 display-free 模型）与写域核对结果相符。 |
| 5 | 六条完成标准适用性：未冒充真实窗口完成 | **PASS（边界成立）** | 标准 1（真实界面可见）：本任务不交付视图消费方，模型/派生函数为 display-free 数据层，handoff §T8.6 挂载片段明确「归 T8.6 收口集成，本轮不改 app.rs」；标准 2（端到端可操作）：编辑器光标回传、GUI 置脏/保存走查归 M9/T8.6，报告 §7 逐项标 blocked；标准 3（菜单/快捷键/i18n 一致）：状态栏七段 msgid 与内嵌 `zh_CN.po` 逐项命中，`Show Menubar:` msgid 与上游一致；标准 4（固定尺寸截图对照）：本轮无帧，报告 §5 给出 T8.6 合并后的 Xvfb 1280×800 采集流程与 `NOT VERIFIED` 口径，无基准不冒充对照；标准 5（门禁不降级）：未放宽阈值/删断言/跳失败测试；标准 6（禁止 placeholder 进 Gate）：未把模型/逻辑钩子表述为界面完成，未落地字段（进度条/停止按钮、缩放级别、光标行列、快捷键标签）均标 missing/blocked 并指后续任务。 |
| 6 | 阻断项与观察项判定 | **无阻断项；5 条非阻断观察项（O1–O5）** | 见 §3、§4。 |

### 2.1 状态栏字段顺序与条件段对照（`compose_sections` ↔ `ct_main_win.cc:1618-1672`）

| # | 上游字段 | 上游取值/条件 | Rust 实现 | 判定 |
| --- | --- | --- | --- | --- |
| 1 | Node Type | `custom-colors`→`Rich Text`；`plain-text`→`Plain Text`；其余语法 id 原文 | `type_label` 经 `RICH_TEXT_SYNTAX`/`PLAIN_TEXT_SYNTAX` 映射，其余 verbatim | 一致 |
| 2 | Tags | 仅当 tags 非空 | `!data.tags.is_empty()` | 一致 |
| 3 | Spell Check | `enableSpellCheck && get_node_is_text()` | `spell_check_on && is_text_node(data)`；`is_text_node` = RICH/PLAIN，与 `ct_treestore.cc:508-512` 一致 | 一致 |
| 4 | Word Count | `wordCountOn && _uCtActions` | `word_count_on`（`_uCtActions` 非空守卫未复刻，见 O3） | 基本一致 |
| 5 | Date Created | `ts_creation > 0`，`timestampFormat` 格式化 | `data.ts_creation > 0`，`format_timestamp(.., config.timestamp_format)` | 一致 |
| 6 | Date Modified | `ts_last_save > 0`，同上 | `data.ts_last_save > 0`，同上 | 一致 |
| 7 | Subnodes | direct 计数；direct ≠ total 时追加 `/<total>` | `direct_children_count` / `descendant_count`，不等时 `{direct}/{total}` | 一致 |

- 无选中节点（含 node_id 为 None / 查无此节点）：上游 `No Node is Selected`；
  Rust 单段裸消息（`label` 为空、`value` 为译文），文本拼接结果一致。
- 段间分隔符 `  -  `（两个空格 + 连字符 + 两个空格）：与 `labels::SEPARATOR` 一致。
- 配置快照（`StatusbarConfig::from_file`）分组与上游 `ct_config.cc` 一致：
  `state/statusbar_visible`、`misc/word_cnt`、`editor/timestamp_format`、
  `editor/enable_spell_check`、`editor/spell_check_lang`；默认值对齐
  `config-keys.md` §3.1/§3.2/§3.3。
- i18n：标签经 `i18n.tr(msgid)` 解析，缺译/空译文回退英文 msgid（`i18n.rs:112-114`）；
  七段 msgid 在 `crates/ct-ui/assets/po/zh_CN.po` 逐项命中（节点类型/标签/拼写检查/
  字数/创建日期/修改日期/子节点）。

### 2.2 标题派生分支对照（`compose` ↔ `ct_main_win_file.cc:29-102`）

| 上游分支 | 上游口径 | Rust 实现 | 判定 |
| --- | --- | --- | --- |
| 脏态前缀 | `get_file_save_needed()` 为真 → `"*"`；注释 `:34`：不从标题文本反推 | `lifecycle.title_prefix()`（`save_needed()` ⇒ `"*"`，否则 `""`）；测试 `title_dirty_state_comes_from_lifecycle_not_text` 锁定来源 | 一致 |
| 文件名段 | 路径非空 → `file_name + " - "` | `lifecycle.path()` 为 Some；非空 name 时 `name + " - "`（空 name 守卫见 O1） | 基本一致 |
| 目录段 | `winTitleShowDocDir` 开启 → `file_dir + " - "` | `config.show_doc_dir` 开启；非空 dir 时 `dir + " - "`（空 dir 守卫见 O1） | 基本一致 |
| 品牌/版本 | `"CherryTree " + CT_VERSION` | `TitleBrand.label + " " + version`，默认 `CherryTree` + `CARGO_PKG_VERSION`（版本常量口径见 O4） | 基本一致 |
| 菜单栏隐藏提示 | `menubarVisible` 为假 → ` - Show Menubar: <shortcut>`；动作缺失兜底 `"?"` | `!menubar.visible && shortcut: Some` → ` - <resolved label> <shortcut>`；`shortcut: None` 整段延迟，未仿制 `"?"`（见 O2） | 基本一致 |
| 空文档/新建无路径 | 路径为空 → 仅品牌段 | `new_empty()`/`new_document()` 无 path，仅品牌段；测试 `title_empty_lifecycle_is_brand_only`、`title_new_document_has_no_file_segment` 锁定 | 一致 |

- `TitleConfig::from_file` 读 `[misc] win_title_doc_dir`，默认 `true`，与
  `ct_config.h:269`（`winTitleShowDocDir{true}`）、`ct_config.cc:810` 一致。
- 脏态来源链路：`window_title_for_state` 直读 `ShellState::lifecycle()` 与
  `visibility.menubar`，标题文本不参与脏态推断；`ShellState` 结构未改（基线
  `shell_state.rs:37, 88`）。
- 快捷键 `toggle_show_menubar = F12`：来源 `docs/rust/spec/ui-assets/shortcuts.md:128`、
  `actions.json:1885`；标签解析归 T8.6，本轮 `MenubarHint.shortcut` 留 `None`。

### 2.3 既有口径保留与回归核对

- 既有 `node_info_text` / `node_info_text_localized` 保留为段拼接结果；
  `node_info_sections` / `node_info_sections_localized` 为新增段访问器。
- 光标行列 `StatusbarModel::update_cursor` 去重口径沿用；`header_title` 未改。
- 既有 `statusbar_navigation` 套件 11 个测试静态计数在位；改动未触及其依赖的模型函数签名。

## 3. 阻断项（BLOCKER = 0）

无。

## 4. 非阻断观察项（Non-blocking observations）

- **O1 — 空文件名 / 空目录段的分隔符守卫与上游略有差异。**
  现状：上游在路径非空时无条件追加 `file_name + " - "`，目录段开启时无条件追加
  `file_dir + " - "`；Rust 在 name 为空时跳过文件名段、dir 为空时跳过目录段。
  裸文件名路径（无父目录）等边界无单测覆盖。属保守守卫，不影响常规带路径文档；
  建议 T8.6 集成时按上游字面口径复核，若需要可补边界用例。

- **O2 — 菜单栏隐藏提示缺动作时未仿制上游 `"?"` 兜底。**
  现状：上游 `pAction ? pAction->get_shortcut(...) : std::string{"?"}`；Rust
  `shortcut: None` 时整段延迟。该偏差已在 handoff §未决问题、报告 §6 显式登记，
  快捷键标签解析归 T8.6；本轮不臆造按键标签的处理符合任务卡「未实现字段标 missing，
  不造假数据」。建议 T8.6 接线 F12 后确认是否需要保留 `"?"` 兜底分支。

- **O3 — Word Count 上游另含 `_uCtActions` 非空守卫，Rust 仅判配置开关。**
  现状：上游 `if (wordCountOn and _uCtActions)`；Rust 条件为 `config.word_count_on`。
  `_uCtActions` 为 shell 动作模型可用性守卫，当前 RustCT 动作模型在壳层就位；
  建议 T8.6/M9 动作模型接线时对齐该可用性口径，避免壳层未就绪时段渲染空值。

- **O4 — 品牌版本默认取 `CARGO_PKG_VERSION`，上游为 `CT_VERSION` 构建常量。**
  现状：`TitleBrand::default().version = env!("CARGO_PKG_VERSION")`；上游拼接
  `CtConst::CT_VERSION`。`TitleBrand` 已留注入位，测试以固定 `1.7.4` 品牌注入；
  建议 T8.6 对齐版本常量口径（发布版本号来源），避免窗口标题版本与上游基准不一致。

- **O5 — 全量 ct-ui 测试未在最终改动后复跑（须 A0 Gate 收口）。**
  现状：本轮仅静态核对测试计数（24 + 122 + 11），`cargo test -p ct-ui` 全量套件、
  `fmt --check`、`clippy -D warnings` 均未执行（NOT RE-VERIFIED）。报告 §4 已如实
  登记全量未跑与 A0 Gate 前补跑要求。建议：M8 Gate 前由 A0 执行
  `source scripts/m4-env.sh && flock /tmp/ct-cargo.lock cargo test -p ct-ui --offline --locked`，
  留退出码与日志；若任一 display-free 套件回归，按根因回到本任务分支处理。

## 5. 证据清单

### 5.1 代码与文档（worktree `c0f875ed`）

| 项 | 位置 |
| --- | --- |
| 状态栏段模型 / 段访问器 / `StatusBarViewModel` / 可见性开关（增量） | `crates/ct-ui/src/statusbar.rs:34-39, 89-178, 341-486` |
| 标题派生：`TitleConfig` / `TitleBrand` / `MenubarHint` / 三入口派生函数（新建） | `crates/ct-ui/src/title_bar.rs:33-194` |
| 模块最小导出 | `crates/ct-ui/src/lib.rs`（+1，`pub mod title_bar;`） |
| headless 断言（24 个 `#[test]`） | `crates/ct-ui/tests/statusbar_title.rs:104-441` |
| 任务卡 / 交接 / 实现报告 | `docs/rust/plan/tasks/T8.4.md`、`docs/rust/plan/handoff/T8.4.md`、`docs/rust/reports/T8.4.md` |

### 5.2 上游对照（只读快照 `out/oracle-src/`）

| 口径 | 位置 |
| --- | --- |
| 状态栏文本组合（七段顺序/条件/分隔符/子节点 direct/total） | `src/ct/ct_main_win.cc:1618-1680` |
| 标题派生（`*` 前缀 / 文件名 / 目录段 / 品牌版本 / 菜单栏隐藏提示） | `src/ct/ct_main_win_file.cc:29-102` |
| 脏态不从标题文本反推注释 | `src/ct/ct_main_win_file.cc:34` |
| 脏标记 / 保存口径 | `src/ct/ct_main_win_file.cc:119` `update_window_save_needed`、`:168` `get_file_save_needed` |
| `win_title_doc_dir` 配置（`misc` 组，默认 true） | `src/ct/ct_config.h:269`、`ct_config.cc:445, 810` |
| 文本节点判定（RICH/PLAIN） | `src/ct/ct_treestore.cc:480-512` |
| 状态栏布局（左光标 / 中节点信息 / 右进度条·停止按钮） | `src/ct/ct_main_win.cc:936-959`；`spec/statusbar-navigation.md §2.1` |
| `toggle_show_menubar` 快捷键 `F12` | `docs/rust/spec/ui-assets/shortcuts.md:128`、`actions.json:1885` |
| 状态栏 / 标题 parity 状态 | `docs/rust/spec/ui-parity-matrix.md` §1.1、§4.1–4.4、§24.5 |

### 5.3 本轮执行的只读核对命令

```bash
git -C <worktree> rev-parse HEAD
git -C <worktree> diff --name-only aa764079..c0f875ed
git -C <worktree> diff --numstat aa764079..c0f875ed
git -C <worktree> diff aa764079..c0f875ed -- crates/ct-ui/src/statusbar.rs
git -C <worktree> show HEAD:crates/ct-ui/src/title_bar.rs
grep -nE 'unsafe|no_mangle|panic!|unreachable!' crates/ct-ui/src/title_bar.rs crates/ct-ui/src/statusbar.rs
grep -rc '#[test]' crates/ct-ui/src/ crates/ct-ui/tests/statusbar_title.rs crates/ct-ui/tests/statusbar_navigation.rs
grep -n 'Show Menubar\|节点类型\|标签\|字数\|创建日期\|修改日期\|子节点' crates/ct-ui/assets/po/zh_CN.po
grep -n 'menubar\|statusbar' crates/ct-ui/src/config.rs
git -C <worktree> status --porcelain          # 空（worktree 干净，无未提交改动）
sha256sum crates/ct-ui/src/statusbar.rs crates/ct-ui/src/title_bar.rs \
    crates/ct-ui/src/lib.rs crates/ct-ui/tests/statusbar_title.rs
```

### 5.4 未复跑 / 未验证项（NOT RE-VERIFIED）

- `cargo test -p ct-ui --test statusbar_title`、`cargo test -p ct-ui --test statusbar_navigation`、
  `cargo test -p ct-ui --lib`、全量 `cargo test -p ct-ui`、`cargo fmt --check -p ct-ui`、
  `cargo clippy -p ct-ui --all-targets -- -D warnings`：本轮未执行，结论基于静态代码/计数与
  报告自述；计数与报告声明一致（§2 维度 4）。
- 真实 GUI 视觉走查与 Xvfb 1280×800 帧采集：未执行；报告/handoff 已标 blocked on T8.6。
- 多文件目录标题段（路径为目录时的文件名/目录专用口径）：本轮按 `file_name`/`parent`
  通用口径派生，归 T8.6 集成核对（报告 §6 已登记）。

## 6. 复核产物哈希

- 复核 commit：`c0f875edbeb2a665619263114522d1b40087e6cb`（分支 `agent/T8.4`，
  基线 `aa764079bec52c8a020f7c7707582432b67a2dcb`）。
- 变更源码 SHA-256（worktree `c0f875ed`，复核时点实测）：
  - `crates/ct-ui/src/statusbar.rs`：`99934b4ef788580023d700d1f70f73e717f6fbe959ec180a0c5fda678971aab1`
  - `crates/ct-ui/src/title_bar.rs`：`a22ecc604d2ce37d9f177e95821e0860159e42f97039436ced263b03831c0567`
  - `crates/ct-ui/src/lib.rs`：`361638dfaeaeded4f6980018cd13b4965a63874026266f70c188d3b362b6189f`
  - `crates/ct-ui/tests/statusbar_title.rs`：`42ed1b6cce9e73386f853bbf9a09fda7f0354b41ab130316f45621c77b559ea8`
- 本复核报告：`docs/rust/reports/verify-T8.4.md`（主仓库，保持 untracked）；
  SHA-256 见交付摘要（落盘后 `sha256sum` 实测）。
