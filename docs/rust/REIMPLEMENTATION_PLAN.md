# CherryTree Rust 重实现计划（Agent 执行版）

| 项 | 值 |
| --- | --- |
| 文档版本 | v1.0，2026-12-26 |
| 上游基线 | giuspen/cherrytree `master` @ `1d4923ea`（2026-12-24），最近发布 tag `v1.7.4` |
| 工作仓库 | `kaspter/cherrytree`，分支 `RustCT`（空树起点 `60227de2`） |
| 目标技术栈 | Rust + GPUI + gpui-rich + rusqlite（crates.io 当前版本：gpui 0.3.0、gpui-rich 0.1.0-pre.3、gpui-kit 1.1.0、rusqlite 0.44.0、quick-xml 0.43.0） |
| 许可证 | GPL-3.0（沿用上游；复制或翻译上游代码的产物整体按 GPL-3.0 发布） |
| 目标平台 | Linux 为 v1 唯一 GA 平台；core/storage 保持无平台依赖，为后续 Android 留口 |

本计划写给执行者 agent 使用。每个任务卡都包含输入、产出、验收命令和完成定义，agent 按卡施工，审查 agent 按卡验收，不依赖口头约定。

## 1. 复刻定义与验收等级

复刻的判定不看界面相似度，只看四层可机器验证的结果，从 L1 起逐层必过：

| 等级 | 内容 | 判定方式 |
| --- | --- | --- |
| L0 构建 | 每个 crate 可编译，fmt、clippy、单测全绿 | `scripts/check.sh` 退出码 0 |
| L1 数据兼容 | 原版所有文档格式读入、写出、再读入语义等价，与原版可互读 | fixtures 逐字段 dump diff 为空，图片与嵌入文件按 sha256 比对 |
| L2 headless 行为 | CLI 导出、导入、搜索的结果与原版一致 | 与原版 CLI 输出规范化后比对 |
| L3 交互 | 编辑操作序列回放后文档状态与原版一致 | 操作脚本驱动 headless 文档模型，输出 canonical dump 比对 |
| L4 体验 | 菜单、快捷键、对话框、主题逐项对照原版 | 人工走查清单 + 自动化冒烟 |

明确不做或延后：Windows 与 macOS 打包、GTK3/GTK4 双栈兼容、移动端外壳。原版中依赖 GTK 或系统工具的少数能力（VTE 终端、外部 LaTeX 编译）在 v1 允许降级为可选项，降级必须在文档中注明，不能静默缺失。

## 2. 上游盘点和任务切分依据

`src/ct` 共 101 个 `.cc/.h`、59,520 行（不含 `src/7za` 与两个子模块）；`tests` 下 12 个测试文件 4,793 行，fixtures 在 `tests/data_данные`。`src/7za` 是打包进来的 7-Zip，`src/spdlog`、`tests/googletest` 是子模块。`sandbox/` 是其它语言的旧原型，只作参考，不移植。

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

上游在 `MULTI_NODE_EDITOR.md` 里记录了多节点编辑器的结构：多选树节点、每个选中节点一个临时 `CtTextView` 节，共用节点真实 buffer；`curr_tree_iter()`、`get_text_view()`、`tree_cursor_iter()`、`selected_tree_iters()` 四个概念分离。Rust 侧重实现时要原样保留这套区分。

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
scripts/       check.sh 等门禁脚本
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
| `gpui` | 0.3.0 | 窗口、事件、渲染底座 | ct-ui、ct-editor |
| `gpui-kit` | 1.1.0 | 树、面板、菜单、对话框等现成组件 | ct-ui |
| `gpui-rich` | 0.1.0-pre.3 | 富文本文档模型、布局、编辑渲染 | ct-editor |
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

三方依赖内部自带的 unsafe 不算违反，但 C2 在依赖登记表里记录每个依赖是否含 unsafe 及其用途。如果某项能力非得靠 unsafe 才能做，不得在本项目里手写 unsafe，只能换 safe 的上游 crate，或者提交 A1 评审走决策门，评审不通过就不做。

