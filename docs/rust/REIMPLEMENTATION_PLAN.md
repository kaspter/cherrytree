# CherryTree Rust 重实现开发计划（AI Agent 执行版）

> 计划对象：`kaspter/cherrytree` 分支 `RustCT`（空树起点 `60227de2`），上游基线 `giuspen/cherrytree` `master` @ `1d4923ea`（2026-12-24，最近 tag `v1.7.4`）
> 版本：**v3.0（2026-12-28）**，替代 v2.0；v3.0 按 AH/北仑 2026-12-28 指令重基线，保留 M0–M7 归档记录，新增 **P0 差异基线与设计资产冻结 + M8 主窗口真实外壳 + M9 树侧栏与编辑交互闭环 + M10 富内容编辑界面 + M11 对话框与附属功能 + M12 视觉与行为全量复刻 + M13 发布与安装验收**（详见 §17、`decisions.md` D8）；编排体系参考 `kaspter/bmlvoi` 仓库 `usound` 分支的 AI Agent 执行版计划（角色分工、AU 计量、任务卡与 handoff、status.json 单一进度源、Gate 自动判定、决策默认值）
> 技术栈：Rust + GPUI（经 gpui-kit 0.10.0，内含 gpui-pre 0.3.12）+ gpui-rich 0.1.0-pre.3 + rusqlite 0.44.0；依赖版本见 §3.1，unsafe 禁令见 §3.2
> 修订：2026-12-26 T0.3 spike 后将 §3.1 GPUI 依赖基线由 `gpui 0.3.0 + gpui-kit 1.1.0` 修正为 `gpui-kit 0.10.0（gpui-pre 0.3.12）+ gpui-rich 0.1.0-pre.3`（不直接依赖 gpui），证据见 `docs/rust/spikes/gpui-linux.md`
> 执行主体：AI Agent（A0 编排、W1/W2 Worker、AV 独立验证）与人工审批者 AH
> 计量单位：**AU（Agent 工作单元）**，共 **127 AU**（估算），关键路径 **28 AU**；不使用人天、人月或自然周

---

## 0. 使用方式（先读这一节）

1. 阅读顺序：`docs/rust/plan/status.json` → 本计划 §7–§9 → §10 任务表 → `docs/rust/plan/tasks/Tx.y.md` → 附录 A 证据与复现命令 → 仓库基线代码。
2. 每个任务在 `docs/rust/plan/tasks/Tx.y.md` 落一张任务卡（模板见附录 B.3），字段必须含：目标、依赖、写域、输入证据、实现步骤、验收命令、交付物、禁止边界、失败升级。任务卡缺失字段视为未开工。
3. 所有任务完成以**可重跑命令退出码 0** 为准，不采信「已手动验证」类口头结论；阈值以 `docs/rust/spec/acceptance.md`（M0 冻结）为唯一口径。
4. 所有关于上游行为的结论必须带证据等级：`[H]` 上游头文件、常量、建表语句；`[S]` 上游 C++ 实现与测试源码；`[T]` 上游 tests fixtures；`[O]` 原版二进制或 CLI 的实际输出。不得把 `[O]` 或 `[S]` 推断写成 `[H]`。
5. 目标不是逐行翻译 C++，而是按行为规格写 Rust 原生实现。上游 C++ 只作为规格来源与 oracle；引用代码片段须在提交信息注明出处文件与行号，整体沿用 GPL-3.0。
6. 本文件后续变更走 §16 变更控制，不直接静默改口径。

## 1. 复刻定义与验收口径

### 1.1 交付目标

交付一套在 Linux 上运行、与 CherryTree v1.7.4 行为等价、格式兼容的 Rust 桌面笔记应用（GPUI + gpui-rich + rusqlite），覆盖：`.ctb` / `.ctd` / `.ctx` / `.ctz` / 目录多文件读写、节点树管理、自由富文本编辑（字符格式、列表、代码框、重轻表格、图片、锚点、嵌入文件、LaTeX 锚点）、剪贴板、查找替换、12 个导入器、txt/html/pdf 导出、命令面板、首选项、多节点编辑、配置与备份，并通过 L0 构建、L1 数据兼容、L2 headless 行为、L3 交互回放、L4 体验走查五层验证。

### 1.2 验收口径

- **不要求文档文件逐字节相同**（SQLite 与 XML 的节点顺序、时间戳、临时属性都不稳定）；要求 canonical dump 语义等价、与原始表行/XML 树逐字段一致、与原版双向互读。
- L1 的 diff 必须为 0；L2 的输出在规范化时间戳与临时路径后必须一致；L3 的操作回放 dump 必须一致；阈值与判定脚本在 M0 末冻结进 `docs/rust/spec/acceptance.md`。
- 阈值变更必须写入 `docs/rust/plan/decisions.md`（含原因与批准人），不得在任务内自行放宽。

### 1.3 范围边界

| 在范围内 | 不在范围内 |
| --- | --- |
| `.ctb` / `.ctd` / `.ctx` / `.ctz` / 目录多文件读写与互读 | Windows、macOS 打包与适配 |
| 节点树、节点属性、书签、节点链接、多节点编辑 | GTK3 / GTK4 双栈兼容 |
| 自由富文本：字符格式、列表、代码框、重/轻表格、图片、锚点、嵌入文件、LaTeX 锚点 | 移动端外壳（Android 只保留 core 无平台依赖的接口预留） |
| 剪贴板、查找替换、拼写检查、导入、导出、打印、命令面板、首选项、备份 | 原版内部未公开的调试接口与测试专用入口 |
| 三方依赖基线与 unsafe 禁令、canonical dump 与 oracle 比对体系 | 重训或替换上游算法、修改 CherryTree 文件格式定义 |

## 2. 上游盘点和任务切分依据

`src/ct` 共 101 个 `.cc/.h`、59,520 行（不含 `src/7za` 与两个子模块）；`tests` 下 12 个测试文件 4,793 行，fixtures 在 `tests/data_данные`。`src/7za` 是打包的 7-Zip，`src/spdlog`、`tests/googletest` 是子模块；`sandbox/` 是其它语言的旧原型，只作参考，不移植。

| 上游文件 | 行数 | 职责 | 落点 crate |
| --- | --- | --- | --- |
| `ct_types.h`、`ct_const.h` | 568 / 709 | 数据类型、常量、内联标记颜色 | ct-core |
| `ct_treestore.cc` | 1777 | 节点树、buffer 绑定、信号 | ct-core |
| `ct_storage_sqlite.cc` | 1062 | `.ctb` 读写 | ct-storage |
| `ct_storage_xml.cc` | 903 | `.ctd` 读写 | ct-storage |
| `ct_storage_multifile.cc` | 837 | 目录型多文件存储 | ct-storage |
| `ct_storage_control.cc`、`ct_p7za_iface.cc` | 957 + 110 | 存储协调、加密包、备份 | ct-storage |
| `ct_parser.cc`、`ct_parser_text/html/md.cc` | 2652（897 + 511 + 964 + 280） | 富文本标记与导入解析 | ct-format |
| `ct_text_view.cc` | 1412 | 编辑视图、嵌入控件挂载 | ct-editor / ct-ui |
| `ct_clipboard.cc` | 1627 | 富文本、图片、文件剪贴板 | ct-editor |
| `ct_table.cc`、`ct_table_light.cc`、`ct_column_edit.cc` | 763 + 687 + 623 | 重表格、轻表格、列编辑 | ct-editor |
| `ct_codebox.cc` | 480 | 代码框 | ct-editor |
| `ct_image.cc` | 1081 | 图片、锚点、LaTeX 图片 | ct-editor + ct-core 数据层 |
| `ct_list.cc` | 608 | 列表、待办 | ct-editor |
| `ct_actions_find.cc`、`ct_dialogs_find.cc` | 1560 + 1354 | 查找替换 | ct-search + ct-ui |
| `ct_export2html.cc`、`ct_export2pdf.cc`、`ct_export2txt.cc` | 1035 + 1488 + 269 | 导出与打印 | ct-export |
| `ct_imports.cc` | 665 | 12 个导入器 | ct-import |
| `ct_config.cc` | 932 | `config.cfg`（GKeyFile 格式） | ct-storage |
| `ct_main_win*.cc`、`ct_menu*.cc`、`ct_dialogs*.cc`、`ct_pref_dlg*.cc` | 18763（含下文单列的查找对话框） | 主窗、菜单、对话框、首选项 | ct-ui |
| `ct_app.cc` | 927 | 进程入口与 CLI 选项 | ct-cli |
| `ct_filesystem.cc`、`ct_misc_utils.cc` | 852 + 1975 | 文件系统、杂项工具 | ct-core 纯函数部分 / ct-storage |

上游 `MULTI_NODE_EDITOR.md` 记录了多节点编辑器的结构：多选树节点、每个选中节点一个临时 `CtTextView` 节，共用节点真实 buffer；`curr_tree_iter()`、`get_text_view()`、`tree_cursor_iter()`、`selected_tree_iters()` 四个概念分离。Rust 侧重实现要原样保留这套区分。

## 3. Workspace 布局与依赖硬规则

```text
crates/
  ct-core      模型：节点树、文档、块、样式 span、锚点对象、事务与撤销、纯函数工具
  ct-format    CherryTree 富文本标记与 Document 的双向转换
  ct-storage   .ctb / .ctd / 目录多文件 / 加密包 / 配置 / 备份
  ct-export    txt / html / pdf 与打印
  ct-import    各导入器
  ct-search    节点搜索、内容搜索、替换
  ct-cli       无界面命令行，CLI 选项对齐 ct_app.cc
  ct-editor    gpui-rich 接入、编辑视图、嵌入对象编辑、剪贴板、列表、表格
  ct-ui        GPUI 主窗、树侧栏、菜单、快捷键、对话框、首选项、主题
  ct-testkit   fixtures、canonical dump、语义 diff、oracle 调用
xtask          构建、夹具、环境检查
docs/rust/     计划、契约、spike 报告
scripts/       check.sh、gate.sh、check_decisions.py、oracle/
```

依赖只能自上而下：`ct-core` 最底，其次 `ct-format`、`ct-storage`、`ct-search`、`ct-export`、`ct-import`，再上是 `ct-cli` 与 `ct-ui`，`ct-editor` 只被 `ct-ui` 依赖。三条依赖硬规则与 unsafe 禁令写进 `scripts/check.sh` 自动检查：

1. 只有 `ct-editor` 与 `ct-ui` 的 `Cargo.toml` 可以出现 `gpui`、`gpui-kit`、`gpui-rich`；其他 crate 出现即判失败。
2. `ct-core` 不依赖 `rusqlite`、`quick-xml`、`gpui*`、文件系统 IO、系统时间；时间戳和路径由调用方传入。
3. gpui-rich 的类型不得越过 ct-editor 边界。`ct-core` 有自己的 `Document` 模型，`ct-editor` 负责 `Document` 与 gpui-rich 模型互转；上游 API 变动只改 `ct-editor` 与转换测试，不渗透到数据层。

### 3.1 三方依赖基线

版本按 crates.io 最新查证（2026-12-26）。新增或升级依赖由 C2 登记许可证并核对 GPL-3.0 兼容性，不许随手加库。

主干依赖在 M0 进 `Cargo.toml`：

