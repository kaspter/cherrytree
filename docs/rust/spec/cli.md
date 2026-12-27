# `ct-cli` 命令行选项对齐规格（T3.6，v1.0，A 阶段冻结）

> 状态：**spec v1.0**（T3.6 A 阶段，2026-12-27）。本文件只冻结 CLI 命令/选项矩阵、分派语义、选项冲突与缺参数校验、退出码、stdout/stderr 约定、与既有 crate API 的组装边界；B 阶段按本文件在 `crates/ct-cli/**` 实现。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4），快照在 `out/oracle-src/src/ct/`；oracle 二进制绝对路径 `/home/user/Doubao/chats/38461984709403650/cherrytree/out/oracle-src/build/cherrytree`（实验输出仅 `/tmp/ct-t36-*`）。
> 共享契约：文档模型以 `core-model.md` v1.0 为准；富文本 IR 以 `richtext-markup.md` v1.0 为准；存储加载错误类型以 `ctb-schema.md`/`ctd-schema.md`/`crypt-container.md`/`multifile-schema.md` 为准；TXT 导出契约见 `txt-export.md` v1.0，HTML 导出契约见 `html-export.md` v1.0，查找契约见 `search.md` v1.0；已知差异处置见 `known-diffs.md`。

## 0. 范围、证据等级与边界

### 0.1 范围

- 输入：命令行参数（位置参数文档路径 + 上游选项）；输出：headless 导出产物（TXT/HTML）、版本/帮助文本、结构化错误。
- 覆盖：上游 `ct_app.cc` 全部注册选项的矩阵冻结、选项冲突与缺参数校验、退出码映射、stdout/stderr 约定、CLI 层如何组装 `ct-storage` 加载器与 `ct-export`/`ct-search`/`ct-import` 既有公开 API。
- 基线状态：本工作树基于 `reimpl @ 9cba52e4`，已含 T3.1（`ct-search`）、T3.2（TXT 导出）、T3.3（HTML 导出）合并代码；T3.4（PDF/打印）、T3.5（12 个导入器）**未合入**，本规格为其预留接口并标注依赖状态与不实现边界（§4.4、§8）。

### 0.2 不在本任务范围（边界）

- 不实现 GUI 窗口、第二实例通信、系统托盘、配置首选项读写、版本在线检查（上游 `on_activate`/systray 路径）；这些属于 T4.x/T6.x。
- 不实现 PDF/打印导出（T3.4）、导入器命令行入口（T3.5 在上游 CLI 本就无对应选项，见 §4.4）。
- 不把 `ct-search` 暴露为 CLI 子命令/选项（上游 CLI 无查找入口，见 §4.5）。
- 不读取/生成用户配置 `~/.config/cherrytree`；不访问上游安装目录、`out/` 源码树或仓库外资源路径。
- 不引入 `unsafe`；不改 `Cargo.toml`/`Cargo.lock`（`crates/ct-cli/Cargo.toml` 已预置 `clap`、`ct-core`、`ct-export`、`ct-format`、`ct-import`、`ct-search`、`ct-storage`、`thiserror`，dev `tempfile`）。

### 0.3 证据等级

| 标记 | 来源 |
| --- | --- |
| [S] | 上游 `out/oracle-src/src/ct/ct_app.cc`（`_add_main_option_entries`、`on_command_line`、`on_open`、`_on_handle_local_options`）、`ct_actions_export.cc`（`export_to_txt_auto/html_auto/pdf_auto`）、`ct_actions_find.cc`（确认 CLI 无查找入口）、`tests/tests_exports.cpp`、`tests/test_cli_node_duplicate.py`（退出码/stdout 实测断言） |
| [H] | 既有规格：`txt-export.md` §1.3/§7、`html-export.md` §1.5/§7、`search.md` §1.2/§5、`acceptance.md` L2、`REIMPLEMENTATION_PLAN.md` §10.4 T3.6、`core-model.md`、`canonical-dump.md`、`known-diffs.md` |
| [T] | 本工作树已合并 crate 公开 API：`ct-export`（`export_txt_dir`/`export_txt_document`/`export_html_dir`/`TxtExportOptions`/`HtmlExportOptions`/报告/错误类型）、`ct-storage`（`load_ctb`/`load_ctd`/`load_encrypted`/`load_multifile`）、`ct-search`、`ct-import`（骨架，T3.5 未合入）；fixtures 只读对照 `crates/ct-testkit/fixtures/` |
| [R] | 由规格推理或实现约定，尚无独立运行期证据；列入 §8 未决项，不得在 B/C 中当作上游定论 |
| [O] | 上游行为在当前沙箱/oracle 下未能直接复核，列入 §8，规格不写成定论 |

复现取证：