unsafe 同时是审查一票否决项：C1 的正确性审查和 C2 的独立复核都把 unsafe 当否决条件。

## 4. 先冻结的核心契约

契约由 A1 在 T1.1 整理成 `docs/rust/contracts/core.md`，B 按契约实现，C 按契约审查。初稿字段直接来自上游，不得自由发挥：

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
| `.ctb` | SQLite 单文件 | 上表 5 张表；`node.txt` 是 CherryTree 自己的富文本标记流 | 用 rusqlite 读写；历史 schema 变体要单独列表兼容 |
| `.ctd` | XML 单文件 | 节点、富文本、表格、代码框均为 XML 子树 | 用 quick-xml；注意属性与文本转义的逐字节对齐 |
| `.ctx` / `.ctz` | 7z AES 加密包 | 上游调 `p7za_extract` / `p7za_archive` 解包出 `.ctb` / `.ctd` | Rust 侧优先纯 Rust 7z 实现，AES 支持不足时按 T1.5 的决策门走备选方案 |
| 多文件目录 | 目录树 | `ct_storage_multifile.cc` 每节点一个 xml 加子目录列表 | 写出前先按原版目录结构规范采样 |
| `config.cfg`、`print.cfg` | GKeyFile | `Glib::KeyFile` 的 INI 风格格式，包含全部首选项键 | 只迁移用户实际用到的键会破坏升级兼容，必须按原版键表全量提取 |

历史兼容是单独的工作量：`.ctb` 的 schema 在十余年里改过多次，T1.2 必须先从 `git log -p master -- src/ct/ct_storage_sqlite.cc` 提取历次建表语句、字段含义变化和版本判断逻辑，形成兼容矩阵，再写代码。

## 6. 验证体系

fixtures 直接取上游 `tests/data_данные` 中已有的文件：`7zr.ctz`、`test_документ.ctb`、`test_документ.ctd`、`test_документ.ctx`、`test_документ.ctz`、`mimetype_ctb.ctb`、`test_pdf_unicode_link.ctd`、`MULTI_NODE_TEST_FIXTURE.ctd`、`KeepNote/`、`leo_test.leo`、各 BOM 文本。fixtures 只读拷贝进 `crates/ct-testkit/fixtures/`，保持 GPL-3.0 头注记。

Oracle 分两类。文档真值取自原文件的原始字节：`.ctb` 直接查 SQLite 各表，`.ctd` 直接查 XML 树，fixtures 是原版生成的，读入后的字段必须与原表、原树一一相等。行为和渲染参照取自上游 C++ 版本本身：T0.4 在 Linux 沙箱按 `BUILDING.md` 构建原版并记录构建命令与依赖清单，原版 CLI 已有 `--node`、`--node-id`、`--export_to_html_dir`、`--export_to_txt_dir`、`--export_to_pdf_dir`、`--export_overwrite`、`--export_single_file` 等选项，供 L2 导出比对调用。

canonical dump 规则：节点按 `node_id` 排序，字段固定顺序输出 JSON；时间戳、临时目录、绝对路径按正则规范成占位符；图片与嵌入文件输出 sha256；文本输出原始 UTF-8，不归一化 Unicode。比对分三级：先结构 dump 完全相等，再文本 diff，最后 blob 哈希。

交互回放（L3）：定义 `Op` 枚举（插入文本、切换粗体、插入图片、插入表格、行列增删、进入退出代码框等），在 headless 的 `ct-core` 文档上顺序 apply，每步结束 dump 一次；原版侧的参照结果由 C2 用 GoogleTest 在 `tests/` 里写同等操作的用例产出，不在 Rust 侧猜行为。

每个里程碑结束跑一次全量回归：`cargo fmt --check`、`cargo clippy --workspace -- -D warnings`、`cargo test --workspace`、`scripts/check.sh` 的依赖守卫、`ct-testkit` 的 fixtures 比对报告。

## 7. Agent 分工与协作协议

角色固定为六类，与版本推进习惯一致：