| crate | 版本 | 用途 | 落点 |
| --- | --- | --- | --- |
| `gpui-kit` | 0.10.0（`default-features = false`；内含 `gpui-pre 0.3.12`） | 窗口、事件、渲染底座与树、面板、菜单、对话框等组件（经 `gpui_kit` 重导出使用 GPUI，**不直接依赖 `gpui`**） | ct-ui、ct-editor |
| `gpui-rich` | 0.1.0-pre.3（`default-features = false, features = ["gpui"]`） | 富文本文档模型、布局、编辑渲染 | ct-editor |
| `rusqlite` | 0.44.0（`bundled`） | `.ctb` 读写 | ct-storage |
| `quick-xml` | 0.43.0 | `.ctd`、多文件 XML 读写 | ct-storage |
| `sevenz-rust` 或 `sevenz-rust2` | 0.6.1 / 0.30.0 | `.ctx` / `.ctz` 的 7z AES 打包解包，选型由 T1.5 spike 定 | ct-storage |
| `bitflags` | 2.13.2 | `is_ro`、`is_richtxt`、`level` 位域 | ct-core |
| `thiserror` | 2.0.24 | 库层错误类型 | 各库 crate |
| `serde`、`serde_json` | 1.0.230 / 1.0.157 | canonical dump、测试快照 | ct-testkit |
| `clap` | 4.6.10 | CLI 选项，对齐 `ct_app.cc` | ct-cli |
| `tracing`、`tracing-subscriber` | 0.1.45 / 0.3.24 | 日志，替代 spdlog | 全部 |
| `base64` | 0.23.1 | `.ctd` 中 PNG 的 base64 编解码 | ct-storage |
| `sha2` | 0.11.3 | 多文件 blob 命名、比对指纹 | ct-storage、ct-testkit |
| `tempfile` | 3.27.0 | 原子写、解包临时目录 | ct-storage |
| `chrono` | 0.4.46 | 时间戳解析格式化，`ct-core` 只收传入值 | ct-core、ct-ui |
| `indexmap` | 2.15.0 | 保序映射，保持子节点顺序 | ct-core |

编辑器相关，M5 前 spike 后锁定：

| crate | 版本 | 用途 | 备注 |
| --- | --- | --- | --- |
| `arboard` | 3.7.0 | 系统剪贴板 | 公开 API 有 `set_html`；RTF 不在公开 API，T5.9 需自实现或走 X11/Wayland 选区私有格式 |
| `syntect`、`two-face` | 5.3.0 / 0.5.3 | 代码框与节点语法高亮 | 上游用 GtkSourceView 语言定义，需要语言名到 Syntect 语法的映射表 |
| `zspell` 或 `hunspell-rs` | 0.5.5 / 0.4.0 | 拼写检查 | T5.10 二选一，`zspell` 纯 Rust，`hunspell-rs` 绑系统库 |
| `image`、`png` | 0.25.10 / 0.18.1 | 图片解码与 PNG 字节无损存取 | blob 必须原样字节，不能解码后重编码 |
| `rfd` | 0.18.0 | 文件打开保存对话框 | Linux 走 xdg-desktop-portal，避开 GTK |
| `open` | 5.4.5 | 调用系统默认程序打开链接和文件 | |
| `unicode-segmentation`、`unicode-width`、`unicode-bidi` | 1.14.0 / 0.2.3 / 0.3.18 | 光标选区与双向文本 | gpui-rich 布局层已覆盖的部分不重复引 |
| `notify` | 9.0.1 | 外部修改检测 | 可选，先按原版轮询行为实现 |

导出、导入、配置与终端：

| crate | 版本 | 用途 | 取舍 |
| --- | --- | --- | --- |
| `scraper` 或 `html5ever` | 0.29.0 / 0.40.1 | HTML 导入，含 RedNotebook、NoteCase | 二选一 |
| `pulldown-cmark` | 0.13.6 | Markdown 导入 | |
| `encoding_rs` | 0.8.44 | 非 UTF-8 文本导入 | 上游有 BOM 系列测试 |
| `cairo-rs`、`pango`、`pangocairo` | 0.22.11 / 0.22.9 | PDF 导出与打印排版，贴近上游 Pango/Cairo 路径 | 引系统库，不引 GTK，T3.4 spike 对比 |
| `printpdf` 或 `typst` | 0.14.0 / 0.15.1 | 纯 Rust PDF 备选 | 中文排版与分页质量要实测 |
| `rust-ini` | 0.21.3 | `config.cfg`、`print.cfg` 的 GKeyFile 解析 | Glib KeyFile 转义语义与普通 INI 有差异，需核对或自写子集 |
| `gettext-rs` | 0.9.0 | 复用 `po/` 40 个语言文件 | 依赖系统 gettext，T6.5 评估 |
| `vt100`、`portable-pty` | 0.18.1 / 0.9.0 | VTE 等价终端面板 | 仅 T6.4 引入 |

测试与工程配套，按需作 dev-dependencies 或 xtask 依赖：

| crate | 版本 | 用途 |
| --- | --- | --- |
| `insta` | 1.49.0 | canonical dump 快照 |
| `proptest` | 1.12.0 | 读写往返属性测试 |
| `criterion` | 0.8.2 | 性能基准 |
| `assert_cmd` | 2.2.2 | CLI 集成测试 |
| `walkdir` | 3.1.1 | fixture 遍历 |
| `anyhow` | 1.0.105 | 仅 ct-cli 与 xtask 的错误汇总，库 crate 不用 |
| `rayon` | 1.12.0 | 可选，批量搜索 |
| `resvg` | 0.51.0 | 仅需要渲染 SVG 时 |

明确不引入：GTK 与 glib 的 GTK 绑定、libxml（用 quick-xml 替）、spdlog、googletest、外部 7z 可执行文件（优先纯 Rust，不行走决策门）、gspell。许可证方面 gpui 系列是 Apache-2.0，与 GPL-3.0 兼容；其余新增依赖逐个由 C2 记录许可证，重点核对 typst（MPL-2.0）、hunspell 系、gettext-rs（系统库）。

### 3.2 unsafe 禁令

全部自有 crate 在 crate 根写 `#![forbid(unsafe_code)]`，`unsafe` 块、`unsafe fn`、`unsafe impl`、`unsafe trait`、`#[no_mangle]` 一律不允许出现在 RustCT 分支的代码里。

这条约束覆盖从 ct-core 到 xtask 的所有 crate，也包括 tests、benches、examples 里的代码，不允许以测试方便为由破例。

门禁脚本 `scripts/check.sh` 检查两项：所有自有 crate 源文件必须带 `forbid(unsafe_code)`；源码扫描不得出现实际使用的 unsafe 关键字（用 `syn` 解析或 `cargo geiger` 判定，注释和字符串里的词不算），命中即失败。T0.2 的验收要覆盖这条：故意写一个 `unsafe` 块时脚本必须报错。

三方依赖内部自带的 unsafe 不算违反，但 C2 在依赖登记表里记录每个依赖是否含 unsafe 及其用途。如果某项能力非得靠 unsafe 才能做，不得在本项目里手写 unsafe，只能换 safe 的上游 crate，或者提交 A0 评审走决策门，评审不通过就不做。

unsafe 同时是审查一票否决项：C1 的正确性审查和 C2 的独立复核都把 unsafe 当否决条件。

## 4. 先冻结的核心契约

契约由 A0 在 T1.1 整理成 `docs/rust/spec/core-model.md`，W 按契约实现，AV 按契约审查。初稿字段直接来自上游，不得自由发挥：

节点字段（对应 SQLite `node` 表）：`node_id`、`name`、`txt`、`syntax`、`tags`、`is_ro`（位域：custom_icon_id 与 is_readonly）、`is_richtxt`（位域：strike、underline、italic、foreground_rgb24、foreground_set、is_bold、is_rich）、`has_codebox`、`has_table`、`has_image`、`level`（位域：exclude_child_from_search、exclude_me_from_search）、`ts_creation`、`ts_lastsave`。

内嵌对象表：`codebox`（node_id、offset、justification、txt、syntax、width、height、is_width_pix、do_highl_bra、do_show_linenum）、`grid`（node_id、offset、justification、txt、col_min、col_max）、`image`（node_id、offset、justification、anchor、png、filename、link、time）、`children`（node_id、father_id、sequence、master_id）、`bookmark`（node_id、sequence）。

锚定对象类型枚举（`CtAnchWidgType`）：CodeBox、TableHeavy、TableLight、ImagePng、ImageAnchor、ImageLatex、ImageEmbFile、Link。

文档存储接口的形态（签名以 T1.1 契约为准）：

```rust
pub trait DocumentStore {
    fn load(path: &Path, password: Option<&str>) -> Result<LoadedDoc, StorageError>;
    fn save(doc: &Document, path: &Path, opts: SaveOptions) -> Result<(), StorageError>;
}
```

## 5. 数据格式与兼容清单

| 扩展名 | 容器 | 关键事实 | 处理要点 |
| --- | --- | --- | --- |
| `.ctb` | SQLite 单文件 | 5 张表；`node.txt` 是 CherryTree 自己的富文本标记流 | 用 rusqlite 读写；历史 schema 变体要单独列表兼容 |
| `.ctd` | XML 单文件 | 节点、富文本、表格、代码框均为 XML 子树，图片为 base64 | 用 quick-xml；注意属性与文本转义的逐字节对齐 |
| `.ctx` / `.ctz` | 7z AES 加密包 | 上游调 `p7za_extract` / `p7za_archive` 解包出 `.ctb` / `.ctd` | Rust 侧优先纯 Rust 7z 实现，AES 支持不足时按 T1.5 的决策门走备选方案 |
| 多文件目录 | 目录树 | `ct_storage_multifile.cc` 每节点一个 xml 加子目录列表 | 写出前先按原版目录结构规范采样 |
| `config.cfg`、`print.cfg` | GKeyFile | `Glib::KeyFile` 的 INI 风格格式，包含全部首选项键 | 只迁移用户实际用到的键会破坏升级兼容，必须按原版键表全量提取 |

历史兼容是单独的工作量：`.ctb` 的 schema 在十余年里改过多次，T1.2 必须先从 `git log -p master -- src/ct/ct_storage_sqlite.cc` 提取历次建表语句、字段含义变化和版本判断逻辑，形成兼容矩阵，再写代码。

## 6. 验证体系

fixtures 直接取上游 `tests/data_данные` 中已有的文件：`7zr.ctz`、`test_документ.ctb`、`test_документ.ctd`、`test_документ.ctx`、`test_документ.ctz`、`mimetype_ctb.ctb`、`test_pdf_unicode_link.ctd`、`MULTI_NODE_TEST_FIXTURE.ctd`、`KeepNote/`、`leo_test.leo`、各 BOM 文本，合计约 400 KB，单文件最大 64 KB。fixtures 只读拷贝进 `crates/ct-testkit/fixtures/`，保持 GPL-3.0 头注记。

Oracle 分两类。文档真值取自原文件的原始字节：`.ctb` 直接查 SQLite 各表，`.ctd` 直接查 XML 树，fixtures 是原版生成的，读入后的字段必须与原表、原树一一相等。行为和渲染参照取自上游 C++ 版本本身：T0.4 在 Linux 沙箱按 `BUILDING.md` 构建原版并记录构建命令与依赖清单，原版 CLI 已有 `--node`、`--node-id`、`--export_to_html_dir`、`--export_to_txt_dir`、`--export_to_pdf_dir`、`--export_overwrite`、`--export_single_file` 等选项，供 L2 导出比对调用。

canonical dump 规则：节点按 `node_id` 排序，字段固定顺序输出 JSON；时间戳、临时目录、绝对路径按正则规范成占位符；图片与嵌入文件输出 sha256；文本输出原始 UTF-8，不归一化 Unicode。比对分三级：先结构 dump 完全相等，再文本 diff，最后 blob 哈希。

交互回放（L3）：定义 `Op` 枚举（插入文本、切换粗体、插入图片、插入表格、行列增删、进入退出代码框等），在 headless 的 `ct-core` 文档上顺序 apply，每步结束 dump 一次；原版侧的参照结果由 AV 用 GoogleTest 在 `tests/` 里写同等操作的用例产出，不在 Rust 侧猜行为。

## 7. Agent 编排模型

### 7.1 角色与职责

| 角色 | 数量 | 职责 | 禁止事项 |
| --- | --- | --- | --- |
| **A0 编排/集成**（承接原 A1 架构规划与 A2 验收规划） | 1 | 维护 `docs/rust/plan/status.json`，调度任务、合并分支、组装 Gate、向 AH 汇报；维护共享文件（构建脚本、`docs/rust/plan` 索引、模板）；把验收口径固化成任务卡 | 不代替 Worker 实现；不跳过 AV 复核标 done；不自行放宽验收阈值 |
| **Worker W1/W2**（原 B1/B2） | 1–2 并发 | 领取单个任务，按任务卡实现、自测、写 handoff、提交任务分支。W1 负责数据与 headless 层（ct-core、ct-format、ct-storage、ct-search、ct-export、ct-import、ct-cli、ct-testkit），W2 负责界面层（ct-editor、ct-ui） | 不越写域改文件；不改共享文件；不直接 push `RustCT`；不引入未登记三方库 |
| **AV 独立验证**（原 C1/C2） | 1 | 独立验证：C1 审正确性与边界，C2 在干净检出重跑验收命令、复核证据等级、检查测试是否放水、核对依赖许可证与 unsafe 禁令；产出 `docs/rust/reports/verify-Tx.y.md` | 不修改实现源码；不与实现为同一 Agent |
| **AH 人工审批者** | 1 | 审批 D 系列决策变更、范围新增、验收阈值调整、Gate 放行与最终推送 | — |