```bash
# 上游选项注册与命令行分派
sed -n '868,896p'  out/oracle-src/src/ct/ct_app.cc   # 选项表
sed -n '346,572p'  out/oracle-src/src/ct/ct_app.cc   # on_command_line 冲突校验/退出码
sed -n '574,613p'  out/oracle-src/src/ct/ct_app.cc   # on_open 导出路径
sed -n '913,927p'  out/oracle-src/src/ct/ct_app.cc   # --version 本地选项处理
sed -n '172,193p'  out/oracle-src/src/ct/ct_actions_export.cc
# 上游 CLI 退出码/stdout 实测断言
cat out/oracle-src/tests/test_cli_node_duplicate.py
# oracle 版本输出（stdout 单行，stderr 为 spdlog 调试/警告）
xvfb-run -a out/oracle-src/build/cherrytree --version 2>/dev/null   # → CherryTree 1.7.4，exit 0
```

## 1. 上游选项矩阵（冻结）

> 上游用 GIO `add_main_option_entry` 注册；短选项为单字符。`--help`/`-h` 由 GIO 框架自动提供（本任务用 clap derive 内置 `--help`/`-h` 对齐）。类型：BOOL=布尔开关，STRING=字符串参数，FILENAME=文件路径参数（GIO 下按路径参数处理）。

| 长选项 | 短选项 | 类型 | 上游处理位置 | 上游语义（v1 真值） | T3.6 v1 状态 |
| --- | --- | --- | --- | --- | --- |
| `--version` | `-V` | BOOL | `_on_handle_local_options`（ct_app.cc:920-923） | stdout 打印 `CherryTree <CT_VERSION>` 后退出，exit 0；实测 `CherryTree 1.7.4` | **实现** |
| `--node-id` | `-i` | STRING | `on_command_line`（ct_app.cc:350-385, 540-570） | 按正整数节点 ID 聚焦窗口内节点；与 `--node`、导出目录选项互斥；最多接受一个文档 | **部分实现**：解析 + 正整数校验 + 冲突规则生效；headless 无窗口可聚焦，聚焦动作本身不接线（§3.3、§4.3） |
| `--duplicate` | — | BOOL | `on_command_line`（ct_app.cc:387-485） | CLI 复制指定节点（可改名），保存回源文档；成功时 stdout 打印新节点 ID | **预留未实现**（§4.2） |
| `--name` | — | STRING | `on_command_line`（ct_app.cc:388-397） | 配合 `--duplicate` 指定新节点名；非空、不含 `\n`/`\r` | **预留未实现**（§4.2） |
| `--node` | `-n` | STRING | `on_command_line`（ct_app.cc:497）、`on_open`（ct_app.cc:630, 646-648） | 按节点名聚焦/打开后定位；与 `--node-id` 互斥 | **部分实现**：解析接受；导出路径上游本就忽略节点名（§3.3），headless 无聚焦动作 |
| `--anchor` | `-a` | STRING | `on_command_line`（ct_app.cc:498） | 定位到节点内锚点名；随 `--node`/`--node-id` 生效 | **部分实现**：解析接受；headless 无滚动定位动作 |
| `--export_to_html_dir` | `-x` | FILENAME | `on_open`（ct_app.cc:595-597）→ `export_to_html_auto` | 把每个文档自动导出为 HTML 到指定目录；目录模式/单文件模式由 `--export_single_file` 控制 | **实现** |
| `--export_to_txt_dir` | `-t` | FILENAME | `on_open`（ct_app.cc:592-594）→ `export_to_txt_auto` | 自动导出为纯文本到指定目录；目录模式/单文件模式由 `--export_single_file` 控制 | **实现** |
| `--export_to_pdf_dir` | `-p` | FILENAME | `on_open`（ct_app.cc:598-599）→ `export_to_pdf_auto` | 自动导出 PDF；**不接受** `--export_single_file`（`export_to_pdf_auto(dir, overwrite)` 无 single_file 形参，ct_actions_export.cc:172） | **预留未实现**（T3.4 未合入；§4.1） |
| `--export_overwrite` | `-w` | BOOL | `on_command_line`（ct_app.cc:502）→ 各 `*_auto(dir, overwrite, …)` | 目标导出目录已存在时先整体移除再重建；缺省 false（自动递增 `002/003…` 后缀） | **实现** |
| `--export_single_file` | `-s` | BOOL | `on_command_line`（ct_app.cc:503）→ `*_auto(..., single_file)` | 单文件模式；仅 HTML/TXT 消费，PDF 不消费 | **实现**（仅 TXT/HTML） |
| `--password` | `-P` | STRING | `on_command_line`（ct_app.cc:504）→ `file_open(…, _password)` | 打开加密容器 `.ctx`/`.ctz` 的口令；非加密格式被忽略 | **实现** |
| `--new_window` | `-N` | BOOL | `on_command_line`（ct_app.cc:505-509） | 第二实例请求新建窗口 | **预留未实现**（GUI/第二实例语义，§4.3） |
| `--secondary_session` | `-S` | BOOL | 选项注册（ct_app.cc:892） | 以独立 session 运行（应用 ID 加后缀），不与主实例共享 | **预留未实现**（GUI/会话语义，§4.3） |
| 位置参数 | — | FILENAME… | `on_command_line`（ct_app.cc:511-518）、`on_open`（ct_app.cc:616-654） | 零个或多个 CherryTree 文档路径；导出路径逐文件处理 | **实现** |
| `--help` | `-h` | BOOL | GIO 框架自动 | 打印选项帮助并退出 | **实现**（clap 内置；帮助文本覆盖 §1 矩阵） |

