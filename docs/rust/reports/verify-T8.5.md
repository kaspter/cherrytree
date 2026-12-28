# verify-T8.5 — 独立复核记录（C/AV 只读复核）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；本轮为**单轮聚焦、只读静态复核**，
  未编译、未运行 cargo test / fmt / clippy / smoke，未修改任何业务代码、worktree 文件、
  status、既有报告、任务卡或 spec。
- 评审对象：
  - worktree：`/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T8.5`
  - 分支 `agent/T8.5`，复核 commit `419017688926f57aad5ab510c2c3e6dc23d66007`（短 `41901768`），
    基线 `aa764079`（主仓库当前 HEAD，已含 T8.1）。
  - diff 命令：`git -C <worktree> diff aa764079..41901768`。
- 任务卡：`docs/rust/plan/tasks/T8.5.md`；交接：`docs/rust/plan/handoff/T8.5.md`；
  实现报告：`docs/rust/reports/T8.5.md`；规格索引：`docs/rust/spec/ui-assets/themes-css.md`、
  `icons.md`、`actions.json`、`docs/rust/spec/ui-parity-matrix.md`。
- 上游只读对照：`out/oracle-src/src/ct/ct_main_win.cc:867-920`、`ct_const.h:70-133`、
  `ct_config.h:112-122, 224-234`；`out/oracle-src/styles/`、`icons/`、`data/`。
- 复核口径：任务卡「写域（严格隔离）」「验收命令 / 检查」「真实界面与固定尺寸截图对照要求」
  「六条完成标准适用性」「禁止 / 边界」节；计划 §17.1 六条完成标准、§17.4 M8 表。
  未复跑的命令记 NOT RE-VERIFIED（静态核对），不冒充已执行。

## 1. 结论

**PASS WITH NOTES（通过，附观察项；无阻断项）。**

T8.5 在写域内把上游主题方案索引、树浏览器四套固定调色板 token、动态 CSS 控件度量、
六类字体角色表与 254 条动作→stock 图标索引接入 ct-ui；全部为 display-free 纯数据/纯逻辑，
未挂 GPUI 视图、未改 `app.rs`、未新增入口或三方依赖。调色板 hex、字体默认值、默认方案映射、
12 个内嵌方案 id/显示名/SHA-256、135 个被引用 stock 名均与上游及 P0.2 索引逐项核对一致；
缺口资产（Breeze Light/Dark、48px、ico、styles4.css/script3.js/user-style.xml）已逐项登记，
无编造资源。真实窗口渲染与 1280×800 截图如实标注 blocked on T8.6，未以占位色块/静态图冒充。

不阻断本任务交接；A0 在 M8 Gate 前须补跑全量 `cargo test -p ct-ui`（见 O4），
并择机修正观察项 O1（报告内声明的 CSS 声明条数与代码不符）、O2（选择器粒度退化在 T8.6 集成时
需恢复变体类）。

## 2. 逐维度复核表