**会话预算**：单次 Worker 会话建议 ≤ 60 次工具调用或 ≤ 1 个 AU；超额前必须在 handoff 写清「已完成/未完成/下一条命令」，新开会话续作，禁止在一个会话里硬撑长任务。

### 7.2 工作单元（AU）定义

- **1 AU = 1 次独立会话可完成的交付单元**：≤ 60 次工具调用、≤ 约 400 行有效代码或 1 份规格文档；超过时任务内切 checkpoint 并交接。
- AU 用于**工作量估算与并发拆分**，不是时长承诺。任务规模为 3 AU 时，可由同一 Worker 分三次会话完成，或拆给不同 Worker 在写域不冲突时并行。
- 总工作量 **127 AU**：M0 13、M1 17、M2 15、M3 20、M4 13、M5 31、M6 16、M7 2（任务明细见 §10）。
- 并发参考：单 Worker 串行 127 AU；按关键路径与 3 个并发（A0 + W1 + W2）理论下界 **28 AU**（§9.2）；写域冲突与 Gate 返工会使实际值上升。

### 7.3 分支、提交与合并

| 项 | 约定 |
| --- | --- |
| 基线 | `RustCT` 分支（orphan 空树起点 `60227de2`）；T0.1 从 `RustCT` 当前 HEAD 拉出集成分支 `reimpl` |
| 任务分支 | `agent/Tx.y`，从 `reimpl` 当前 HEAD 拉出，一任务一分支 |
| 合并 | Worker 完成 + 自检通过 → A0 触发 AV 复核 → 通过后 A0 合并入 `reimpl`（`--no-ff`），再更新 `status.json` |
| 推送 | `reimpl` 与 `agent/*` 可推送 `origin`（`kaspter/cherrytree`）；**推送 `RustCT` 仅在 Gate 通过且 AH 同意后执行**；每次 Gate 在 `RustCT` 打 tag `m0`–`m7` |
| 提交信息 | 全英文：`feat(T2.1): ...` / `fix(...)` / `test(...)` / `docs(...)` / `chore(...)` / `refactor(...)`；正文含 `Evidence:`、`Checks:`、`Refs:`（见附录 B.4） |
| 禁令 | 禁止 `git push --force`、`git reset --hard` 到共享分支、改写已推送历史、`git clean -fdx` 清掉用户文件；不得修改 git 凭据配置；不得提交 token 或密钥 |

### 7.4 状态机与状态文件

`docs/rust/plan/status.json` 是进度的唯一事实源，**仅 A0 修改**（在 `reimpl` 上串行提交，避免并发冲突）。Worker 只写自己的 `docs/rust/plan/handoff/Tx.y.md` 与 `docs/rust/reports/Tx.y.md`。

```json
{
  "schema": 1,
  "updated_at": "2026-12-26T12:00:00+08:00",
  "integration_branch": "reimpl",
  "base_commit": "<T0.1 时 RustCT 的 SHA>",
  "tasks": {
    "T0.1": {
      "state": "todo | in_progress | review | blocked | done",
      "owner": "W1",
      "branch": "agent/T0.1",
      "au_planned": 2,
      "au_spent": 0,
      "attempts": 0,
      "handoff": "docs/rust/plan/handoff/T0.1.md",
      "last_check": {"cmd": "cargo build --workspace", "exit": 0, "report": "docs/rust/reports/T0.1.md"},
      "blocker": null
    }
  },
  "gates": {
    "M0": {"state": "pending | passed | failed", "report": "docs/rust/reports/gate-M0.md", "approved_by": null}
  }
}
```

状态迁移规则：

- `todo → in_progress`：任务卡齐备、依赖任务均 `done`、分支已建。
- `in_progress → review`：自检命令退出码 0、报告已写、handoff 已更新、分支已提交。
- `review → done`：AV 复核通过（干净检出重跑命令通过 + 证据等级核查通过）。AV 失败则回退 `in_progress` 并记录原因。
- `→ blocked`：命中 §8.4 升级条件；必须填写 `blocker`（原因、已尝试、需要谁回答），Worker 不得自行猜测验收口径。
- 同一任务连续失败 **3 次同根因**或计划 AU 消耗超过 150% 时必须转 `blocked` 并向 AH 提问（§8.4）。

### 7.5 并发与写域隔离

- 并发上限：A0 1 个 + Worker 最多 2 个 + AV 1 个；同一路径同一时刻只能有一个 Worker 写入。
- 写域表（未列出的路径由 A0 在任务卡中显式指定）：

| 区域 | 所有者任务/角色 | 说明 |
| --- | --- | --- |
| `tests/data_данные/**`（上游只读参照） | 只读 | 任何任务不得修改；拷贝副本进 `crates/ct-testkit/fixtures/` 后同样只读 |
| `scripts/check.sh`、`scripts/gate.sh`、`scripts/check_decisions.py` | T0.2 → 之后仅 A0 | 门禁脚本，Worker 只能提交建议 patch |
| `scripts/oracle/**`、`docs/rust/oracle.md` | T0.4 | 原版构建与 CLI 封装 |
| `spikes/gpui_linux/**`、`docs/rust/spikes/gpui-linux.md` | T0.3 | GPUI 栈验证 |
| `crates/ct-testkit/**`、`docs/rust/plan/tasks/_template.md`、`handoff/_template.md` | T0.5 → T1.7、T2.4 等 | `ct-testkit` 由 A0 指定任务独占；模板由 A0 维护 |
| `crates/ct-core/**`、`docs/rust/spec/core-model.md` | T1.1 | 契约冻结后仅 A0 可改 |
| `crates/ct-format/**`、`docs/rust/spec/richtext-markup.md` | T1.4 | 独占 |
| `crates/ct-storage/src/ctb/**` | T1.2、T2.1 | 按任务顺序 |
| `crates/ct-storage/src/ctd/**` | T1.3、T2.2 | 按任务顺序 |
| `crates/ct-storage/src/crypt/**`、`multifile/**` | T1.5、T1.6、T2.3 | 独占 |
| `crates/ct-storage/src/config*.rs` | T2.6 | 独占 |
| `crates/ct-cli/**` | T3.6 | 独占（其它任务只加建议） |
| `crates/ct-export/**`、`crates/ct-import/**` | T3.2–T3.5 | 各任务按文件独占 |
| `crates/ct-editor/**` | W2（T4.3、T5.x） | 同一时刻只允许一个任务改同一文件；由 A0 在任务卡指定文件清单 |
| `crates/ct-ui/**` | W2（T4.1–T4.4、T5.11、T5.12、T6.x） | 同上 |
| `docs/rust/spec/**`（除共享） | 对应任务 | 每任务新增或更新自己的规格文件 |
| `docs/rust/plan/status.json`、`blockers.md`、`decisions.md` | A0 | Worker 只读，通过 handoff 提报 |
| `docs/rust/reports/**` | 对应任务 / AV / A0 | 小体积报告入库，截图与原始数据放 `out/` |
| `out/**`、`target/**` | 全体（gitignore） | 不入库 |

- 公共文件（根 `Cargo.toml`、`scripts/*`、模板、`status.json`）若需改动：Worker 在 handoff 写「请求的改动 + 原因」，A0 统一合并；禁止 Worker 直接改共享文件造成冲突。
- 任务依赖未满足时，任务保持 `todo`，A0 不得提前派发（依赖关系见 §10）。

## 8. 执行协议（每个 Worker 会话必须遵守）

### 8.1 会话启动 checklist

1. `git status --short` 必须干净；确认当前分支为 `agent/Tx.y`（或 A0 的 `reimpl`），记录 `git rev-parse HEAD`。
2. 读取：`status.json` 中本任务条目、任务卡 `docs/rust/plan/tasks/Tx.y.md`、附录 A 对应证据行、相关 `docs/rust/spec/` 文件。
3. 若为续作：读 `docs/rust/plan/handoff/Tx.y.md` 的「下一条命令」，先跑最小基线测试并记录退出码；不顺手修无关失败。
4. 在本会话计划中写明：要改的文件（须在写域内）、要跑的命令、预期退出码或指标。
5. 若任务卡缺证据或依赖版本与预期不符：停止并转 `blocked`，不要「先写了再说」。

### 8.2 执行规则

- **小步推进**：每次只做最小可验证切片；改完立刻跑最近一层测试；不得夹带无关重构或格式化（避免 diff 膨胀）。
- **证据优先**：关于上游行为的每个断言附 `[H]/[S]/[T]/[O]` 与复现命令（附录 A）；不能确认的写入 handoff「未决问题」，不得在规格中写成定论。
- **规格驱动**：上游 C++ 只作规格来源与 oracle；实现由 Worker 按规格独立编写，不逐行翻译、不照搬 GTK 控件逻辑。需要引用上游代码片段时注明文件与行号。
- **依赖**：不得擅自引入新的第三方运行库；确需引入时停止并向 AH 提交「用途、许可证、替代方案、体积」说明，批准前用标准库或既有依赖实现。
- **失败处理**：同一根因重试 ≤ 3 次；每次记录「假设 → 改动 → 结果」；第 3 次仍未过即 `blocked`，附已尝试清单与最小复现。
- **大文件与生成物**：不提交 `out/`、`target/`、截图、PDF 导出物、`*.ctb` 生成物（fixtures 除外）；报告以 Markdown ≤ 200 KB 入库，原始数据留在 `out/` 并写 `manifest`。
- **安全边界**：不删除或覆盖 `tests/data_данные/**` 与用户已有文件；不执行 `git push --force`、`reset --hard`、历史改写；不写 git credential 配置；不在日志或提交中出现 PAT 或密钥。

### 8.3 会话收尾 checklist

1. 运行任务验收命令（或当前里程碑检查脚本），把退出码、关键指标写入 `docs/rust/reports/Tx.y.md` 与 `out/reports/Tx.y.json`。
2. 更新 `docs/rust/plan/handoff/Tx.y.md`：状态、已完成、改动文件、命令与退出码、证据等级、未决问题、下一条命令。
3. 提交到 `agent/Tx.y` 并推送（若远程可用）；在 handoff 写明 commit SHA。
4. 清理工作区（仅保留被 `.gitignore` 忽略的 `out/` 产物）；向 A0 发交接说明（任务 ID、分支、commit、check 结果、风险）。
5. 结束时不留下半成品未提交；未完成内容必须在 handoff 中可续作。

### 8.4 阻塞与提问（升级 AH/A0）

出现以下任一情况立即 `blocked` 并提问，不得自行假设：

- 依赖决策（D1–D6）与默认值冲突，或需求方提出范围变化；
- 上游行为在当前证据下无法判定，或 fixture 缺失导致无法验证；
- 验收阈值需要放宽，或需要改变范围边界；
- 同一根因失败 3 次，或 AU 消耗超过计划 150%；
- 发现上游行为与既有分析结论不一致（例如字段位域、格式标记与计划描述不符）；
- 涉及删除或覆盖既有文件、推送 `RustCT`、引入新依赖或新许可证。

提问格式（写入 `docs/rust/plan/blockers.md` 并同步 handoff）：

```text
[BLOCKER] Tx.y / 一句话问题
背景：…（含证据等级与复现命令）
已尝试：1) … 2) … 3) …（含退出码或输出摘要）
选项：A) …（默认建议，影响…） B) … C) …
需要谁回答：AH / A0；阻塞自：<时间>；临时绕过：无（或说明可继续的其他任务）
```

## 9. 里程碑、Gate 与执行波次

### 9.1 里程碑与 Gate

每个 Gate 由 `bash scripts/gate.sh Mx` 自动判定，退出码 0 才通过；同时检查 `status.json` 中该里程碑全部任务为 `done`、无 open blocker、对应报告存在、`docs/rust/spec/known-diffs.md` 已更新。Gate 报告由 A0 或 AV 生成到 `docs/rust/reports/gate-Mx.md`。