### 1.1 上游未注册、本任务不提供的选项

- **查找/替换**：上游 CLI **没有** `-f`/`--find`/`--replace` 等入口；查找是 `CtMainWin` 内 GUI 交互（`ct_actions_find.cc`、`ct_dialogs_find.cc`）。本任务不在 CLI 暴露 `ct-search`（§4.5）。
- **导入**：上游 CLI 无导入选项；`ct_actions_import.cc` 全部经对话框触发。
- 不提供 `--config`/`--systray`/`--lang`/`--style` 等上游未注册开关；出现未知选项按 §5.6 处理。

## 2. v1 命令分派模型

### 2.1 命令形态（v1 headless）

v1 不提供子命令；动作由选项组合决定（对齐上游 GIO 命令行模型）。`acceptance.md` L2 指定的 `cargo run -p ct-cli -- selftest` 为**内部自检 harness**（非上游选项、非公开用户命令），见 §6。

```text
ct-cli [全局选项] [--export_to_txt_dir <dir> | --export_to_html_dir <dir>]
        [--export_overwrite] [--export_single_file] [--password <pw>]
        [--node <name>] [--anchor <name>] [--node-id <id>]
        <document.ctb|.ctd|.ctx|.ctz|目录> [...]
ct-cli --version | -V
ct-cli --help    | -h
```

### 2.2 分派顺序（对齐上游 `on_command_line` → `on_open`）

1. **本地选项先行**：`--version` 命中 → 打印版本、exit 0；`--help` 由 clap 处理。
2. **选项冲突与参数校验**（§5 规则表，按上游顺序）。
3. **动作判定**：
   - 存在任一导出目录选项（`--export_to_txt_dir`/`--export_to_html_dir`/`--export_to_pdf_dir`）→ **导出动作**（headless，无 GUI 窗口）。
   - 否则 v1 无可执行动作：headless 构建无窗口可打开/聚焦；按 §5.7 报错。
4. **逐文档处理**：对每个位置参数路径执行 §3 的加载与导出；单文件失败不中断其余文件（对齐上游 `on_open` 逐文件 `try/catch` 继续的行为，ct_app.cc:586-608）。
5. **退出码汇总**：§5 矩阵。

### 2.3 文档格式探测与加载分派

格式识别规则对齐上游 `fs::get_doc_type_from_file_ext` / 目录判定，与 `txt-export.md` §1.3 一致：

| 源路径 | 加载器（`ct-storage` 既有公开 API） | 口令 |
| --- | --- | --- |
| 目录（非符号链接） | `ct_storage::multifile::load_multifile(path)` | 不使用 |
| `.ctb`（ASCII 大小写不敏感） | `ct_storage::ctb::load_ctb(path)` | 不使用 |
| `.ctd` | `ct_storage::ctd::load_ctd(path)` | 不使用 |
| `.ctx` | `ct_storage::crypt::load_encrypted(path, password)` | 必须 `Some` |
| `.ctz` | `ct_storage::crypt::load_encrypted(path, password)` | 必须 `Some` |
| 其他 / 非普通文件 / 不存在 | 不加载；按 §5.5 报错 | — |

- `.ctx`/`.ctz` 未给口令：crypt 加载器返回错误（`CryptError::PasswordRequired` 等），CLI 映射为 §5 退出码 1；不挂起、不弹对话框（`txt-export.md` §7 [O]：上游缺口令路径在沙箱内挂起，v1 不复现该行为）。
- 口令给了非加密文档：上游忽略；v1 同样忽略，不报错。
- 加载失败分类：路径不存在/IO 错误、解析/解密错误 → 运行期错误（exit 1）；格式不可识别 → 选项/格式错误（exit 2）。分类口径见 §5.5。

## 3. 导出动作组装

### 3.1 TXT 导出（复用 T3.2 公开入口）

- CLI 直接调用路径级入口（其内部完成格式探测/加载/口令）：

```rust
ct_export::export_txt_dir(
    source: &Path,
    out_dir: &Path,
    options: &TxtExportOptions,
    password: Option<&str>,
) -> Result<TxtExportReport, TxtExportError>
```

- 选项组装（`TxtExportOptions`，字段默认值对齐上游 headless 默认，`txt-export.md` §1.1）：