| 角色 | 职责 | 产物 |
| --- | --- | --- |
| A1 架构规划 | 冻结契约、拆任务卡、定接口，不发散实现细节 | `docs/rust/contracts/*.md`、任务卡 |
| A2 验收规划 | 从上游源码与测试提炼验收口径、反例、边界条件，不写实现 | 每张卡的验收命令与反例清单 |
| B1 数据层实现 | ct-core、ct-format、ct-storage、ct-search、ct-cli、ct-testkit | 代码与单测 |
| B2 UI 层实现 | ct-editor、ct-ui、ct-export 的界面部分 | 代码与界面冒烟脚本 |
| C1 正确性审查 | 只依据任务卡与契约独立复审，检查边界、兼容性、反例未覆盖处 | 审查意见，通过或打回 |
| C2 独立复核 | 干净工作区重新构建、跑门禁、查依赖、许可证、性能回归 | 复核记录与签署结论 |

单任务循环：A1/A2 出卡 → B 认领实现并本地提交 → C1 独立审查 → C2 干净复核 → A1 关闭卡片并更新状态表。规则如下：

- 每轮只交付任务卡点名的一项，不夹带相邻改动。
- 未经 C2 通过不得合入 `RustCT` 主线；C1 与 C2 的意见互不替代。
- 每个结论都必须附实际执行的命令与输出；测试没跑就说没跑，失败就贴失败输出，禁止用推测代替结果。
- 提交信息全英文，subject 与 body 都用英文；代码注释与文档可以中文。
- 上游源码只看行为不逐行翻译；确需复制代码片段的，在提交信息里注明出处文件与行号。

任务卡模板如下，A1 建卡时直接复制填写：

```text
Task ID: T1.2
标题: .ctb 只读加载器
角色: B1 实现 / C1 审查 / C2 复核
依赖: T1.1
输入: docs/rust/contracts/core.md；上游 src/ct/ct_storage_sqlite.cc；fixtures 清单
产出: crates/ct-storage/src/ctb/read.rs 及单测
验收:
  cargo test -p ct-storage ctb_read
  cargo run -p ct-cli -- dump fixtures/test_документ.ctb > /tmp/dump.json
  cargo run -p ct-testkit -- compare /tmp/dump.json --oracle fixtures/test_документ.ctb
完成定义: 三命令全过；C1 通过；C2 在干净工作区复核通过
禁止: 修改 ct-core 已冻结契约；顺手补写其它格式
```

## 8. 里程碑与任务卡

估算单位是相对权重，不代表日历时间，只用于排优先级。

### M0 地基（出口 G0：workspace 可构建，gpui 栈在 Linux 可跑，oracle 可用）

| ID | 任务 | 负责 | 产出 | 验收 |
| --- | --- | --- | --- | --- |
| T0.1 | cargo workspace 骨架：10 个 crate、`rust-toolchain.toml` 锁版本、`.gitignore`、根 README | B1 | `Cargo.toml`、各 crate 空 lib | `cargo test --workspace` 通过 |
| T0.2 | 门禁脚本 `scripts/check.sh`：fmt、clippy、单测、gpui 依赖守卫、ct-core 依赖守卫、unsafe 禁令检查（见 3.2） | B1 | 脚本 | 脚本退出码 0；故意引入 gpui 到 ct-core 时报错；故意写 `unsafe` 时报错 |
| T0.3 | GPUI 栈 spike：gpui 0.3、gpui-rich 0.1.0-pre.3、gpui-kit 1.1.0 在 Linux 沙箱编译，最小窗口渲染一段富文本，记录 X11/Wayland 与无显示环境可用性 | B2 | `docs/rust/spikes/gpui-linux.md` | 报告含编译日志、截图或失败原文、结论 |
| T0.4 | Oracle 构建：按 `BUILDING.md` 在沙箱构建原版 C++，记录依赖、命令、产物路径 | B1 | `docs/rust/oracle.md`、可执行文件 | 原版 CLI 能对 fixture 导出一份 HTML |
| T0.5 | `ct-testkit` 雏形：fixtures 拷贝、canonical dump 格式定义、sha256 工具 | B1 | `ct-testkit` crate | `cargo run -p ct-testkit -- list` 列出全部 fixture |