| 里程碑 | 任务集 | 主题 | AU | 自动化 Gate | 人工确认点（AH） |
| --- | --- | --- | --- | --- | --- |
| **M0** | T0.1–T0.5 | 地基与基准 | 13 | `bash scripts/gate.sh M0` | D1–D6 决策记录；验收协议冻结；依赖基线确认 |
| **M1** | T1.1–T1.7 | 读路径 | 17 | `bash scripts/gate.sh M1` | 仅在阈值或契约调整时介入 |
| **M2** | T2.1–T2.6 | 写路径与往返 | 15 | `bash scripts/gate.sh M2` | 往返差异表确认 |
| **M3** | T3.1–T3.6 | headless 功能 | 20 | `bash scripts/gate.sh M3` | 导出格式差异确认 |
| **M4** | T4.1–T4.4 | GPUI 外壳与只读浏览 | 13 | `bash scripts/gate.sh M4` | 只读渲染走查结论 |
| **M5** | T5.1–T5.12 | 编辑器 | 31 | `bash scripts/gate.sh M5` | 编辑器交互差异确认 |
| **M6** | T6.1–T6.7 | 全量功能对齐与打包 | 16 | `bash scripts/gate.sh M6` | 性能基线与打包清单确认 |
| **M7** | T7.1 | 发布审计（已归档） | 2 | `bash scripts/gate.sh M7` | 最终审计签字、推送 `RustCT` 与打 tag `m7` |
| **P0** | P0.1–P0.4 | 差异基线与设计资产冻结（v3.0） | 10 | `bash scripts/gate.sh P0` | 基准截图/设计资产/parity matrix/依赖审批；冻结 M8 细节 |
| **M8** | T8.1–T8.7 | 主窗口真实外壳（v3.0） | 20 | `bash scripts/gate.sh M8` | 真实菜单/工具栏/生命周期/状态栏/主题/CSS/命令接线/命令面板/i18n；固定尺寸截图对照 |
| **M9** | T9.x（待拆分） | 树侧栏与编辑交互闭环（v3.0） | 待估 | 待接入（`M9` Gate） | 真实树操作与编辑/搜索交互闭环；禁止 placeholder |
| **M10** | T10.x（待拆分） | 富内容编辑界面（v3.0） | 待估 | 待接入（`M10` Gate） | 表格/代码框/图片/锚点/列表/嵌入文件/LaTeX 真实交互 |
| **M11** | T11.x（待拆分） | 对话框与附属功能（v3.0） | 待估 | 待接入（`M11` Gate） | 首选项/查找替换/导入导出/打印/节点属性/备份/终端/文件选择器（依赖审批） |
| **M12** | T12.x（待拆分） | 视觉与行为全量复刻（v3.0） | 待估 | 待接入（`M12` Gate） | 菜单/快捷键/主题/图标/i18n/布局/固定尺寸截图差异收敛 |
| **M13** | T13.x（待拆分） | 发布与安装验收（v3.0） | 待估 | 待接入（`M13` Gate） | release CI、干净 Ubuntu `dpkg -i`/Xvfb/卸载、真实安装复验与性能/长跑补测 |

> Gate 失败：A0 生成整改项、写 `blockers.md`；可先继续不依赖该 Gate 的其他并行任务，但不得开始依赖它的收尾任务。里程碑顺序在 DAG 允许时可乱序（如 M4 可在 M3 完成前先过 Gate），以依赖为准。

### 9.2 依赖 DAG 与关键路径

关键路径（按 AU 最长）：

```text
T0.1(2) → T0.3(3) → T4.1(3) → T4.3(4) → T5.1(2) → T5.7(4) → T5.12(3)
      → T6.6(3) → T6.7(2) → T7.1(2)
```

合计 **28 AU**；全部任务总工作量 **127 AU**。按并发 3（A0 + W1 + W2）估算理论下界为 28 AU，单 Worker 串行时 127 AU；写域冲突会使其上升。

### 9.3 执行波次（依赖就绪分组）

> 波次内任务可并行（受写域与并发上限约束）；下波次需等其依赖全部 `done`。A0 可按此表派单。

| 波次 | 就绪任务 | 波次内 AU | 说明 |
| --- | --- | --- | --- |
| W0 | T0.1, T0.4 | 5 | 骨架与原版 oracle 构建可并行 |
| W1 | T0.2, T0.3, T0.5, T1.1 | 11 | 均依赖 T0.1；T0 完成后 **M0 Gate** |
| W2 | T1.2, T1.3, T1.4 | 8 | 均依赖 T1.1 / T0.5 |
| W3 | T1.5, T1.6, T1.7, T2.1, T2.2, T2.6 | 13 | 读路径收尾加写路径起步；M1 完成后 **M1 Gate** |
| W4 | T2.3, T2.4, T2.5 | 8 | 均依赖 M1 任务与 T2.1/T2.2；完成后 **M2 Gate** |
| W5 | T3.1, T3.2, T3.3, T4.1 | 12 | W1 数据路径与 W2 外壳并行 |
| W6 | T3.4, T3.5, T3.6, T4.2, T4.3 | 19 | T4.2/T4.3 依赖 T4.1；M3 完成后 **M3 Gate** |
| W7 | T4.4, T5.1 | 4 | T4.4 完成 **M4 Gate** |
| W8 | T5.2, T5.3, T5.6, T5.7, T5.8, T5.10, T5.11 | 18 | 编辑器能力并行，W2 独占写域 |
| W9 | T5.4, T5.5, T5.9, T5.12 | 11 | 依赖 W8 的 T5.2/T5.7；完成后 **M5 Gate** |
| W10 | T6.1, T6.2, T6.3, T6.4, T6.5, T6.6 | 14 | 全量对齐功能 |
| W11 | T6.7 | 2 | 依赖 T6.6；完成后 **M6 Gate** |
| W12 | T7.1 | 2 | 审计与发布；**M7 Gate**，AH 签字后合并 `RustCT` 并打 tag `m7` |

## 10. 工作分解（WBS）

### 10.0 跨任务共享约束（实现前必读，均为已核实事实）

- **上游基线**：`giuspen/cherrytree` `master` @ `1d4923ea`（2026-12-24），最近发布 tag `v1.7.4`；应用代码在 `src/ct`，测试与 fixtures 在 `tests/`。
- **数据格式**：`.ctb` 是 SQLite（`node`、`codebox`、`grid`、`image`、`children`、`bookmark` 六张表，实测 `CREATE TABLE` 见 `src/ct/ct_storage_sqlite.cc:41-118`）；`.ctd` 是 XML；`.ctx` / `.ctz` 是 7z AES 包，由 `p7za_extract` / `p7za_archive` 解包打包；`.ctd` 内嵌 PNG 为 base64；`ct_storage_multifile.cc` 是目录型多文件格式；配置是 GKeyFile 风格 `config.cfg` / `print.cfg`。
- **节点位域**：`is_ro`（custom_icon_id 与 is_readonly）、`is_richtxt`（strike、underline、italic、foreground_rgb24、foreground_set、is_bold、is_rich）、`level`（exclude_child_from_search、exclude_me_from_search），语义以 T1.2 从上游源码和 fixture 交叉核对后的规格为准。
- **锚定对象**：`CtAnchWidgType` = CodeBox、TableHeavy、TableLight、ImagePng、ImageAnchor、ImageLatex、ImageEmbFile、Link；表格分重表与轻表两条存储路径（`grid` 表与文本内标记），选择规则在 `ct_table.cc` / `ct_table_light.cc`。
- **编辑器结构**：多节点编辑按 `MULTI_NODE_EDITOR.md` 实现，每个可见节绑定真实文档，焦点编辑器与树游标分离；剪贴板行为在 `ct_clipboard.cc`，有语言相关的 HTML 路径。
- **导入器**：`ct_imports.h` 定义 12 个实现：HTML、Tomboy、Zim、纯文本、Markdown、KeepNote、Mempad、IndentedList、Treepad、Leo、RedNotebook、NoteCase。
- **资源**：`icons/` 848 个文件、`styles/` 13 个主题 XML、`language-specs/` 8 个文件、`po/` 40 个语言文件；`sandbox/` 是旧原型不移植；`src/7za` 是被打包的 7-Zip，Rust 侧不翻译它，改用纯 Rust 7z 依赖。
- **既有文档**：`docs/rust/plan/status.json` 为进度唯一事实源；执行只依赖仓库内文件与附录 A 的复现命令，不依赖临时目录或未入库旧文件。

### 10.1 M0 地基（13 AU）

| ID | 任务（执行要点） | 依赖 | AU | 产出物 | 验收命令（退出码 0 为通过） |
| --- | --- | --- | --- | --- | --- |
| T0.1 | cargo workspace 骨架：11 个成员（ct-core、ct-format、ct-storage、ct-export、ct-import、ct-search、ct-cli、ct-editor、ct-ui、ct-testkit、xtask）、`rust-toolchain.toml` 锁版本、workspace lint 配置、`.gitignore`、根 README；从 `RustCT` 拉出 `reimpl` 分支 | — | 2 | `Cargo.toml`、`crates/` 空骨架、`.gitignore`、`README.md` | `cargo metadata --no-deps --format-version 1 >/dev/null && cargo build --workspace && cargo test --workspace`；`git branch --list reimpl` 有输出 |
| T0.2 | 门禁脚本与模板：`scripts/check.sh`（fmt、clippy `-D warnings`、单测、gpui 依赖守卫、ct-core 依赖守卫、unsafe 禁令）、`scripts/gate.sh`、`scripts/check_decisions.py`；补齐 `docs/rust/plan` 模板与记录 | T0.1 | 3 | `scripts/{check.sh,gate.sh,check_decisions.py}`、`docs/rust/plan/` 模板 | `bash scripts/check.sh` 通过；三项故障注入均报错（gpui 进 ct-core、写 `unsafe` 块、漏 `forbid(unsafe_code)`）；`python3 scripts/check_decisions.py --require D1,D2,D3,D4,D5,D6` 通过；`bash scripts/gate.sh M0` 对缺项给出 FAIL |
| T0.3 | GPUI 栈 spike：`gpui 0.3.0`、`gpui-kit 1.1.0`、`gpui-rich 0.1.0-pre.3` 在 Linux 沙箱编译，独立示例渲染一段带字符样式与图片的富文本；记录 X11、Wayland 与无显示环境（Xvfb 是否可用）行为 | T0.1 | 3 | `spikes/gpui_linux/**`、`docs/rust/spikes/gpui-linux.md` | 报告含编译日志、运行命令、截图或失败原文、明确结论；`cargo build --manifest-path spikes/gpui_linux/Cargo.toml` 通过（或记录不可行及原因） |
| T0.4 | Oracle 构建：按上游 `BUILDING.md` 在 Linux 沙箱构建原版 C++（GTK3 路径），记录依赖、命令、产物；写 `scripts/oracle/` 封装 CLI 导出（html/txt）调用 | — | 3 | `docs/rust/oracle.md`、`scripts/oracle/**` | 原版 CLI 能对 `tests/data_данные/test_документ.ctb` 导出非空目录与文件，退出码 0；命令写入报告 |
| T0.5 | `ct-testkit` 雏形：fixtures 从上游 `tests/data_данные` 只读拷贝到 `crates/ct-testkit/fixtures/`（保持 GPL-3.0 头注），实现 canonical dump JSON 结构与 sha256 工具 | T0.1 | 2 | `crates/ct-testkit/**`、fixtures | `cargo run -p ct-testkit -- list` 列出全部 fixture；`cargo run -p ct-testkit -- hash <fixture>` 输出稳定 sha256 |

### 10.2 M1 读路径（17 AU）