| CLI 选项 | `TxtExportOptions` 字段 | 缺省 |
| --- | --- | --- |
| （固定） | `include_node_name = true` | 上游默认 true |
| （固定） | `subfolders = false` | 上游默认 false（扁平目录） |
| （固定） | `exclude_node_id = false` | 上游默认 false |
| （固定） | `include_empty_parents = false` | 上游默认 false |
| `--export_single_file` | `single_file = true`；缺省 `false` | `false` |
| `--export_overwrite` | `overwrite = true`；缺省 `false` | `false` |

- 目录形态根目录名、文件名净化/去重/后缀冲突语义由 T3.2 规格 §2.2–2.5 冻结；CLI 不改写、不复算。
- `single_file == true` 时 `subfolders`/`exclude_node_id`/`include_empty_parents` 不参与布局（`txt-export.md` §1.1）。

### 3.2 HTML 导出（复用 T3.3 公开入口）

- CLI 先用 §2.3 加载器得到 `&ct_core::Document`，再调用 IR 级入口：

```rust
ct_export::export_html_dir(
    document: &Document,
    out_dir: impl AsRef<Path>,
    options: &HtmlExportOptions,
) -> Result<HtmlExportReport, HtmlExportError>
```

- 选项组装（`HtmlExportOptions`，`html-export.md` §1.2）：

| CLI 选项 | `HtmlExportOptions` 字段 | 缺省/说明 |
| --- | --- | --- |
| （固定） | `roots = None`（整树） | headless 自动路径上游恒为 `ALL_TREE`；`roots` 留给后续选子树导出 |
| （固定） | `include_subnodes = true` | 上游默认 |
| （固定） | `include_node_name = true` | 上游默认 |
| （固定） | `index_in_page = true` | 上游默认 |
| `--export_single_file` | `single_file = true`；缺省 `false` | 目录模式/单文件模式 |
| `--export_overwrite` | `overwrite = true`；缺省 `false` | 覆盖语义见 `html-export.md` §2.3 |
| 源文档 basename | `document_basename` | 取位置参数文件名（含扩展名）；空或含路径分隔符 → `HtmlExportError::InvalidOptions` |

- 资源清单、静态资源字节基线、单文件/目录模式差异由 T3.3 规格 §2/§3/§5 冻结；CLI 只消费 `HtmlExportReport.files/node_pages/images/embedded_files` 做自检与报告，不依赖 `html.rs` 内部私有函数。

### 3.3 `--node` / `--node-id` / `--anchor` 在导出路径的处理

- 上游导出路径 `file_open(canonicalPath, ""/*node*/, ""/*anchor*/, _password)`（ct_app.cc:590）：节点名/锚点在导出动作中被忽略。v1 对齐：导出动作接受并解析 `--node`/`--anchor`/`--node-id`，但不参与导出选树/定位；`roots` 恒为整树。
- `--node-id` 与任一导出目录选项组合：上游拒绝（ct_app.cc:363-368），v1 同样拒绝，exit 2（§5.4）。
- 非导出动作下的窗口聚焦（`queue_focus_node`）依赖 GUI 窗口树，v1 不接线；`--node`/`--anchor`/`--node-id` 的聚焦语义留待 T4.x GUI 集成（§4.3）。

### 3.4 多导出器与多文档

- 上游允许同一命令同时给 `--export_to_txt_dir` + `--export_to_html_dir` + `--export_to_pdf_dir`，逐导出器处理（ct_app.cc:592-600）。v1 允许 TXT + HTML 组合；PDF 预留。
- 每个文档 × 每个已选导出器独立调用对应入口；单个组合失败记录到错误清单，继续其余组合。
- 产物目录名/文件名规则由各导出器规格负责；CLI 不拼路径、不做文件消毒。

## 4. 预留接口与依赖状态边界

### 4.1 PDF 导出（T3.4，未合入）

- 选项 `--export_to_pdf_dir`/`-p` 已在上游注册；本基线 `ct-export` 无 `pdf*.rs`，`ct-cli` v1 **不定义、不解析**该选项；传入时按未知选项处理（§5.6）。
- 边界：不在 CLI 预留 PDF 错误分支；T3.4 合入后由 T3.6 后续补丁补选项与 `--export_single_file` 不消费规则（§1 矩阵）。

### 4.2 节点复制 CLI（`--duplicate` / `--name`）

- 上游该动作会修改源文档并保存回盘（`node_duplicate_cli` + `storage::save`），属于变更型写操作；计划 T3.6 验收矩阵不含此动作，且依赖节点树写操作与保存链路。
- v1 不定义 `--duplicate`/`--name` 选项；冲突规则（`--duplicate` requires `--node-id`、`--name` requires `--duplicate`、空名/换行校验、加密/不可识别格式/文档缺失报错）在 §5.2 冻结为上游真值，留待后续写操作任务接线。
- 上游复制动作 stdout 契约（成功仅打印新节点 ID 十进制 + `\n`，`[1-9][0-9]*\n`；失败仅 stderr `CherryTree: <message>`）在 §6.2 冻结备查。