### M1 读路径（出口 G1：全部 fixtures 读出，canonical dump 与原文件真值零差异）

| ID | 任务 | 负责 | 依赖 | 产出 | 验收 |
| --- | --- | --- | --- | --- | --- |
| T1.1 | `ct-core` 文档模型与契约冻结：节点、树、块、span、锚定对象、错误类型 | A1 + B1 | T0.1 | `docs/rust/contracts/core.md`、`crates/ct-core` | 单测覆盖位域语义、树操作 |
| T1.2 | `.ctb` 只读加载：5 张表、位域解码、旧 schema 兼容矩阵 | B1 | T1.1 | `ct-storage/src/ctb/read.rs` | fixtures 的 `.ctb` 全部读通，dump 与原始表行零差异 |
| T1.3 | `.ctd` 只读加载：节点、富文本、表格、代码框 XML 子树 | B1 | T1.1 | `ct-storage/src/ctd/read.rs` | fixtures 的 `.ctd` 全部读通 |
| T1.4 | `ct-format` 富文本标记解析：先由 A2 从 `ct_parser*.cc` 与 `ct_const.h` 提取 token 全表，再实现 | A2 + B1 | T1.1 | token 表文档、parser | 解析结果加回写前的中间表示可逐字符还原原文 |
| T1.5 | 加密容器 `.ctx` / `.ctz` 读取：先 spike 纯 Rust 7z AES，不行再走决策门 | B1 | T0.4 | spike 报告、reader 或备选方案 | `7zr.ctz`、`test_документ.ctx` 解包成功且内容一致 |
| T1.6 | 目录型多文件读取 | B1 | T1.3 | `ct-storage/src/multifile` | 构造样例目录读通 |
| T1.7 | fixtures 全量比对 harness：以 SQLite 表行与 XML 节点为真值，清理路径与时间戳后 exact diff | B1 | T1.2 到 T1.6 | `ct-testkit compare` | 报告 0 差异 |

### M2 写路径与往返（出口 G2：原版与 Rust 版互读无损，往返测试全绿）

| ID | 任务 | 负责 | 依赖 | 验收 |
| --- | --- | --- | --- | --- |
| T2.1 | `.ctb` 写入：事务、原子替换、保持旧字段含义不变 | B1 | T1.2 | 写出的文件被原版 CLI 读入导出成功，语义 dump 相等 |
| T2.2 | `.ctd` 写入 | B1 | T1.3 | 同上 |
| T2.3 | 加密容器写出与目录多文件写出 | B1 | T1.5、T1.6 | 原版能打开 Rust 写出的 `.ctx`、`.ctz` 与目录 |
| T2.4 | 往返属性测试：`read(save(doc)) == doc`，`save(read(file))` 语义等于原文件 | B1 | T2.1、T2.2 | 全部 fixtures 加随机生成文档通过 |
| T2.5 | 备份与恢复：自动备份的触发条件、文件名规则对齐原版 | B1 | T2.1 | 场景脚本通过 |
| T2.6 | `config.cfg`、`print.cfg` 读写：按上游键表全量提取 | B1 | T1.1 | 键集合与原版一致，读原版配置无丢失 |

### M3 headless 功能（出口 G3：不依赖 GUI 的功能全部对齐）

| ID | 任务 | 负责 | 依赖 | 验收 |
| --- | --- | --- | --- | --- |
| T3.1 | `ct-search`：节点内容、节点名、标签、替换的语义 | B1 | T1.1 | 对照原版 `ct_actions_find.cc` 行为用例 |
| T3.2 | 导出 txt | B1 | T1.4、T2.1 | 与原版 `--export_to_txt_dir` 输出规范化比对 |
| T3.3 | 导出 html（含单文件与目录两种模式） | B1 | T1.4 | 同上，比对 HTML 结构与资源文件清单 |
| T3.4 | 导出 pdf 与打印：先 spike Rust 排版与中文字体方案，再实现 | B1 | T3.3 | 文本内容与链接目标一致，版式不做逐像素要求 |
| T3.5 | 导入器逐个实现：HTML、纯文本、Markdown、Tomboy、Zim、KeepNote、Mempad、IndentedList、Treepad、Leo、RedNotebook、NoteCase，共 12 个 | B1 | T1.4 | 每个导入器独立小任务，对照 fixtures 与原版结果 |
| T3.6 | `ct-cli` 选项对齐：`ct_app.cc` 全部选项与退出码 | B1 | T3.2、T3.3 | 选项矩阵逐项跑通 |