| ID | 任务（执行要点） | 依赖 | AU | 产出物 | 验收命令（退出码 0 为通过） |
| --- | --- | --- | --- | --- | --- |
| T1.1 | `ct-core` 文档模型与契约冻结：NodeId、节点树、NodeData（14 字段）、Document、块、字符 span、锚定对象枚举、错误类型、位域；契约写入 `docs/rust/spec/core-model.md` | T0.1 | 3 | `crates/ct-core/**`、`docs/rust/spec/core-model.md` | `cargo test -p ct-core`；位域、树操作、锚定对象类型单测通过；`bash scripts/check.sh` 通过 |
| T1.2 | `.ctb` 只读加载：5 张表、位域解码、旧 schema 兼容矩阵（从 `git log -p master -- src/ct/ct_storage_sqlite.cc` 提取），写入 `ctb-schema.md` | T1.1、T0.5 | 3 | `crates/ct-storage/src/ctb/read*.rs`、`docs/rust/spec/ctb-schema.md` | `cargo test -p ct-storage ctb_read`；`cargo run -p ct-testkit -- compare --fixture test_документ.ctb` 与原表零差异 |
| T1.3 | `.ctd` 只读加载：节点、富文本、表格、代码框、嵌入图片 base64 的 XML 子树 | T1.1、T0.5 | 2 | `crates/ct-storage/src/ctd/read*.rs` | `cargo test -p ct-storage ctd_read`；fixtures 的 `.ctd` 全部读通且与原 XML 零差异 |
| T1.4 | `ct-format` 富文本标记解析：从 `ct_parser*.cc`、`ct_const.h` 提取 token 全表，实现 storage markup 到 Document 规范化 IR 的解析 | T1.1 | 3 | `crates/ct-format/**`、`docs/rust/spec/richtext-markup.md` | `cargo test -p ct-format`；token 表覆盖 parser 使用的全部标签；fixture 文本 token 往返字符级一致 |
| T1.5 | 加密容器 `.ctx` / `.ctz` 读取：先前置 spike `sevenz-rust` 与 `sevenz-rust2` 的 AES 支持，不可行按决策门走备选 | T1.2、T1.3 | 2 | spike 结论、`crates/ct-storage/src/crypt/read*.rs` 或 `blocked` 记录 | `cargo test -p ct-storage crypt_read`：`7zr.ctz`、`test_документ.ctx` 解出内容与对应明文 fixture 语义一致 |
| T1.6 | 目录型多文件读取 | T1.3 | 2 | `crates/ct-storage/src/multifile/read*.rs` | 样例目录读通单测通过 |
| T1.7 | fixtures 全量比对 harness：以 SQLite 表行与 XML 树为真值，清理路径与时间戳后 exact diff | T0.5、T1.2、T1.3 | 2 | `crates/ct-testkit/**` | `cargo run -p ct-testkit -- compare` 全部 fixtures 0 差异并输出 JSON 报告 |

### 10.3 M2 写路径与往返（15 AU）

| ID | 任务（执行要点） | 依赖 | AU | 产出物 | 验收命令（退出码 0 为通过） |
| --- | --- | --- | --- | --- | --- |
| T2.1 | `.ctb` 写入：事务、原子替换、保持旧字段含义不变 | T1.2、T0.4 | 3 | `crates/ct-storage/src/ctb/write*.rs` | 写出的 `.ctb` 被原版 CLI 读入并导出成功；语义 dump 相等 |
| T2.2 | `.ctd` 写入 | T1.3、T0.4 | 2 | `crates/ct-storage/src/ctd/write*.rs` | 写出的 `.ctd` 被原版 CLI 读入并导出成功；语义 dump 相等 |
| T2.3 | 加密容器与多文件写出：7z AES 打包、目录结构写出 | T1.5、T1.6、T2.1、T2.2 | 3 | `crates/ct-storage/src/crypt/write*.rs`、`multifile/write*.rs` | 原版能打开 Rust 写出的 `.ctx`、`.ctz` 与目录 |
| T2.4 | 往返属性测试：`read(save(doc)) == doc`、`save(read(file))` 语义等于原文件，proptest 随机文档 | T2.1、T2.2、T1.7 | 3 | `crates/ct-storage/tests/roundtrip.rs`、`ct-testkit` | `cargo test -p ct-storage roundtrip`；`cargo run -p ct-testkit -- roundtrip --all` 0 失败 |
| T2.5 | 备份与恢复：触发条件、文件名规则对齐上游 | T2.1 | 2 | `crates/ct-storage/src/backup*.rs` | 场景脚本通过 |
| T2.6 | `config.cfg`、`print.cfg` 读写：按上游键表全量提取（GKeyFile 语义） | T1.1 | 2 | `crates/ct-storage/src/config*.rs`、`docs/rust/spec/config-keys.md` | 读原版配置键不丢失；写出后原版能读 |

### 10.4 M3 headless 功能（20 AU）

| ID | 任务（执行要点） | 依赖 | AU | 产出物 | 验收命令（退出码 0 为通过） |
| --- | --- | --- | --- | --- | --- |
| T3.1 | `ct-search`：节点内容、节点名、标签、替换语义，对照 `ct_actions_find.cc` 行为 | T1.1 | 3 | `crates/ct-search/**` | 行为用例通过 |
| T3.2 | 导出 txt | T1.4、T2.1、T0.4 | 3 | `crates/ct-export/src/txt*.rs` | 与原版 `--export_to_txt_dir` 输出规范化比对一致 |
| T3.3 | 导出 html（单文件与目录两种模式，含资源文件清单） | T1.4、T2.1、T0.4 | 3 | `crates/ct-export/src/html*.rs` | 与原版 `--export_to_html_dir` 结构与资源清单比对一致 |
| T3.4 | 导出 pdf 与打印：先 spike 排版方案（cairo/pango 与 printpdf/typst）与中文字体，再实现 | T3.3 | 3 | `crates/ct-export/src/pdf*.rs`、`docs/rust/spikes/pdf-typography.md` | PDF 可被 `pdftotext` 抽取核对；文本、链接、图片结构一致，版式不做逐像素要求 |
| T3.5 | 导入器 12 个：HTML、纯文本、Markdown、Tomboy、Zim、KeepNote、Mempad、IndentedList、Treepad、Leo、RedNotebook、NoteCase；可拆 `T3.5.1`–`T3.5.12` 子任务卡 | T1.4 | 6 | `crates/ct-import/**` | 每个导入器对照 fixture 与原版结果；`cargo test -p ct-import` 全过 |
| T3.6 | `ct-cli` 选项对齐：`ct_app.cc` 全部选项与退出码 | T3.2、T3.3 | 2 | `crates/ct-cli/**` | 选项矩阵逐项跑通，含 `--node-id`、`--node`、`--export_to_*_dir`、`--export_overwrite`、`--export_single_file` |

### 10.5 M4 GPUI 外壳与只读浏览（13 AU）

| ID | 任务（执行要点） | 依赖 | AU | 产出物 | 验收命令（退出码 0 为通过） |
| --- | --- | --- | --- | --- | --- |
| T4.1 | `ct-ui` 外壳：窗口、菜单命令注册表、快捷键映射、主题加载（`styles/*.xml`）、配置加载 | T0.3、T2.6 | 3 | `crates/ct-ui/**` | 启动、换主题、读配置不崩溃；冒烟脚本 exit 0 |
| T4.2 | 树侧栏：虚拟列表、展开折叠、图标（`icons/` 848 个文件）、拖拽重排、多选模型 | T4.1 | 4 | `crates/ct-ui/src/tree/**` | 万节点合成树滚动流畅；多选语义对齐 `MULTI_NODE_EDITOR.md` |
| T4.3 | 只读渲染：gpui-rich 渲染段落与字符样式，叠加表格（重/轻）、代码框、图片、锚点、链接 | T4.1、T1.4 | 4 | `crates/ct-editor/src/render*.rs`、`crates/ct-ui` | 所有 fixtures 逐节点走查，截图存 `out/` 不入库 |
| T4.4 | 状态栏、书签、节点链接跳转、只读标记显示 | T4.2、T4.3 | 2 | `crates/ct-ui/**` | 冒烟脚本通过 |

### 10.6 M5 编辑器（31 AU）

| ID | 任务（执行要点） | 依赖 | AU | 产出物 | 验收命令（退出码 0 为通过） |
| --- | --- | --- | --- | --- | --- |
| T5.1 | `ct-editor` 文档桥：`Document` 与 gpui-rich 模型双向映射，覆盖块与锚定对象 | T4.3 | 2 | `crates/ct-editor/src/bridge*.rs` | core → rich → core 往返相等单测 |
| T5.2 | 事务与撤销重做：分组对齐 `begin/end user action` 语义 | T5.1 | 2 | `crates/ct-editor/src/txn*.rs` | 连续格式操作撤销粒度用例 |
| T5.3 | 文本输入、选区、IME | T5.1 | 2 | `crates/ct-editor/**` | Linux 输入法冒烟：可用则 PASS，不可用记录 spike 结论 |
| T5.4 | 字符格式全套：粗斜下划线删除线、前景背景色、缩放、等宽、上下标、链接格式 | T5.2 | 3 | `crates/ct-editor/**` | 每项操作回放 canonical dump 与 oracle 一致 |
| T5.5 | 段落与列表：无序、有序、待办、缩进、换行合并 | T5.2 | 2 | `crates/ct-editor/**` | `tests_lists.cpp` 场景逐条对照 |
| T5.6 | 代码框编辑：进入退出、语法高亮、行号、宽高调整、括号自动高亮 | T5.1 | 3 | `crates/ct-editor/**` | 操作回放 |
| T5.7 | 表格编辑：重表与轻表选择规则、单元格内编辑、Tab 导航、行列增删、列宽编辑、复制粘贴 | T5.1 | 4 | `crates/ct-editor/**` | `ct_table.cc`、`ct_column_edit.cc` 行为用例 |
| T5.8 | 图片、锚点、嵌入文件、LaTeX 锚点的插入与调整 | T5.1 | 3 | `crates/ct-editor/**` | 操作回放 |
| T5.9 | 剪贴板：富文本 HTML、RTF、图片、文件双向粘贴与拖拽 | T5.4 | 3 | `crates/ct-editor/src/clipboard*.rs` | 对照 `tests_clipboard.cpp` 用例 |
| T5.10 | 拼写检查：先查 hunspell 绑定成熟度，不可用按决策门降级 | T5.1 | 2 | spike 报告、可选实现 | 拼写错误有标记与右键候选，或记录降级结论 |
| T5.11 | 查找替换接入编辑区 | T3.1、T5.1 | 2 | `crates/ct-editor/**`、`crates/ct-ui/**` | 场景用例通过 |
| T5.12 | 多节点编辑：多选节点分节显示，每节绑定真实文档，焦点编辑器与树游标分离 | T4.2、T5.1、T5.7 | 3 | `crates/ct-ui/**`、`crates/ct-editor/**` | 对照 `tests_multi_node.cpp` 场景 |

### 10.7 M6 全量功能对齐与打包（16 AU）

| ID | 任务（执行要点） | 依赖 | AU | 产出物 | 验收命令（退出码 0 为通过） |
| --- | --- | --- | --- | --- | --- |
| T6.1 | 首选项对话框全部页面按上游键表实现 | T4.1、T2.6 | 3 | `crates/ct-ui/src/prefs/**` | 每个控件能读写配置并即时生效 |
| T6.2 | 导入导出对话框接入 | T3.3、T3.4、T3.5 | 2 | `crates/ct-ui/**` | 冒烟通过 |
| T6.3 | 命令面板与代码执行状态机（`ct_state_machine.cc`） | T4.1 | 2 | `crates/ct-ui/**` | 行为用例通过 |
| T6.4 | 终端面板 VTE 等价能力：有 GPUI 终端组件则接，没有则降级 | T4.1 | 2 | 决策记录、可选实现 | 决策记录写完；若实现则启动 shell 冒烟通过 |
| T6.5 | 国际化：评估 `gettext-rs` 兼容 `po/` 40 个语言文件，不可行记录替代 | T4.1 | 2 | `crates/ct-ui/src/i18n*.rs`、spike 报告 | 至少英文与中文生效 |
| T6.6 | 性能基准：大文档打开、万节点树、内容搜索、保存耗时与内存，对照原版记录基线 | T5.12 | 3 | `docs/rust/reports/perf-report.md`、`bench/**` | criterion 报告输出；按 D2 阈值给出 PASS 或 FAIL |
| T6.7 | Linux 打包：AppImage 或 deb，依赖仅系统图形栈 | T6.6 | 2 | `packaging/**`、`docs/rust/reports/delivery.md` | 干净容器可启动，或记录阻塞与原因 |

### 10.8 M7 发布审计（2 AU）