### 4.3 GUI / 会话语义选项（`--new_window` / `--secondary_session` / 窗口聚焦）

- `--new_window`（第二实例新建窗口）、`--secondary_session`（独立应用 ID session）、`--node`/`--node-id`/`--anchor` 的窗口聚焦动作，均依赖 GIO 应用实例、窗口树与 GTK 主循环；headless 构建无对应对象。
- v1 仅解析 `--node`/`--anchor`/`--node-id` 供 §3.3 冲突校验；`--new_window`/`--secondary_session` 不定义。后续 T4.x 接入窗口时再补选项注册与实例通信。

### 4.4 导入器（T3.5，未合入审查中）

- 上游 CLI **无导入选项**；`ct-import` 是 T3.5 在 `agent/T3.5` 分支实现的库（`import_path(path, format: Option<ImportFormat>) -> Result<ImportResult, ImportError>`、`detect_format`、`ImportFormat`/`ImportResult`/`ImportError`/`ImportWarning`）。
- 本基线 `crates/ct-import/src/lib.rs` 为骨架；T3.5 未合入前，`ct-cli` v1 **不调用** `ct-import` 任何函数，不提供导入子命令/选项。`Cargo.toml` 中的 `ct-import` path 依赖保留（预置），B 阶段不得为编译通过而提前引用其未公开类型。
- 预留映射（仅供 T3.5 合入后设计，v1 不实现）：未来若增加导入入口，格式探测/错误口径以 T3.5 冻结规格为准；CLI 只做参数解析、调用与错误映射，不实现解析逻辑。

### 4.5 查找/替换（`ct-search`）

- 上游 CLI 无查找入口；`search.md` §1.2/§5 已把 GUI 选区/迭代/对话框排除在 v1 库边界外。
- v1 CLI 不暴露 `find_matches`/`count_matches`/`replace_all`；查找命令行入口留待 T5.11 GUI 编辑器接入后评估。`ct-search` 依赖在 `Cargo.toml` 中预置，B 阶段不引用。

## 5. 校验规则、冲突与退出码矩阵

### 5.1 退出码总表（冻结）

| 退出码 | 含义 | 上游证据 |
| --- | --- | --- |
| 0 | 成功：版本/帮助；导出动作处理完成（上游导出路径逐文件 `try/catch` 后正常退出，ct_app.cc:579-612） | ct_app.cc:609, 571 |
| 1 | 运行期动作失败：文档打不开/加载失败、节点未找到、保存失败 | ct_app.cc:439-440, 452-457, 563-568 |
| 2 | 选项/参数错误：冲突、缺参数、参数非法、不可识别/加密格式、文档缺失、未知选项 | ct_app.cc:351-368, 378-384, 391-427, 521 |
| 127 | 仅外部 wrapper（`scripts/oracle/cherrytree.sh`）在 oracle 二进制缺失时使用；`ct-cli` 自身不产生 127 | `scripts/oracle/cherrytree.sh` |

### 5.2 冲突与参数校验规则（按上游 `on_command_line` 顺序；“v1 强制”列说明本基线是否生效）

| # | 规则（上游真值，stderr 文案对齐原文） | 退出码 | v1 强制 |
| --- | --- | --- | --- |
| R1 | `--duplicate` 必须配 `--node-id`；否则 `--duplicate requires --node-id` | 2 | 否（§4.2 预留） |
| R2 | `--name` 必须配 `--duplicate`；否则 `--name requires --duplicate` | 2 | 否（§4.2 预留） |
| R3 | `--node-id` 与 `--node` 互斥；同时出现 `Use either --node or --node-id, not both` | 2 | **是** |
| R4 | `--node-id` 不能与任一导出目录选项组合；`--node-id cannot be combined with export options` | 2 | **是** |
| R5 | `--node-id` 最多接受一个文档；多个位置参数时 `--node-id accepts at most one CherryTree document` | 2 | **是**（非导出聚焦路径无文档数限制；v1 仅校验 R5） |
| R6 | `--node-id` 值必须为正整数；解析失败/`<= 0` 时 `--node-id requires a positive numeric node ID` | 2 | **是**（解析与校验） |
| R7 | `--name` 非空：`The new node name must not be empty`；含 `\n`/`\r`：`The new node name must not contain newlines` | 2 | 否（§4.2 预留） |
| R8 | 复制动作必须指定恰好一个文档：`Specify exactly one CherryTree document` | 2 | 否（§4.2 预留） |
| R9 | 加密文档不支持复制动作：`This CLI operation currently supports only unencrypted documents` | 2 | 否（§4.2 预留） |
| R10 | 格式不可识别/非普通文件：`Unsupported document format. Specify an unencrypted CherryTree document (.ctb, .ctd, or directory)` | 2 | 否（§4.2 预留；导出路径格式不可识别见 R12） |
| R11 | 文档不存在/路径非法：`Document not found or path is invalid` | 2 | 导出路径映射：不存在/IO 错误 → 1（§5.5，与上游复制路径差异，§8 D-1） |
| R12 | 导出目标格式不可识别：CLI 不探测出 `.ctb/.ctd/.ctx/.ctz/目录` 之一 | 2 | **是**（`UnsupportedFormat` 映射） |
| R13 | 复制动作打开文档失败：`Could not open the CherryTree document` | 1 | 否（§4.2 预留） |
| R14 | 复制动作源节点未找到：`Source node ID not found`；保存失败：`CherryTree: <error>`（保存失败备注“the open GUI may contain an unsaved duplicate”，上游文案） | 1 | 否（§4.2 预留） |
| R15 | 聚焦路径无已打开文档：`No CherryTree document is open for --node-id`；节点未找到：`CherryTree: Source node ID not found` | 1 | 否（GUI 预留） |
| R16 | 位置参数为空且无导出动作/版本/帮助：headless 无可执行动作 | 2 | **是**（§5.7） |