| # | 维度 | 判定 | 证据与说明 |
| --- | --- | --- | --- |
| 1 | 正确性：主题/调色板/字体/CSS token/图标映射对齐上游与 P0.2 索引；数据可运行期解析；缺口如实登记 | **PASS** | 见 §2.1–§2.4。调色板 hex、字体键与默认描述、默认方案映射、方案索引哈希、动作图标 stock 名全部核对一致；解析函数均返回 `Option`，缺口表 `MISSING_ACTION_ICONS` 与运行期实算缺口在测试中断言相等。 |
| 2 | 真实界面：样式表是否仅为 display-free 数据层；挂载与 1280×800 截图是否如实标 blocked on T8.6，无占位/静态图冒充 | **PASS** | `style_sheet.rs` 模块头注释明确「no GPUI view, no embedded font or icon asset」；代码内无 gpui 实体/窗口构造、无字体/图标二进制嵌入、无静态图片资源引用。报告 §6、handoff Open items 首条、报告 §8 首行均把主窗真实主题渲染与截图对照标为 blocked on T8.6；本轮未采集帧、未写 `out/ui-baseline/rustct/T8.5-*`，未以静态图冒充对照。 |
| 3 | 写域：是否仅改允许文件；有无触碰 app.rs/commands.rs/其他 crate/Cargo.toml/lock/scripts/status/spec/既有报告；有无夹带未批依赖/unsafe | **PASS** | `git diff --name-only aa764079..41901768` 仅 7 个文件：`crates/ct-ui/assets/README.md`、`crates/ct-ui/src/lib.rs`、`crates/ct-ui/src/style_sheet.rs`、`crates/ct-ui/src/theme.rs`、`crates/ct-ui/tests/theme_assets.rs`、`docs/rust/plan/handoff/T8.5.md`、`docs/rust/reports/T8.5.md`。`numstat` 全部为纯增量（合计 1597 insertions / 0 deletions）。`app.rs`、`commands.rs`、`keys.rs`、`i18n.rs`、`shell_state.rs`、`tree/icons.rs`、`build.rs`、`Cargo.toml`、`Cargo.lock`、`scripts/**`、`status.json`、spec、fixtures、`decisions.md`/`known-diffs.md`/`blockers.md`、既有 Gate 报告 diff 行数均为 0。生产代码无 `unsafe`；crate 级 `#![forbid(unsafe_code)]` 保留；未新增三方依赖。 |
| 4 | 测试证据：静态核对报告声明的测试数/命令与代码一致；全量未跑与 A0 Gate 前补跑要求是否登记 | **PASS（静态核对；运行结果 NOT RE-VERIFIED）** | 静态计数：`tests/theme_assets.rs` 共 8 个 `#[test]`，与报告「8 passed / 0 failed」一致；`crates/ct-ui/src/` 内 `#[test]` 共 122，与报告「122 passed（既有 lib 测试无回退）」一致。声明命令（`--test theme_assets`、`--lib`、`fmt --check`、`clippy --all-targets -D warnings`）与任务卡验收命令对应。报告 §5 末段如实登记全量 `cargo test -p ct-ui` 本轮未跑（LTO 逐个链接测试二进制），归 A0 Gate 前补；理由（改动仅限新增纯数据模块与集成测试，不触及其他 display-free 模型）与写域核对结果相符。 |
| 5 | 六条完成标准适用性：T8.5 阶段真实窗口证据归 T8.6，是否如实标注、不冒充完成 | **PASS（边界成立）** | 标准 1（真实界面可见）：本任务不交付视图消费方，`style_sheet` 仅提供解析后数据，handoff §T8.6 挂载片段明确「归 T8.6 实现，本任务不改 app.rs」；标准 2（端到端可操作）：菜单/工具栏/命令接线归 T8.2/T8.3/T8.6，报告 §8 逐项标 blocked；标准 3（资产一致）：12 方案/372 SVG/11 樱桃图标索引与上游一一对应；标准 4（固定尺寸截图对照）：本轮无帧，报告 §6 给出 T8.6 合并后的 Xvfb 1280×800 采集流程与 `NOT VERIFIED` 口径，无基准主题不冒充对照；标准 5（门禁不降级）：未放宽阈值/删断言/跳失败测试；标准 6（禁止 placeholder 进 Gate）：未把数据表/逻辑钩子表述为界面完成。 |
| 6 | 阻断项与观察项判定 | **无阻断项；5 条非阻断观察项（O1–O5）** | 见 §3、§4。 |

### 2.1 调色板 token 对照（`theme.rs` `TreePalette::colors()` ↔ `themes-css.md` §2 ↔ `ct_const.h`）

| 调色板 | 前景 | 背景 | 选中前景 | 选中背景 | cursor | 当前行 | 行号前景 | 行号背景 | 判定 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Light | `#0b0c0c` | `#e0e0e0` | `#e0e0e0` | `#5294e2` | — | — | — | — | 与 spec/`TREE_TEXT_LIGHT_*` 一致 |
| Dark | `#ffffff` | `#001b33` | `#001b33` | `#5294e2` | — | — | — | — | 与 spec/`TREE_TEXT_DARK_*` 一致 |
| UserStyle1 | `#ffffff` | `#000000` | `#ffffff` | `#0088ff` | `#ffffff` | `#003b70` | `#777777` | `#000d1a` | 与 spec/`USER_STYLE_*` 数组一致 |
| UserStyle2 | `#000000` | `#ffffff` | `#ffffff` | `#43ace8` | `#000000` | `#eef6ff` | `#000000` | `#d6d2d0` | 与 spec/`USER_STYLE_*` 数组一致 |