| ID | 任务（执行要点） | 依赖 | AU | 产出物 | 验收命令（退出码 0 为通过） |
| --- | --- | --- | --- | --- | --- |
| T7.1 | 发布审计与归档：C1、C2 联合全量审计、许可证合规、发布说明、计划归档 | T6.7 | 2 | `docs/rust/reports/release-audit.md` | `bash scripts/gate.sh M7` PASS；全量验收报告 PASS；无 open blocker |

## 11. 验收指标基线（自动判定口径）

| 层级 | 指标 | 阈值或判据 | 判定脚本或命令（目标路径） |
| --- | --- | --- | --- |
| L0 | 构建与门禁 | exit 0，无 clippy 警告，无 unsafe，依赖守卫通过 | `bash scripts/check.sh` |
| L1 | fixtures 读入 dump 与原表/原树差异 | 0 字段差异；blob sha256 一致 | `cargo run -p ct-testkit -- compare` |
| L1 | 往返属性测试 | 0 失败；随机文档 ≥ 100 例 | `cargo run -p ct-testkit -- roundtrip --all` |
| L1 | 与原版互读 | 原版 CLI 能打开并导出 Rust 写出的文件 | `scripts/oracle/export_check.sh` |
| L2 | 导出 txt / html 与原版差异 | 规范化后 0 差异（资源文件清单一致） | `cargo run -p ct-testkit -- export-diff` |
| L2 | 12 个导入器结果 | 与原文语义等价，无 panic | `cargo test -p ct-import` |
| L2 | CLI 选项矩阵 | 每项退出码与输出与原版一致 | `cargo run -p ct-cli -- selftest` |
| L3 | 操作回放 dump | 样例集 100% 一致 | `cargo run -p ct-testkit -- replay --all` |
| L4 | 只读渲染与交互冒烟 | 走查清单全部通过；截图无空白或错位 | 手工走查表加冒烟脚本 |
| 性能 | 打开、保存、树滚动、搜索 | 不慢于 M0 记录的原版基线 20%（D2） | `cargo bench`、`docs/rust/reports/perf-report.md` |
| 稳定 | 长跑与无 panic | 30 分钟连续操作无崩溃、无 panic、内存不增长 | 冒烟脚本 |

> 上表为初始值；M0 末由 A0 汇总、AH 确认后写入 `docs/rust/spec/acceptance.md` 冻结。任务不得直接改阈值；确有不达标须记录原因、影响、替代方案，走 `decisions.md` 并由 AH 确认。

## 12. 测试策略与质量门禁

1. **L0 门禁**：每次提交运行 `scripts/check.sh`；fmt、clippy `-D warnings`、单测、依赖守卫、unsafe 禁令全部通过。
2. **L1 数据兼容**：fixtures 与随机文档的往返测试；`ct-testkit compare` 必须对注入扰动报 FAIL（防止测试放水）。
3. **L2 headless 行为**：导出、导入、搜索、CLI 与原版输出规范化比对。
4. **L3 交互回放**：`Op` 脚本驱动 headless 文档模型，每步 dump；原版参照由 AV 在 C++ 测试里写同等操作产出。
5. **L4 体验**：只读渲染走查表、快捷键与对话框冒烟。
6. **DoD（完成定义）**：任务完成 = 验收命令退出 0 + `docs/rust/reports/Tx.y.md` 入库 + handoff 更新 + AV 从干净分支重跑通过 + 无未登记差异（差异写入 `docs/rust/spec/known-diffs.md`）。
7. **Gate 判定**：`scripts/gate.sh Mx` 校验 `status.json`、报告、`last_check`、open blocker、`known-diffs`、`acceptance`、git 干净、无 `out/` 跟踪、无 >1 MB 入库文件（fixtures 路径白名单）。Gate 失败不得静默推进。
8. **生成数据政策**：`out/`、`target/` 不入库；fixtures 只读入库（约 400 KB）；大产物与截图不入库。
9. **差异登记**：每一处与原版的已知差异写入 `docs/rust/spec/known-diffs.md`，含证据等级、影响、处置结论（接受、修复、转后续版本）。

## 13. 风险与失败模式（Agent 视角）

| ID | 风险或失败模式 | 触发信号（可自动检测） | 应对 | 关联任务与责任 |
| --- | --- | --- | --- | --- |
| R1 | gpui-rich 处于 pre 阶段，API 破坏性变更 | 升级后 ct-editor 编译失败或转换测试漂移 | 精确锁定版本；用法限于 ct-editor；升级单独立任务并走 C1、C2 | T0.3、T5.1，W2/A0 |
| R2 | 自由富文本编辑器工作量被低估 | M4 只读能跑，M5 表格与嵌入对象迟迟不能编辑 | M1–M3 先把数据与 headless 能力锁死；M5 拆 12 张卡，表格、代码框、剪贴板各自独立，任一未过不放 G5 | M5，W2/A0 |
| R3 | 7z AES 在纯 Rust 侧支持不足 | T1.5 半天内无可用结论，或写出包原版不认 | 先前置 spike；超时走决策门，记录候选方案与许可证，由 A1/AH 拍板，不边猜边写 | T1.5、T2.3，W1/A0 |
| R4 | 历史 schema 与标记格式没有完整文档 | 老笔记能打开但字段丢失 | 从 `git log -p` 提兼容矩阵；L1 断言逐字段；fixtures 覆盖多版本 | T1.2、T1.4，W1 |
| R5 | 缺少 GTK 的 Pango 排版与打印 | PDF 导出与中文排版需要重做 | T3.4 独立 spike，先定字体与排版库再写导出；全链路可复现 | T3.4，W1 |
| R6 | GPUI Linux 后端限制 | 无显示环境或 Wayland 行为不一致 | T0.3 结论决定 CI 用 Xvfb 还是别的；截图回归固定渲染后端 | T0.3、T4.1，W2 |
| R7 | 许可证与来源混乱 | 非 GPL 兼容依赖进入；上游片段缺出处 | C2 每次复核新增依赖许可证；引用上游代码注明文件行号；整体 GPL-3.0 | 全流程，AV/A0 |
| R8 | Agent 幻觉或证据不足被写成定论 | 规格含无来源断言；`[O]` 被标成 `[H]`；AV 抽检无法复现 | 证据等级强制标注与复现命令；AV 抽检；问题回退重做并在 handoff 记录 | 全流程，AV/A0 |
| R9 | 上下文丢失或交接漂移 | 新会话无法从 handoff 复跑；下一条命令缺失；分支落后 | 每会话写 handoff（含命令与退出码）；任务 ≤ 1 AU；续作先跑基线；A0 检查交接完整后才放下一会话 | 全流程，Worker/A0 |
| R10 | 重复失败或循环消耗 | 同根因尝试 > 3 次或 AU 超计划 150% | 自动转 `blocked`，A0 复核；记录已尝试假设，禁止重复同一命令或改动；必要时拆任务或请 AH 决策 | 全流程，A0 |
| R11 | 仓库或文件被破坏 | `git status` 异常、历史改写、`tests/data_данные` 变更、大文件入库 | 落实 §8.2 禁令；A0 合并前检查 `git diff --stat` 与路径白名单；破坏性操作需 AH 批准并有备份 | 全流程，A0 |
| R12 | unsafe 回流 | 自有 crate 出现 `unsafe` 或缺少 `forbid(unsafe_code)` | `scripts/check.sh` 自动扫描并把关；C1、C2 一票否决 | 全流程，AV/A0 |
| R13 | 环境不确定 | 工具缺失、网络或版本漂移；同一命令多次结果不同 | 固定工具链版本；依赖锁文件入库；关键步骤记录环境哈希；缺工具按经验自行安装并记入 docs | T0.1–T0.4，W1/W2 |
| R14 | 凭据泄露 | grep 检测到 `github_pat_` 或 token 模式；脚本含明文凭据 | 使用现有 credential helper，不落盘明文；提交前扫描；发现即撤销并通知 AH | 全流程，A0 |

## 14. 前置决策（D1–D6，含默认值）

> 未收到 AH 明确修改前，一律按「默认值」执行并记录；已记录在 `docs/rust/plan/decisions.md` 的结论优先。修改任一决策须由 AH 确认并同步更新 `acceptance.md`（若涉及阈值）。

| 编号 | 事项 | 默认值（未答复即按此执行） | 可修改内容 | 最晚确认点 |
| --- | --- | --- | --- | --- |
| D1 | 验收口径：是否接受「非逐字节一致、语义与行为等价」 | **接受**；按 §11 阈值，M0 冻结 | 改为更严或更宽阈值（需 AH 批准） | M0 Gate 前 |
| D2 | 目标平台与性能预算 | **Linux 为 v1 唯一 GA 平台（X11 首选，Wayland 以 T0.3 结论为准）；core 保持无平台依赖；性能不慢于 M0 基线 20%** | 指定其他平台或预算 | M0 Gate 前 |
| D3 | 范围边界：Windows、macOS、VTE、LaTeX | **Windows 与 macOS 不进本期；VTE 面板与 LaTeX 图片按决策门可降级；Android 只留接口** | 纳入某一项（需重估范围） | M0 Gate 前 |
| D4 | gpui-rich 版本锁定与升级策略 | **锁定 0.1.0-pre.3（或 T0.3 spike 指定的 patch）；升级单独立任务，只改 ct-editor 与转换测试** | 放宽到跟踪上游最新版 | T0.3 报告后 |
| D5 | 许可证与上游代码来源 | **仓库沿用 GPL-3.0；上游 C++ 只作规格与 oracle，不逐行翻译；引用片段注明文件与行号；新增依赖逐个登记许可证** | 更换许可证或引入新来源 | T0.1 前 |
| D6 | 入库与测试数据政策 | **`tests/data_данные` fixtures 只读入库（约 400 KB）；`out/`、`target/`、截图、导出物、>1 MB 文件不入库；`manifest.sha256` 记录生成物哈希** | 允许入库其他大文件或禁止 fixtures | T0.5 前 |
| D7 | PDF 导出后端选型 | **P2 printpdf 0.14.0（纯 Rust，禁用默认 html 特性）** | 改用其他后端 | T3.4 前（已批准） |
| D8 | v3.0 重基线：UI 真实复刻优先 | **自 2026-12-28 起计划升级 v3.0；M0–M7 归档保留；新增 P0 + M8–M13；六条完成标准为 Gate 硬条件；禁止 placeholder 进 Gate** | 调整波次/范围或依赖审批 | 每阶段 Gate 前（2026-12-28 已批准） |

## 15. 交付物清单

| 交付物 | 里程碑 | 位置 | 说明 |
| --- | --- | --- | --- |
| Workspace 骨架与门禁脚本 | M0 | `Cargo.toml`、`crates/`、`scripts/` | 可构建；门禁与故障注入可复跑 |
| Oracle 构建与 fixtures | M0 | `scripts/oracle/`、`docs/rust/oracle.md`、`crates/ct-testkit/fixtures/` | 原版 CLI 可调；fixtures 只读 |
| GPUI 栈 spike 与 PDF spike 报告 | M0、M3 | `docs/rust/spikes/` | 含编译或测试日志、结论 |
| Rust 数据层与 CLI | M1–M3 | `crates/ct-core`、`ct-format`、`ct-storage`、`ct-search`、`ct-export`、`ct-import`、`ct-cli` | 无 GUI 依赖；L1、L2 通过 |
| GPUI 外壳与编辑器 | M4–M5 | `crates/ct-ui`、`crates/ct-editor` | 只读浏览与编辑能力 |
| 全量功能对齐与 Linux 打包 | M6 | `crates/ct-ui`、`packaging/` | 首选项、导入导出、i18n、打包 |
| 规格与契约 | M1–M5 | `docs/rust/spec/{core-model,ctb-schema,richtext-markup,config-keys,acceptance,known-diffs}.md` | 每份附证据等级与复现命令 |
| 验收报告与 Gate 记录 | M0–M7 | `docs/rust/reports/Tx.y.md`、`gate-Mx.md`、`verify-Tx.y.md`、`release-audit.md` | 命令退出码与指标 |
| 过程记录 | 全程 | `docs/rust/plan/{status.json,blockers.md,decisions.md,tasks/,handoff/}` | 进度、决策、交接可追溯 |
| 在线镜像 | 全程 | 飞书在线文档 | 每次提交后同步，正文给链接 |
| UI 差异基线、设计资产冻结与 parity matrix | P0 | `docs/rust/spec/ui-parity-matrix.md`、`docs/rust/spec/ui-assets/`（索引/清单）、`docs/rust/reports/gate-P0.md` | 原版基准截图（`out/`，不入库）、菜单/工具栏/快捷键/对话框/CSS/主题/图标/i18n 资产与逐项状态 |
| 真实主窗、树侧栏、富内容编辑、对话框与全量视觉复刻 | M8–M12 | `crates/ct-ui`、`crates/ct-editor`、`docs/rust/reports/gate-M8..M12.md` | 真实界面与端到端交互；固定尺寸原版/RustCT 截图对照；C/AV 复核 |
| 发布与安装验收 | M13 | `.github/workflows/`、`packaging/`、`docs/rust/reports/gate-M13.md` | release 自动构建、干净 Ubuntu `dpkg -i`/Xvfb/卸载复验与发布归档 |