### 5.3 选项缺参数 / 类型错误

- clap 对缺值参数（STRING/FILENAME）报缺参数错误、对未知选项报未识别错误；退出码映射为 2，错误文本走 stderr（§6.1）。
- 上游 GIO 对类型错误同样拒绝；v1 不放宽为“忽略非法值继续执行”。

### 5.4 R3/R4/R5/R6 校验实现口径

- R3：同时出现 `--node-id` 与 `--node` → 2。
- R4：`--node-id` 出现且任一 `--export_to_txt_dir`/`--export_to_html_dir`（预留 `--export_to_pdf_dir`）出现 → 2。
- R5：`--node-id` 出现且位置参数 > 1 → 2。
- R6：`--node-id` 文本按十进制解析为 `i64`；含前导/尾随空白、非数字字符、`<= 0` 均判非法 → 2。解析得到的 `NodeId` 仅在后续聚焦动作使用；v1 导出动作不查节点是否存在（R15 预留）。

### 5.5 加载/导出失败分类（导出动作）

| 场景 | CLI 错误映射 | 退出码 |
| --- | --- | --- |
| 路径不存在 / 权限/IO 错误（加载源文档） | `Io` 类错误，stderr `CherryTree: cannot read <path>: <io-error>` | 1 |
| 解析/解密失败（ctd/ctb/crypt 加载器错误） | `Storage` 类错误，stderr `CherryTree: cannot load document: <message>` | 1 |
| 口令缺失/错误（`.ctx`/`.ctz`） | crypt 错误透传，stderr `CherryTree: wrong password or corrupt encrypted archive`（口令缺失对应 `password required for encrypted archive`） | 1 |
| 格式不可识别（扩展名/目录均不匹配 §2.3） | `UnsupportedFormat`，stderr `CherryTree: unsupported document format: <path>` | 2 |
| 导出落盘失败（目录创建/写文件/flush/rename） | 导出器 `Io`/`WriteFailed`/`InvalidOutputPath`，stderr `CherryTree: <message>` | 1 |
| 输出父级为已存在普通文件 | HTML `InvalidOutputPath`（`html-export.md` §1.6/KD-20）；TXT 同口径 | 1 |

- 单文件失败不中断其余文件；错误清单逐文件写 stderr。退出码：任一文件加载/导出失败 → 1；全部成功 → 0（与上游导出路径恒 0 的差异见 §8 D-1，待 A0 裁决）。

### 5.6 未知选项

- 上游 GIO 拒绝未注册选项；v1 经 clap 拒绝，exit 2，stderr 含未知选项名与帮助提示。
- 预留选项（§4.1/§4.2/§4.3/§4.4）在 v1 中按未知选项处理，不提供“即将支持”的静默放行。

### 5.7 无可执行动作

- 无位置参数、无导出目录选项、非 `--version`/`--help`：headless 构建无窗口可打开，stderr 打印 `CherryTree: no action specified (use --export_to_txt_dir, --export_to_html_dir, --version or --help)`，exit 2。
- [R] 上游无参数启动 GUI；v1 不启动 GUI，此为 headless 构建的收紧口径（§8 D-2）。

## 6. stdout / stderr / 报告约定

### 6.1 流约定（冻结）

| 场景 | stdout | stderr |
| --- | --- | --- |
| `--version` | `CherryTree <workspace version>\n`（上游 `CherryTree <CT_VERSION>`，实测 `1.7.4`；Rust 版本号取 workspace `version`，首次对齐以 A0 确认为准，§8 D-3） | 空（spdlog 调试/警告不进 v1 CLI） |
| `--help` | clap 生成的帮助文本（覆盖 §1 矩阵） | 空 |
| 导出成功（全部文件） | 空 | 空 |
| 导出部分/全部失败 | 空 | 逐文件 `CherryTree: <message>\n`；多文件失败逐行列出 |
| 选项冲突/参数错误 | 空 | 上游原文文案（§5.2 表）+ `\n` |
| 内部 `selftest` | 自检报告（§6.2） | 自检失败明细 |