上游未设值的 Light/Dark cursor/current-line/行号 token 以 `None` 表达，未臆造颜色；
`None` 语义在结构体 doc 注释中说明。

### 2.2 默认方案映射（`theme.rs` 常量 ↔ `ct_config.h:116-119` ↔ spec §3.1）

| 视图 | 配置键 | 代码常量 | 上游默认 | 判定 |
| --- | --- | --- | --- | --- |
| Rich Text | `rtStyleScheme` | `DEFAULT_SCHEME_RICH_TEXT = "user-1"` | `user-1` | 一致 |
| Plain Text | `ptStyleScheme` | `DEFAULT_SCHEME_PLAIN_TEXT = "user-1"` | `user-1` | 一致 |
| Table | `taStyleScheme` | `DEFAULT_SCHEME_TABLE = "user-2"` | `user-2` | 一致 |
| CodeBox | `coStyleScheme` | `DEFAULT_SCHEME_CODEBOX = "cobalt-darkened"` | `cobalt-darkened` | 一致 |

### 2.3 字体角色表（`FontRole` ↔ `ct_const.h:74-79` ↔ spec §5）

| 角色 | 配置键 | 上游默认 | 判定 |
| --- | --- | --- | --- |
| RichText | `rtFont` | `Sans 11` | 一致 |
| PlainText | `ptFont` | `Sans 11` | 一致 |
| Tree | `treeFont` | `Sans 10` | 一致 |
| CodeBox | `codeFont` | `Monospace 11` | 一致 |
| Terminal | `vteFont` | `Monospace 10` | 一致 |
| Monospace | `monospaceFont` | `Monospace 11` | 一致 |

### 2.4 动作图标索引（`ACTION_ICONS` ↔ `actions.json` ↔ `icons.md` §3）

- 静态比对：`actions.json` 共 254 条带 image 的注册表项（253 个动作 id，1 个双变体），
  135 个被引用 stock 名；`ACTION_ICONS` 同为 254 对、253 个 id、135 个 stock 名。
  双向差集为空；除 `toggle_show_mainwin` 外 stem 全部一致。
- `toggle_show_mainwin`：上游注册表引用特殊符号 `CtConst::APP_NAME`，按 `icons.md` §3/§4
  解析为应用 logo `cherrytree`（`icons/cherrytree.svg`）；代码与测试断言一致。
- 135 个 stock 名在 `crates/ct-ui/assets/icons/` 372 个根 SVG 中全部存在（磁盘名差集为空）；
  11 个樱桃色循环图标（`cherry_red`…`cherry_grey`）全部内嵌，与 `icons.md` §2 表一致。
- `menubar_in_titlebar` 双变体 `ct_mb_in_tb_no` / `ct_mb_in_tb_yes` 两条均登记，测试断言
  变体顺序与可解析性。
- 解析链：`icon_for_action` → `icon_bytes`（基线 `tree/icons.rs:297` 既有函数，未改）；
  `resolve_action_icon` 对无图标/缺失资产返回 `None`；未实现的 stock 名登记在
  `MISSING_ACTION_ICONS`，当前为空集；测试用运行期实算缺口与登记表做相等断言。

### 2.5 CSS 声明与度量表对照（`CSS_DECLARATIONS` / `METRICS` ↔ `ct_main_win.cc:867-910`）

- 字体规则（rich/plain/code 视图、codebox、tree、table-light）、树面板前景/背景、
  选中态前景/背景、树滚动面板/头部面板背景、头部按钮 margin/padding、状态栏 margin、
  滚动条滑块 min-width/min-height、表头加粗、表格网格背景/边框、工具栏 padding、
  工具栏按钮 padding、toolbar4 按钮 margin/padding/min-size、分组圆角、左右成员
  radius/padding/负 margin/分隔线、菜单按钮边框/padding、分隔符 margin/min-width、
  textview 边框透明背景，逐条与上游 `css_str` 拼接序列核对一致。
- 不可表达项（`:selected` 选中态、GTK<4 底部留白 400px/0、滚动条滑块尺寸、负 margin 重叠）
  均标 `expressible=false` 且带备注，无静默降级；测试断言「非 expressible 规则必须有缺口备注」。