## 16. 变更控制与同步机制

- **单一进度源**：`docs/rust/plan/status.json` 由 A0 在每次任务合并或状态变化后更新；AV 复核结果写入 `docs/rust/reports/verify-Tx.y.md`。
- **会话级同步**：Worker 每次会话结束向 A0 返回固定格式：任务 ID、分支与 commit、改动文件、验收命令退出码、AU 消耗、阻塞项、下一条命令（即 handoff 摘要）。A0 汇总后向 AH 汇报。
- **Gate 记录**：每个 Gate 生成 `docs/rust/reports/gate-Mx.md`：任务清单与状态、每条验收命令退出码、未决风险、遗留差异、AH 签字（如需）。Gate 未过时 A0 生成整改项并回写 `blockers.md`。
- **变更阈值**：任务 AU 消耗超计划 150%、验收命令或阈值变化、写域外改动、新依赖或新许可证、范围新增，须由 A0 提交变更说明（原因、影响、追加 AU、是否转后续版本）并经 AH 确认。批量小修（同一任务内 ≤ 0.5 AU）可由 A0 记录后执行。
- **分支同步**：每次合并前 A0 将 `reimpl` 最新提交合入任务分支（或要求 Worker rebase），禁止任务分支长期落后；Gate 通过后 A0 合并 `reimpl → RustCT` 并打 tag `m0`–`m7`（v3.0 阶段 P0/M8–M13 的 tag 命名与发布节奏由 AH 逐阶段确认，不得移动既有 `m7`/`m7-release`），仅此路径推送 `RustCT`。
- **文档与在线镜像**：本计划与配套文档每次提交后同步更新飞书在线文档（当前镜像地址见正文链接），移动端以在线链接查看；内容冲突时以仓库文件为准。
- **历史记录**：`decisions.md` 按时间追加，不改写旧记录；`blockers.md` 关闭后保留解决摘要；`known-diffs.md` 每次 Gate 必须复核。


## 17. v3.0 重基线与执行计划（P0 + M8–M13，2026-12-28 AH/北仑批准）

> **重基线背景**：M0–M7 已完成数据层、headless 功能、GPUI 只读外壳（M4）、编辑器逻辑（M5）、打包与发布审计（M7）并已归档；但真实用户界面（菜单栏、工具栏、树侧栏、富文本编辑交互、对话框、主题/CSS/图标/i18n 等）尚未达到与原版 CherryTree v1.7.4 视觉与行为等价的交付标准。v3.0 在不改写 M0–M7 归档与既有门禁的前提下，将工作重心切换为真实 UI 复刻，新增 P0 与 M8–M13。决策记录见 `docs/rust/plan/decisions.md` D8。

### 17.1 六条完成标准（Gate 硬条件，禁止 placeholder 进 Gate）

1. **真实界面可见**：应用启动后必须在真实 GPUI 窗口中呈现对应的真实界面（真实菜单栏、工具栏、树侧栏、编辑区、状态栏、对话框等），不得以文本占位、空壳或仅 `logic-only` 通过 Gate；每阶段附真实运行截图/走查记录（截图放 `out/`，记录路径、尺寸、哈希与复现命令，不入库）。
2. **端到端可操作**：从启动、新建/打开/保存文档、树节点操作、富文本编辑、菜单/工具栏/快捷键/对话框操作到目标结果必须形成可实际操作的闭环；每个波次提供可重跑的交互/自动化验证脚本或固定操作脚本，并附退出码与结果。
3. **菜单/工具栏/对话框/快捷键/主题/图标/i18n 与原版一致**：逐项对照上游 CherryTree v1.7.4 的菜单结构、工具栏项、对话框字段与布局、快捷键绑定、主题/CSS 变量、图标资产与 i18n 文案；`docs/rust/spec/ui-parity-matrix.md` 逐项标注 `implemented` / `logic-only` / `missing` / `blocked` 与目标波次，任何差异须登记 `docs/rust/spec/known-diffs.md` 并经 AH 批准，不得静默降级。
4. **固定尺寸截图对照**：统一固定窗口尺寸（基准 `1280x800`）、Xvfb 环境、字体、缩放、主题、语言与样例文档，在原版 CherryTree 与 RustCT 同一场景下生成基准截图与对照截图；关键界面逐项视觉走查并留档，阻塞项/差异项在 Gate 报告中列明；截图文件与 manifest 放 `out/` 不入库。
5. **门禁不降级**：保留并继续执行 `scripts/check.sh`（依赖守卫、unsafe 守卫、fmt、clippy `-D warnings`、workspace tests）、独立 C/AV 复核、`scripts/gate.sh` 与 clean worktree 要求；禁止放宽阈值、删除断言或跳过失败测试；测试数量与覆盖不得回退；未通过的项如实标 `NOT VERIFIED` / `blocked`，禁止伪造 PASS。
6. **禁止 placeholder 进 Gate**：任何 P0/M8–M13 Gate 不得把占位面板、占位菜单、空对话框、未接线命令、假数据或文档里的 `implemented` 标记当作完成证据；未实现项必须标 `missing` 或 `blocked` 并列出后续任务/审批项，只有真实界面、真实交互、真实资产与可复跑证据齐全才可进入 Gate 判定。

### 17.2 可行性结论（2026-12-28 评估，写入计划基线）

- **可行**：当前 GPUI/gpui-kit/gpui-rich 构建环境可用（M4/M5 已产出可编译运行的 `ct-ui` 与截图；共享 target 与 `scripts/m4-env.sh` 可用）；`out/oracle-src` 原版源码与可执行二进制在位；宿主机具备 `sudo apt` 权限，可安装本机缺失的 GTK3/gtkmm 等 13 个原版运行/构建库（gtk3、gtkmm、gtksourceview、gspell、xml++、uchardet、fmt 等），满足启动原版生成基准截图与提取资产的条件。
- **主要风险（需 P0 验证并决定 M8 细节冻结）**：
  1. GPUI/gpui-kit/gpui-rich 的组件覆盖度（树、菜单栏、工具栏、对话框、富文本布局与交互、输入法/选区/滚动等）与上游 GTK 行为差异，必要时需补充自研组件或审批新增依赖。
  2. 终端面板（VTE）、原生文件选择器等三方依赖需走依赖门与 AH 审批（D3/§3.1），未获批前以可验证的替代方案或 `blocked` 记录，禁止占位冒充实现。
  3. 上游 GTK 默认外观（主题/CSS/图标/字体/窗口装饰/控件度量）需资产级复刻；GTK 与 GPUI 渲染差异需通过固定尺寸截图对照与样式映射逐项收敛。
  4. 全量 UI 复刻规模大、交互面广；通过 P0 资产冻结、M8 先冻结主窗真实外壳、随后分阶段 M9–M12 收敛，M13 收口发布与安装验收；每阶段 Gate 前需 AH 确认差异与未决项。
- **结论**：v3.0 路线可行；P0 完成前不锁定 M8 细粒度任务卡与验收截图基线；P0 发现重大阻塞时在 `blockers.md` 登记并提请 AH 决策，不得跳过 P0 Gate。

### 17.3 P0 — 差异基线与设计资产冻结（10 AU）

| 任务 | 主题 | 依赖 | 写域/产物 | 验收要点 |
| --- | --- | --- | --- | --- |
| P0.1 | 原版运行环境与原版 CherryTree 基准截图采集 | 无 | `docs/rust/spec/ui-parity-matrix.md` 初稿、`out/ui-baseline/`（截图/manifest 不入库）、`docs/rust/reports/P0.1.md` | 安装缺失 GTK3/gtkmm/gtksourceview/gspell/xml++/uchardet/fmt 等依赖；启动原版 CherryTree；以固定 `1280x800`、固定主题/语言/样例文档采集主窗/菜单/工具栏/树/编辑区/对话框基准截图；记录命令、版本、截图路径/尺寸/SHA-256 |
| P0.2 | 上游设计资产冻结 | P0.1 | `docs/rust/spec/ui-assets/`（菜单树、工具栏、快捷键表、对话框清单、CSS/主题 token、图标清单、i18n po 索引）、`docs/rust/reports/P0.2.md` | 从 `out/oracle-src` 提取完整菜单/工具栏/快捷键/对话框/CSS/主题/图标/i18n 资产；ASCII/结构化清单入库（大资产只入库索引/manifest）；逐项标注上游证据文件与行号 |
| P0.3 | UI parity matrix 与依赖/风险审计 | P0.1, P0.2 | `docs/rust/spec/ui-parity-matrix.md`、`docs/rust/reports/P0.3.md` | 逐项标注 `implemented`/`logic-only`/`missing`/`blocked` 与目标波次（M8–M13）；列出 GPUI/gpui-rich 覆盖缺口、终端/文件选择器等三方依赖审批项、GTK 外观资产级复刻清单与风险；不把 placeholder 记为 implemented |
| P0.4 | P0 Gate 与 M8 细节冻结 | P0.1–P0.3 | `docs/rust/reports/gate-P0.md`、`docs/rust/plan/tasks/T8.1–T8.7.md`、`docs/rust/plan/handoff/P0.4.md`、`status.json` | P0 Gate 全绿（真实原版截图、资产清单、parity matrix、风险/审批清单）；冻结 M8 七个任务卡与验收截图场景；clean worktree 重跑门禁不回归 |

### 17.4 M8 — 主窗口真实外壳（20 AU，P0 通过后细化任务卡）

目标：用真实 GPUI 主窗口替代占位外壳，形成可见、可操作、与上游主窗结构一致的主界面。任务初始化（status.json 同步登记，P0.4 冻结细节）：

| 任务 | 主题 | 依赖 | 写域 | 验收要点（概要） |
| --- | --- | --- | --- | --- |
| T8.1 | 真实主窗口布局与窗口/文档生命周期 | P0.4 | `crates/ct-ui/**` | 真实主窗（标题栏/菜单栏/工具栏/树侧栏/编辑区/状态栏占位由真实组件布局）；新建/打开/保存/关闭文档生命周期；固定尺寸截图对照 |
| T8.2 | 真实菜单栏与菜单项 | T8.1, P0.2 | `crates/ct-ui/**` | 按上游菜单树渲染真实可点击菜单（文件/编辑/视图/插入/格式/搜索/工具/帮助等），菜单项状态/快捷键/子菜单正确；非占位 |
| T8.3 | 真实工具栏 | T8.1, P0.2 | `crates/ct-ui/**` | 上游工具栏按钮、图标、分组、tooltip、禁用/可用状态；可点击触发命令 |
| T8.4 | 状态栏与窗口标题 | T8.1 | `crates/ct-ui/**` | 真实状态栏（行列/修改状态/文件信息/缩放等上游字段）；窗口标题随文档/修改状态更新 |
| T8.5 | 主题/CSS/字体/图标资产接入 | T8.1, P0.2 | `crates/ct-ui/**`, `assets` 索引 | 接入上游主题/CSS 变量/图标/字体映射；默认主题与固定尺寸截图对照；资产不入库时在 `out/` + manifest 记录 |
| T8.6 | 命令注册表与菜单/工具栏/快捷键接线 | T8.2, T8.3 | `crates/ct-ui/**` | 命令集中注册、菜单项/工具栏/快捷键绑定同一命令；状态与可用性联动；快捷键表与上游一致或登记差异 |
| T8.7 | 命令面板与 i18n 接入主窗 | T8.2, T8.3, T8.5 | `crates/ct-ui/**` | 命令面板真实可搜索/执行；i18n 文案接入菜单/工具栏/状态栏/面板；语言切换/回退符合上游或登记差异 |