- 不向上游 spdlog 调试日志看齐：v1 CLI 不输出 debug 级别日志；运行期错误一律 `CherryTree: <message>` 前缀（对齐上游 `command_line->printerr("CherryTree: …")` 文案风格）。
- 产物不含时间戳、绝对路径、随机数；导出器可复现性口径沿用 `txt-export.md` §5.4 / `html-export.md` §5.4。

### 6.2 备查：上游复制动作 stdout 契约（§4.2 预留）

- 成功：stdout 仅新节点 ID 十进制 + `\n`（正则 `[1-9][0-9]*\n`）；stderr 空。
- 失败：stdout 空；stderr `CherryTree: <error>\n`。
- 证据：`tests/test_cli_node_duplicate.py` 对 exit 0/1/2、stdout 形态、stderr 非空均有断言。

### 6.3 内部自检 harness（`selftest`）

- `cargo run -p ct-cli -- selftest`（`acceptance.md` L2）：`ct-cli` 内置子命令，非上游选项。
- 自检向量（离线、`tempfile` 临时目录、fixtures 只读）：
  1. `--version` exit 0，stdout 匹配 `^CherryTree \d+\.\d+\.\d+$`；
  2. `--help` exit 0，stdout 含 `--export_to_txt_dir`/`--export_to_html_dir`；
  3. TXT 目录模式 / 单文件模式导出 `test_документ.ctb`，报告文件清单与 `txt-export.md` §6.3 一致；
  4. HTML 目录模式 / 单文件模式导出 `test_документ.ctb`，报告文件清单/资源清单与 `html-export.md` §5.3 一致；
  5. `.ctx`/`.ctz` 口令 `7zr` 导出（TXT 单文件 + HTML 目录模式）；
  6. 冲突用例：`--node-id` + `--export_to_txt_dir` → 2；`--node-id` + `--node` → 2；`--node-id` 非法值 → 2；多文档 + `--node-id` → 2；未知选项 → 2；不可识别格式 → 2；
  7. 口令错误/缺失的加密容器 → exit 1，stderr 含口令错误文案；
  8. 同一输入两次导出报告 SHA-256 一致（可复现性）。
- oracle 对照为外部集成门（§7），不在离线 `selftest` 内；oracle 不可用时自检不阻塞 `--offline --locked` 构建。

## 7. Oracle 对照命令（B 实现后）

> 实验输出仅 `/tmp/ct-t36-*`；fixtures 只读。oracle 二进制路径可用 `CT_ORACLE_BIN` 覆盖。

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
# 门禁
cargo test -p ct-cli --offline --locked
cargo test --workspace --offline --locked
bash scripts/check.sh

# oracle 基线导出（TXT/HTML × 目录/单文件）
bash scripts/oracle/cherrytree.sh --export_to_txt_dir  /tmp/ct-t36-oracle/txt-dir  crates/ct-testkit/fixtures/test_документ.ctb
bash scripts/oracle/cherrytree.sh --export_to_txt_dir  /tmp/ct-t36-oracle/txt-single --export_single_file crates/ct-testkit/fixtures/test_документ.ctb
bash scripts/oracle/cherrytree.sh --export_to_html_dir /tmp/ct-t36-oracle/html-dir  crates/ct-testkit/fixtures/test_документ.ctb
bash scripts/oracle/cherrytree.sh --export_to_html_dir /tmp/ct-t36-oracle/html-single --export_single_file crates/ct-testkit/fixtures/test_документ.ctb
bash scripts/oracle/cherrytree.sh --export_to_txt_dir  /tmp/ct-t36-oracle/txt-ctx --export_single_file --password 7zr crates/ct-testkit/fixtures/test_документ.ctx