- `METRICS` 数值与上游 CSS 一致：头部按钮 margin 2px、padding `0 4px 0 4px`；
  工具栏按钮 padding `0 2px 0 2px`、min 20×20；分组圆角 3px；分隔符 margin `0 3px 0 3px`、
  min-width 1px；网格 `#cccccc` / `1px solid gray`；底部留白 400px。
- 内嵌方案资产：12 个 scheme XML 与 `out/oracle-src/styles/` 逐字节 `cmp` 一致；抽查
  Amy/classic/cobalt-darkened/kate 的 SHA-256 前 16 位与 spec §3 表一致。

## 3. 阻断项（BLOCKER = 0）

无。

## 4. 非阻断观察项（Non-blocking observations）

- **O1 — 报告内 CSS 声明条数声明为 43，代码实际为 42。**
  现状：`docs/rust/reports/T8.5.md` §1、§3 写「43 条上游动态 CSS 声明」「CSS_DECLARATIONS(43)」；
  静态计数 `CSS_DECLARATIONS` 常量数组共 42 个 `CssDeclaration`（另 1 处命中为结构体定义）。
  42 条与上游 `ct_main_win.cc:871-910` 可转录规则一一对应（见 §2.5），代码无缺失。
  建议：A0 收口时把报告条数更正为 42；不构成合入阻断。

- **O2 — 部分选择器相对上游做了类名折叠，变体关联只存在于备注文本。**
  现状：上游 `.ct-view-panel.ct-view-rich-text` / `.ct-view-panel.ct-view-plain-text` /
  `.ct-view-panel.ct-view-code` 三个变体选择器，在表中折叠为共享的 `VIEW_PANEL`
  (`.ct-view-panel`)，变体仅由 `note` 文本区分；`.ct-table grid` 折叠为 `.ct-table`；
  `.ct-status-bar bar` 折叠为 `.ct-status-bar`。当前为 display-free 数据表，消费方尚未落地。
  建议：T8.6 集成时按备注恢复变体类选择器（rich/plain/code、table grid、status-bar bar），
  避免在视图层丢失变体归属；若 GPUI 侧无对应类机制，按 known-diffs 候选登记。

- **O3 — 上游 Win32 专用进度条规则未转录。**
  现状：`ct_main_win.cc:891-894`（`#if defined(_WIN32)`）为 `.ct-status-bar progressbar trough,
  progressbar progress { min-height: 16px; }`；本任务表内未收录。本仓库范围为 Linux/Android，
  不移植 Windows 资产，遗漏可接受；建议在 known-diffs 候选或后续任务卡中显式记为
  consciously omitted，避免后续审计误判为缺口。

- **O4 — 全量 ct-ui 测试未在最终改动后复跑（须 A0 Gate 收口）。**
  现状：本轮仅静态核对测试计数（8 + 122），`cargo test -p ct-ui --offline --locked` 全量套件、
  `fmt --check`、`clippy -D warnings` 均未执行（NOT RE-VERIFIED）。报告 §5 已如实登记全量未跑
  与 A0 Gate 前补跑要求。建议：M8 Gate 前由 A0 执行
  `source scripts/m4-env.sh && flock /tmp/ct-cargo.lock cargo test -p ct-ui --offline --locked`，
  留退出码与日志；若任一 display-free 套件回归，按根因回到本任务分支处理。

- **O5 — 上游行号引用存在小幅区间偏差。**
  现状：报告/handoff 引用 `ct_const.h:113-131`、`ct_const.h:111-133`；实际调色板常量区间为
  `ct_const.h:109-133`（`NUM_USER_STYLES` 及 `USER_STYLE_*` 数组）。规格 `themes-css.md` §2
  自身标注 `118-133`。属文档精度问题，不影响数据正确性；建议后续引用统一到 spec 区间。

## 5. 证据清单

### 5.1 代码与文档（worktree `41901768`）