> M8 任务卡在 P0.4 冻结后由 A0 派发；每个任务保持独立写域与 C/AV 复核，禁止以占位控件、静态图片或 `logic-only` 冒充真实界面。

### 17.5 M9–M13 里程碑规划（逐阶段细化任务卡与 AU）

- **M9 树侧栏与编辑交互闭环**：真实树侧栏（节点增删改/拖拽或移动/排序/书签/过滤/搜索定位）、节点属性入口、富文本编辑视图真实交互（选区、字符格式、撤销/重做、查找替换 UI 接线、剪贴板基础）与端到端编辑闭环；固定尺寸截图对照与真实交互验证。
- **M10 富内容编辑界面**：重/轻表格、代码框、图片/锚点/嵌入文件、列表/待办、LaTeX 锚点、链接等富内容控件的真实渲染与编辑交互；输入/粘贴/保存往返兼容既有 L1 数据层；逐项 parity matrix 与截图对照。
- **M11 对话框与附属功能**：首选项、查找替换、导入/导出、打印、节点属性、书签、备份/配置、关于/关于帮助等真实对话框；终端面板与原生文件选择器等三方依赖按 D3/依赖门审批后接入，未获批项登记 `blocked` 并说明替代/后续计划，禁止 placeholder 进 Gate。
- **M12 视觉与行为全量复刻**：菜单/工具栏/对话框/快捷键/主题/CSS/图标/字体/i18n/布局全量收敛；固定尺寸截图逐项对照与视觉走查；行为交互全量回归与 known-diffs 审计；未决差异需 AH 签字。
- **M13 发布与安装验收**：release 自动构建（tag `m*` 与手动 dispatch）、stripped `.deb`/`.tar.gz`/`SHA256SUMS`、干净 Ubuntu 22.04 `dpkg -i`/`dpkg -s`/Xvfb 启动存活/卸载复验、真实 Debian/Ubuntu 安装复验、性能基线与长跑等历史 NOT VERIFIED 项补测、最终发布审计/归档与 tag 流程经 AH 确认。

### 17.6 v3.0 Gate 与执行波次

- **P0 Gate**：P0.1–P0.4 全 `done`；原版基准截图 manifest、设计资产清单、`ui-parity-matrix.md`（无 placeholder 误标）、风险/依赖审批清单与 `gate-P0.md` 齐备；clean worktree；`gate.sh` 扩展 P0 支持后 PASS。
- **M8–M12 Gate**：各里程碑任务全 `done`；六条完成标准逐条证据（真实界面可见/端到端可操作/资产与文案一致/固定尺寸截图对照/门禁不降级/无 placeholder）；C1/C2 独立复核 PASS；`known-diffs.md` 同步；AH 确认差异与放行。
- **M13 Gate**：发布构建与安装复验闭环；所有遗留差异/补测项有结论或 AH 接受记录；clean worktree、无残留 `ct-ui`/`Xvfb`/cargo 进程；Gate 文档、status、飞书同步。
- **执行顺序**：P0（并行 P0.1/P0.2 → P0.3 → P0.4）→ M8（T8.1 先行，T8.2/T8.3/T8.4/T8.5 并行，T8.6/T8.7 收口）→ M9 → M10 → M11 → M12 → M13。每阶段必须通过 Gate 后才进入下一阶段或合并 `RustCT`；未获 AH 确认不得移动既有 `m7`/`m7-release`。

## 附录 A：证据来源、复现命令与关键事实

### A.1 分析对象与路径

- 上游仓库：`https://github.com/giuspen/cherrytree`，基线 `master @ 1d4923ea0997987979b201077e1e514940441ac6`（2026-12-24），tag `v1.7.4`。
- 工作仓库：`https://github.com/kaspter/cherrytree`，基线分支 `RustCT`（空树起点 `60227de2`），集成分支 `reimpl`，任务分支 `agent/Tx.y`。
- 上游源码：`src/ct/**`；测试与 fixtures：`tests/**`、`tests/data_данные/**`；设计说明：`MULTI_NODE_EDITOR.md`、`AGENTS.md`、`BUILDING.md`。
- 计划参考：`kaspter/bmlvoi` 的 `usound` 分支 `docs/plan/usound逆向重实现开发计划.md`（AI Agent 执行版），用于对齐编排约定。

### A.2 常用取证命令（仓库根目录可执行）

```bash
# 1) 查看上游数据层建表语句与存储常量
git grep -n "CREATE TABLE" master -- src/ct/ct_storage_sqlite.cc
git show master:src/ct/ct_const.h | sed -n '30,140p'
# 2) 直接查 fixture 的 SQLite 表（真值）
sqlite3 crates/ct-testkit/fixtures/test_документ.ctb '.tables' 'select count(*) from node;'
# 3) 查看上游 XML 存储与富文本 token
git show master:src/ct/ct_storage_xml.cc | head -80
git grep -n "weight_\|CT_XML" master -- src/ct/ct_parser.cc | head -30
# 4) 运行 Rust 门禁与测试
bash scripts/check.sh
cargo test --workspace
# 5) 调用原版 CLI oracle（路径见 docs/rust/oracle.md）
bash scripts/oracle/cherrytree.sh --export_to_html_dir /tmp/ct_out tests/data_данные/test_документ.ctb
```

### A.3 任务与分析依据映射

| 任务 | 主要依据 | 证据等级 |
| --- | --- | --- |
| T1.1、T1.2 | `ct_types.h`、`ct_storage_sqlite.cc` 建表语句与位域注释；fixtures 实际表内容 | [H] + [T] |
| T1.3、T2.2 | `ct_storage_xml.cc`、`ct_xml_compat.h`；`.ctd` fixtures | [S] + [T] |
| T1.4 | `ct_parser*.cc`、`ct_const.h` 的颜色与标记常量 | [S] + [H] |
| T1.5、T2.3 | `ct_storage_control.cc` 的 `_extract_file` 与 `_package_file`；`ct_p7za_iface.cc` | [S] |
| T2.6 | `ct_config.cc` 的键表与 `config.cfg` 格式 | [S] |
| T3.x | `ct_export2*.cc`、`ct_imports.cc`、`ct_app.cc` CLI 选项；原版 CLI 输出 | [S] + [O] |
| T4.x、T5.x | `ct_main_win*.cc`、`ct_text_view.cc`、`ct_table*.cc`、`ct_codebox.cc`、`ct_clipboard.cc`、`ct_list.cc`、`MULTI_NODE_EDITOR.md` | [S] + [H] |

### A.4 关键事实速查

- 文档类型与扩展名：`.ctb`（SQLite）、`.ctd`（XML）、`.ctx`（SQLite 加密 7z）、`.ctz`（XML 加密 7z）、目录多文件；`ct_const.h` 常量 `CTDOC_*`。
- SQLite 表：`node`、`codebox`、`grid`、`image`、`children`、`bookmark`；详见 `ct_storage_sqlite.cc:41-118`。
- 导入器 12 个：HTML、Tomboy、Zim、纯文本、Markdown、KeepNote、Mempad、IndentedList、Treepad、Leo、RedNotebook、NoteCase。
- 锚定对象 8 种：CodeBox、TableHeavy、TableLight、ImagePng、ImageAnchor、ImageLatex、ImageEmbFile、Link。
- 资源数量：`icons/` 848 文件、`styles/` 13 XML、`po/` 40 文件、`language-specs/` 8 文件、`hunspell/` 39 文件。

## 附录 B：模板与规范

### B.1 `docs/rust/plan/status.json` 示例

```json
{
  "schema": 1,
  "updated_at": "2026-12-26T12:00:00+08:00",
  "integration_branch": "reimpl",
  "base_commit": "<T0.1 时 RustCT 的 SHA>",
  "tasks": {
    "T0.1": {
      "milestone": "M0",
      "state": "todo",
      "owner": null,
      "branch": null,
      "au_planned": 2,
      "au_spent": 0,
      "attempts": 0,
      "handoff": "docs/rust/plan/handoff/T0.1.md",
      "report": "docs/rust/reports/T0.1.md",
      "last_check": null,
      "blocker": null
    }
  },
  "gates": {
    "M0": {"state": "pending", "report": "docs/rust/reports/gate-M0.md", "approved_by": null}
  }
}
```

### B.2 Handoff `docs/rust/plan/handoff/Tx.y.md` 模板

```markdown
# Handoff Tx.y — <任务名>
- 状态：in_progress | blocked | review | done
- 分支/commit：agent/Tx.y @ <SHA>
- AU：已用 x / 计划 y
- 写域内改动：<文件列表>
- 已完成：<可验证的事实>
- 验证命令与结果：<命令> → exit 0；指标 <...>
- 证据等级：[H]/[S]/[T]/[O] 对应条目
- 未决问题 / 阻塞：<无 或 列表>
- 下一条命令（续作直接执行）：<命令>
- 交接给：A0 / AV
```

### B.3 任务卡 `docs/rust/plan/tasks/Tx.y.md` 模板

```markdown
# Tx.y <任务名>
- 目标：<一句话可验证目标>
- 依赖：<前置任务或决策>
- 写域：<允许修改路径>
- 输入证据：<附录 A 行 + 需要重跑的命令>
- 实现步骤：1) … 2) …
- 验收命令：<命令>（预期 exit 0；阈值或判据）
- 交付物：<文件路径 + 报告>
- 禁止/边界：<不得改的文件、不得引入的依赖>
- 失败升级：同根因 3 次或 AU 超 150% → blocked + 提问
```

### B.4 提交信息规范

```text
<type>(Tx.y): <一句话变更>

Evidence: [S] <文件:行>; [T] <fixture>; [O] <命令输出摘要>
Checks: <验收命令> -> exit 0 (<关键指标>)
Refs: <相关 tasks/handoff/规格路径>
```

### B.5 Gate 报告 `docs/rust/reports/gate-Mx.md` 模板

```markdown
# Gate Mx 记录
- 时间/触发：<时间> / <A0>
- 任务状态：<任务ID: done/...>（来源 status.json 快照）
- 自动检查：`bash scripts/gate.sh Mx` → exit <0/非0>
- 逐项验收：<任务 → 命令 → exit → 指标或报告>
- 未决阻塞：<无 / 列表>
- 已知差异：<known-diffs 摘要>
- 人工确认：<AH / 待确认 / 不适用>
- 结论：PASS / FAIL（整改项：…）
```

### B.6 任务报告 `docs/rust/reports/Tx.y.md` 模板

```markdown
# Tx.y 报告 — <任务名>
- 分支：`agent/Tx.y`（自 `reimpl`）；写域改动：<文件>
- 状态：<done | blocked | review>
- AU：已用 x / 计划 y
## 做了什么
## 验收命令与结果
| 命令 | 结果 |
## 未决项 / 阻塞
## 下一步
```

## 附录 C：术语

| 缩写 | 含义 |
| --- | --- |
| `.ctb` / `.ctd` / `.ctx` / `.ctz` | SQLite 文档 / XML 文档 / SQLite 加密包 / XML 加密包 |
| fixture | 上游 `tests/data_данные` 的测试文档样本，只读真值 |
| oracle | 上游 C++ 与原版 CLI，用于行为与导出比对 |
| canonical dump | 规范化后的文档结构 JSON，用于 exact diff |
| AU | Agent 工作单元（1 次独立会话，≤ 60 次工具调用、≤ 约 400 行或 1 份文档） |
| A0 / W1–W2 / AV / AH | 编排 Agent / 实现 Agent / 独立验证 Agent / 人工审批者 |
| C1 / C2 | AV 的两个审查维度：正确性审查 / 独立复核 |
| Gate | 里程碑自动判定关卡，`scripts/gate.sh Mx` 退出码 0 为通过 |

---

> 本文为 v3.0 计划基线（2026-12-28；v2.0 基线 2026-12-26，M0–M7 归档记录保留于 §9–§10 及历史报告）。任何对范围、阈值、D1–D8 默认值、任务增删的修改，均须记录于 `docs/rust/plan/decisions.md` 或 `docs/rust/reports/gate-Mx.md`，并在本文件留存修订记录，不得静默变更。