### M4 GPUI 外壳与只读浏览（出口 G4：能打开全部 fixtures 并正确渲染）

| ID | 任务 | 负责 | 依赖 | 验收 |
| --- | --- | --- | --- | --- |
| T4.1 | `ct-ui` 外壳：窗口、菜单命令注册表、快捷键映射、主题加载（对照 `styles/*.xml`）、配置加载 | B2 | T0.3、T2.6 | 启动、换主题、读配置不崩溃 |
| T4.2 | 树侧栏：虚拟列表、展开折叠、图标（`icons/` 848 个文件）、拖拽重排、多选模型 | B2 | T4.1 | 万节点合成树滚动流畅，多选语义对齐 `MULTI_NODE_EDITOR.md` |
| T4.3 | 只读渲染：gpui-rich 渲染段落与字符样式，叠加表格、代码框、图片、锚点、链接 | B2 | T4.1、T1.4 | 所有 fixtures 逐节点截图走查 |
| T4.4 | 状态栏、书签、节点链接跳转、只读标记显示 | B2 | T4.2、T4.3 | 冒烟脚本通过 |

### M5 编辑器（出口 G5：操作回放样例集全部与 oracle 一致）

| ID | 任务 | 负责 | 依赖 | 验收 |
| --- | --- | --- | --- | --- |
| T5.1 | `ct-editor` 文档桥：`Document` 与 gpui-rich 模型双向映射，字段一一对应 | B2 | T4.3 | 无界面往返测试：core → rich → core 相等 |
| T5.2 | 事务与撤销重做：分组对齐 `begin/end user action` 语义 | B2 | T5.1 | 连续格式操作撤销粒度用例 |
| T5.3 | 文本输入、选区、IME | B2 | T5.1 | Linux 输入法冒烟 |
| T5.4 | 字符格式全套：粗斜下划线删除线、前景背景色、缩放、等宽、上下标、链接格式 | B2 | T5.2 | 每项与 oracle dump 对照 |
| T5.5 | 段落与列表：无序、有序、待办、缩进、换行合并 | B2 | T5.2 | `tests_lists.cpp` 场景逐条对照 |
| T5.6 | 代码框编辑：进入退出、语法高亮、行号、宽度高度调整、自动高亮括号 | B2 | T5.1 | 操作回放 |
| T5.7 | 表格编辑：重表与轻表选择规则、单元格内编辑、Tab 导航、行列增删、列宽编辑、复制粘贴 | B2 | T5.1 | `ct_table.cc`、`ct_column_edit.cc` 行为用例 |
| T5.8 | 图片、锚点、嵌入文件、LaTeX 锚点的插入与调整 | B2 | T5.1 | 操作回放 |
| T5.9 | 剪贴板：富文本 HTML、RTF、图片、文件双向粘贴与拖拽 | B2 | T5.4 | 对照 `tests_clipboard.cpp` 用例 |
| T5.10 | 拼写检查：先去查 hunspell 的 Rust 绑定成熟度，不可用则按决策门降级 | B2 | T5.1 | spike 报告加功能或降级说明 |
| T5.11 | 查找替换接入编辑区 | B2 | T3.1、T5.1 | 场景用例 |
| T5.12 | 多节点编辑：多选节点分节显示，每节绑定真实文档，焦点编辑器与树游标分离 | B2 | T4.2、T5.1 | 对照 `tests_multi_node.cpp` 场景 |

### M6 全量功能对齐（出口 G6：发布候选）