| 项 | 位置 |
| --- | --- |
| 树浏览器配色 token 结构体 / 四套调色板 / 四个默认方案 id | `crates/ct-ui/src/theme.rs:294-483`（基线 API 未改） |
| CSS 类名表（22 + `ALL`）/ 声明表 / 度量表 / 字体角色 / 动作图标索引 / 解析函数 | `crates/ct-ui/src/style_sheet.rs:23-813` |
| 模块最小导出 | `crates/ct-ui/src/lib.rs:20-22, 46`（`pub mod style_sheet;`） |
| headless 断言（8 个 `#[test]`） | `crates/ct-ui/tests/theme_assets.rs:35-264` |
| 内嵌资产索引与缺口登记 | `crates/ct-ui/assets/README.md:1-67` |
| 任务卡 / 交接 / 实现报告 | `docs/rust/plan/tasks/T8.5.md`、`docs/rust/plan/handoff/T8.5.md`、`docs/rust/reports/T8.5.md` |

### 5.2 上游对照（只读快照 `out/oracle-src/`）

| 口径 | 位置 |
| --- | --- |
| 动态 CSS 拼接序列（字体/配色/度量/工具栏/分隔符/透明边框） | `src/ct/ct_main_win.cc:867-920` |
| 字体默认值常量 | `src/ct/ct_const.h:74-79` |
| 树浏览器 Light/Dark/User1/User2 颜色常量 | `src/ct/ct_const.h:109-133` |
| 默认方案映射 | `src/ct/ct_config.h:116-119` |
| 树面板配置键默认值 | `src/ct/ct_config.h:224-231` |
| 动作图标注册表 image 字段 | `docs/rust/spec/ui-assets/actions.json`（P0.2 冻结索引） |
| 135 stock 名用途 / 11 樱桃图标 / 缺口集 | `docs/rust/spec/ui-assets/icons.md` §2-§4 |
| 方案 id/显示名/SHA-256 索引 | `docs/rust/spec/ui-assets/themes-css.md` §3 |
| 资产 parity 状态 | `docs/rust/spec/ui-parity-matrix.md` §19、§20.1-§20.5 |

### 5.3 本轮执行的只读核对命令

```bash
git -C <worktree> rev-parse HEAD
git -C <worktree> diff --name-only aa764079..41901768
git -C <worktree> diff --numstat aa764079..41901768
git -C <worktree> diff aa764079..41901768 -- crates/ct-ui/src/theme.rs
grep -nE 'unsafe|no_mangle|unwrap\(\)|\.expect\(|panic!|unreachable!' \
    crates/ct-ui/src/style_sheet.rs crates/ct-ui/src/theme.rs
grep -rc '#[test]' crates/ct-ui/src/ crates/ct-ui/tests/theme_assets.rs
# ACTION_ICONS ↔ actions.json 双向差集与 stem 比对（python3 静态解析）
# 135 stock 名 ↔ assets/icons/*.svg 磁盘名差集
cmp out/oracle-src/styles/*.xml out/worktrees/T8.5/crates/ct-ui/assets/themes/*.xml
sha256sum out/worktrees/T8.5/crates/ct-ui/assets/themes/{Amy,classic,cobalt-darkened,kate}.xml
wc -l out/oracle-src/data/{styles4.css,script3.js,user-style.xml}
ls out/oracle-src/icons/Breeze_Light_icons out/oracle-src/icons/Breeze_Dark_icons \
    out/oracle-src/icons/48px | wc -l
git -C <worktree> status --short           # 空（worktree 干净，无未提交改动）
```

### 5.4 未复跑/未验证项（NOT RE-VERIFIED）

- `cargo test -p ct-ui --test theme_assets`、`cargo test -p ct-ui --lib`、全量
  `cargo test -p ct-ui`、`cargo fmt --check -p ct-ui`、`cargo clippy -p ct-ui --all-targets
  -- -D warnings`：本轮未执行，结论基于静态代码/计数与报告自述；计数与报告声明一致（§2 维度 4）。
- 真实 GUI 视觉走查与 Xvfb 1280×800 帧采集：未执行；报告/handoff 已标 blocked on T8.6。
- GPUI 样式表达缺口是否进入 `known-diffs.md`：由 A0/AV 裁定，本任务未改动该文件（写域隔离）。

## 6. 复核产物哈希

- 复核 commit：`419017688926f57aad5ab510c2c3e6dc23d66007`（分支 `agent/T8.5`，基线 `aa764079`）。
- 本复核报告：`docs/rust/reports/verify-T8.5.md`（主仓库，保持 untracked）；
  SHA-256 见交付摘要（落盘后 `sha256sum` 实测）。