# Rust CLI 对照（同 fixtures、同选项，产物落 /tmp/ct-t36-rust-*）
cargo run -p ct-cli -- --export_to_txt_dir  /tmp/ct-t36-rust/txt-dir  crates/ct-testkit/fixtures/test_документ.ctb
cargo run -p ct-cli -- --export_to_txt_dir  /tmp/ct-t36-rust/txt-single --export_single_file crates/ct-testkit/fixtures/test_документ.ctb
cargo run -p ct-cli -- --export_to_html_dir /tmp/ct-t36-rust/html-dir  crates/ct-testkit/fixtures/test_документ.ctb
cargo run -p ct-cli -- --export_to_html_dir /tmp/ct-t36-rust/html-single --export_single_file crates/ct-testkit/fixtures/test_документ.ctb
```

- 比对口径沿用各导出规格：清单层（rel_path 集合）→ 字节层（静态资源/内嵌 blob SHA-256）→ 文本层（HTML 按 `html-export.md` §5.2 归一化；TXT 字节一致目标）。
- 退出码对照：成功导出 exit 0；冲突/非法参数 exit 2；加载/解密失败 exit 1（v1 口径，§8 D-1）。

## 8. 已知差异、未决项与决策点

### 8.1 待 A0/AH 裁决

| 编号 | 条目 | 上游真值 | v1 冻结口径 | 处置建议 |
| --- | --- | --- | --- | --- |
| D-1 | 导出路径单文件失败的退出码 | `on_open` 逐文件 `try/catch` 记录日志后继续，`on_command_line` 最终 return 0（ct_app.cc:586-608, 571） | 任一文件失败 → exit 1；全部成功 → 0 | 提交 M3 Gate 复核；若必须与上游恒 0 对齐，B 改为 stderr 告警 + exit 0，失败可见性靠 stderr 报告 |
| D-2 | 无参数启动 | 打开 GUI（可重载最近文档） | headless 无可执行动作 → exit 2（R16） | 接受；GUI 行为属 T4.x |
| D-3 | 版本号取值 | `CtConst::CT_VERSION`（构建期 `PACKAGE_VERSION`，实测 `1.7.4`） | workspace `version`（当前 `0.1.0`） | A0 确认版本展示策略：是否在 CLI 固定展示上游基线版本号；未确认前 v1 打印 workspace 版本 |

### 8.2 [O] 待复核项

1. 加密容器缺口令打开时上游 CLI 的退出码与 stderr 文案（沙箱内挂起，未取得稳定证据；`txt-export.md` §7 同项）。v1 不挂起、不弹对话框，口令缺失/错误走 crypt 错误映射（§5.5）。**B 阶段复核（2026-12-27）**：本沙箱内 TXT 单文件模式 oracle 进程同样挂起（`timeout 60` → 124），缺失源/口令失败路径的 oracle 退出码不稳定；成功导出路径（TXT/HTML 目录、HTML 单文件、ctz 目录）清单与静态资源已与 Rust 侧逐字节对齐，详见 `reports/T3.6.md`。
2. 上游 GIO 对未知选项/缺参数的具体退出码（GIO 框架行为，未在 `ct_app.cc` 内显式返回）；v1 以 clap 行为 + exit 2 对齐“拒绝非法命令行”的总口径。
3. `--node`/`--anchor` 在导出路径被忽略的行为，已由源码 ct_app.cc:590 证实；headless 下无 GUI 聚焦可测，聚焦语义留 T4.x 复核。

### 8.3 禁止事项（B/C 边界）

- 不改 `crates/ct-core/**`、`crates/ct-format/**`、`crates/ct-storage/**`、`crates/ct-export/**`、`crates/ct-search/**`、`crates/ct-import/**`、`crates/ct-testkit/**`、fixtures、`scripts/**`、`status.json`、`known-diffs.md`；不改 `Cargo.toml`/`Cargo.lock`。
- 不引入 `unsafe`、`#[no_mangle]`、新三方依赖；不调用 `std::process`/`std::net`/`std::time`（`ct-core` 守卫口径外，CLI 亦不 Spawn 子进程）。
- 不把 GUI 控件/对话框逻辑翻译到 Rust；不读取上游安装目录/`out/`/仓库外资源。
- 不为编译通过而引用 T3.4/T3.5/T3.5 之后未合入的类型或函数。

## 9. 对 B 实现与 C 审查的要点

- **B**：
  - 模块布局建议：`crates/ct-cli/src/args.rs`（clap 选项结构/解析）、`error.rs`（CLI 错误类型与退出码映射）、`dispatch.rs`（格式探测/加载/导出分派）、`main.rs`（`main` 入口 + `selftest` 子命令分发）；`main.rs` 保留 `#![forbid(unsafe_code)]`。
  - 先实现 §3.1/§3.2 导出组装与 §5.4 冲突校验，再补 `selftest` 向量；错误类型用 `thiserror` 派生，满足 `Send + Sync + 'static`，不 `panic!`/`unwrap`/`expect`（单测除外）。
  - 测试：离线单测覆盖 §6.3 自检向量；oracle 对照作为外部集成门，oracle 不可用时跳过。
- **C1（正确性）**：
  - 逐条核对 §1 矩阵选项名/短选项/类型/默认值；§5.2 R3/R4/R5/R6/R12/R16 校验与退出码；§5.5 失败分类与 stderr 前缀；版本/帮助 stdout 形态。
  - 核对导出选项组装与 T3.2/T3.3 规格字段一致；HTML `document_basename` 取自源路径；口令仅作用于 `.ctx`/`.ctz`。
- **C2（独立复核）**：
  - 核对无 `unsafe`/`no_mangle`/新依赖/子进程；未越界修改其他 crate；未引用 T3.4/T3.5 未合入 API；预留选项未被静默放行；§8 差异已如实登记，未在代码中静默放宽口径。