| ID | 任务 | 负责 | 验收 |
| --- | --- | --- | --- |
| T6.1 | 首选项对话框全部页面按上游键表实现 | B2 | 每个控件能读写配置并即时生效 |
| T6.2 | 导入导出对话框接入 | B2 | 冒烟 |
| T6.3 | 命令面板与代码执行状态机（`ct_state_machine.cc`） | B2 | 行为用例 |
| T6.4 | 终端面板 VTE 等价能力：有 GPUI 终端组件则接，没有则降级 | B2 | 决策记录 |
| T6.5 | 国际化：评估 `gettext-rs` 兼容 `po/` 40 个语言文件；不可行则记录替代方案 | B2 | 至少英文与中文生效 |
| T6.6 | 性能基准：大文档打开、万节点树、内容搜索、保存耗时与内存，对照原版记录基线 | B1 | 数据表与回退阈值说明 |
| T6.7 | Linux 打包：AppImage 或 deb，依赖仅系统图形栈 | B1 | 干净容器可启动 |

### M7 发布

C1、C2 联合全量审计；许可证合规检查（GPL-3.0，GPUI 为 Apache-2.0 与 GPL-3.0 兼容）；发布说明；把本计划状态表归档。

## 9. 风险登记与对策

| 风险 | 表现 | 对策 |
| --- | --- | --- |
| gpui-rich 处于 pre 阶段，API 可能破坏性变更 | 升级后 ct-editor 编译失败或行为漂移 | 版本精确锁定；所有 gpui-rich 用法限于 ct-editor；转换测试覆盖 `Document` 往返，升级只改一层 |
| 自由富文本编辑器工作量被低估 | 字符格式能跑，表格与嵌入对象迟迟不能编辑 | M1 到 M3 先把数据与 headless 能力全部做完并锁死；M5 拆成 12 张独立任务卡，表格单列，任何一张卡不通过不放行 G5 |
| 7z AES 在纯 Rust 侧支持不足 | `.ctx` `.ctz` 读不出或写出后原版不认 | T1.5 先前置 spike，超过半天没有可用结论就进入决策门：先记录候选方案与许可证，再由 A1 拍板，不能一边猜一边写 |
| 历史 schema 与标记格式没有完整文档 | 老笔记能打开但字段丢失 | 从上游 `git log -p` 提兼容矩阵；L1 断言必须逐字段 |
| 没有 GTK 的 Pango 排版与打印 | 导出 PDF 与中文排版需要重做 | T3.4 独立 spike，先定字体与排版库再写导出 |
| 依赖 GPUI 的 Linux 后端限制 | 无显示环境或 Wayland 下行为不一致 | T0.3 的 spike 结论决定 CI 用 Xvfb 还是别的；截图回归固定渲染后端 |
| 许可证污染 | 误把非 GPL 兼容代码带进仓库或反过来 | C2 每次复核检查新增依赖的许可证；上游代码片段注明出处 |

## 10. 执行看板

初始状态全部为 TODO，A1 建卡后改成 READY，B 认领改 DOING，C 审核通过改 DONE。

| 里程碑 | 任务 | 状态 |
| --- | --- | --- |
| M0 | T0.1 workspace 骨架 | READY |
| M0 | T0.2 门禁脚本 | READY |
| M0 | T0.3 GPUI 栈 spike | READY |
| M0 | T0.4 Oracle 构建 | TODO（依赖 T0.1 环境） |
| M0 | T0.5 ct-testkit 雏形 | READY |
| M1 | T1.1 到 T1.7 | TODO |
| M2 | T2.1 到 T2.6 | TODO |
| M3 | T3.1 到 T3.6 | TODO |
| M4 | T4.1 到 T4.4 | TODO |
| M5 | T5.1 到 T5.12 | TODO |
| M6 | T6.1 到 T6.7 | TODO |

## 11. 第一批派发（本轮就可开工）

给 B1 的第一张卡是 T0.1 加 T0.2，给 B2 的第一张卡是 T0.3，给 B1 的第二张卡是 T0.5。三张卡互不依赖，可并行。T0.3 的结论直接影响后续 M4、M5 的排期，优先级最高，先出结果先复核。