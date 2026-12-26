# T3.5 导入器规格（12 种外部笔记格式 → `ct-core` Document）v1.0

> 状态：**frozen**（T3.5 A 阶段，2026-12-27，分支 `agent/T3.5` @ `80472769` 基线）。写域：`crates/ct-import/**`、`docs/rust/spec/importers.md`、`docs/rust/plan/tasks/T3.5.md`、`docs/rust/plan/handoff/T3.5-A.md`。本规格冻结公开 API、错误、编码、安全边界与逐格式规则；B 实现与 C 独立审查均以此为准。
> 上游基线：`out/oracle-src`（master 1.7.4 时代源码，证据 `[S]`）。本任务**不实现 GUI 对话框、不实现自动猜测编码、不做图片二进制解码与嵌入**；相关降级与已知差异见 §9。

## 0. 证据等级与复现命令

| 标记 | 含义 |
| --- | --- |
| [H] | 计划/规格证据：`docs/rust/REIMPLEMENTATION_PLAN.md` §10.4 T3.5、§11 L2、§12 测试策略 |
| [S] | 上游源码证据：`out/oracle-src/src/ct/ct_imports.{cc,h}`、`ct_parser.{cc,h}`、`ct_parser_html.cc`、`ct_parser_md.cc`、`ct_parser_text.cc`、`ct_actions_import.cc`、`ct_const.h`、`ct_misc_utils.cc`、`ct_config.h` |
| [T] | fixtures 实测：`crates/ct-testkit/fixtures/`（只读，禁止复制/修改） |
| [R] | 规格/任务推理，尚未有独立运行期证据 |
| [O] | 原版 CLI 实测：**本任务无此证据**——上游导入只在 GUI（`ct_actions_import.cc`），`ct_app.cc` 无任何 import 选项 [S]；离线环境无 GUI 与 oracle CLI 导入路径，所有行为以 `[S]` 源码 + `[T]` fixtures 为准。

上游证据定位（仓库根 `out/oracle-src/`）：

```bash
# 12 个 importer 类、CtImportedNode 结构、traverse_dir 目录遍历与同名合并
sed -n '1,665p' src/ct/ct_imports.cc
sed -n '40,260p' src/ct/ct_imports.h
# 目录导入编排、dummy_root 处理、broken link 解析、节点元数据落库
sed -n '180,494p' src/ct/ct_actions_import.cc
# HTML/RedNotebook/NoteCase SAX 解析、样式/表格/图片规则
sed -n '30,964p' src/ct/ct_parser_html.cc
# Markdown token schema（§4.1 richtext-markup.md 已归档）
sed -n '36,197p' src/ct/ct_parser_md.cc
# Mempad / IndentedList / Treepad / Zim / Leo 解析器
sed -n '445,898p' src/ct/ct_parser.cc
# 上游单测：Tomboy 空 tag、纯文本编码、HTML 图片协议/穿越阻断、HTML 空白折叠
sed -n '1,202p' tests/tests_imports.cpp
```

## 1. 上游模型概览（Rust 侧映射依据）

### 1.1 上游编排链 [S]

1. GUI 菜单按用户选择的 importer 直接构造对应类（`ct_actions_import.cc:181–347`）；**上游不存在内容自动嗅探**——文件过滤器只给扩展名/MIME 提示，importer 由菜单项固定。
2. 单文件：`importer->import_file(path)` 返回 `std::unique_ptr<CtImportedNode>`；目录：`CtImports::traverse_dir(dir, importer)` 递归遍历，每个条目调 `import_file`，非匹配返回 `nullptr`（`ct_imports.cc:173–243`）。
3. `CtImportedNode`（`ct_imports.h:43–65`）：`node_name`、`node_syntax`（默认 `RICH_TEXT_ID = "custom-colors"`）、`xml_content`（xmlpp Document，`<root><slot><rich_text …>` 槽序列）、`content_broken_links`（内部链接名 → 槽元素）、`children`。
4. `_create_imported_nodes`（`ct_actions_import.cc:397–494`）：先按序分配 node_id（max+1 递增），把 broken link 的 `link` 属性改写为 `node <id>`（仅当同名节点存在）；再构造 `CtNodeData`：`name`/`syntax` 来自 imported node，`tsCreation = tsLastSave = time(nullptr)`，`sequence = -1`，其余位域/标签/图标默认。`dummy_root=true` 时跳过顶层包装节点，其子节点直接挂到用户选择的父节点下。

### 1.2 Rust 侧简化口径 [R]

- 上游在 xmlpp Document 上构造中间 XML 再喂给存储层；Rust 侧 **直接构造 `ct_core::NodeContent`（Block/TextSpan/SpanStyle/AnchoredObject）**，不经过 XML 中间表示。`ct-format`（T1.4）的 `parse_node_markup` 不参与导入路径。
- 上游 GUI 导入到"现有文档"时才有 broken link 解析语境；本任务产出独立 `Document`，内部链接在文档装配完成后按节点名 → `NodeId` 回填（§4.5）。
- 本任务不挂载到现有树、不调用存储层；产物是一棵游离的 `Document`，挂载/挂接由后续 T6.x 负责。

## 2. 冻结公开 API（`crates/ct-import`）

### 2.1 模块结构 [R]

```
crates/ct-import/
├── Cargo.toml            # 已预置，A/B 阶段禁止修改（见 §8.2）
└── src/
    ├── lib.rs            # #![forbid(unsafe_code)]，模块导出、ImportFormat、分发入口
    ├── error.rs         # ImportError / ImportWarning
    ├── common.rs        # 公共构造器、样式栈、链接回填、冻结常量、路径/安全辅助
    ├── html.rs          # Html2Xml 核心（HTML/KeepNote/RedNotebook/NoteCase 共用）
    ├── text.rs          # 纯文本
    ├── markdown.rs      # Markdown
    ├── tomboy.rs        # Tomboy/Gnote XML
    ├── zim.rs           # Zim wiki 目录
    ├── keepnote.rs      # KeepNote 目录
    ├── mempad.rs        # Mempad 二进制
    ├── indented_list.rs # IndentedList 缩进树
    ├── treepad.rs       # Treepad .hjt
    ├── leo.rs           # Leo .leo XML
    ├── rednotebook.rs   # RedNotebook HTML 切片
    └── notecase.rs      # NoteCase HTML 切片
```

### 2.2 `ImportFormat`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportFormat {
    Html,
    PlainText,
    Markdown,
    Tomboy,
    Zim,
    KeepNote,
    Mempad,
    IndentedList,
    Treepad,
    Leo,
    RedNotebook,
    NoteCase,
    /// 仅按扩展名尽力识别；无法判定时返回 `UnsupportedFormat`。
    Auto,
}
```

`Auto` 扩展名映射（与上游文件过滤器对齐 [S]）：

| 扩展名 | 解析为 |
| --- | --- |
| `.html` / `.htm` | `Html` |
| `.md` | `Markdown` |
| `.lst` | `Mempad` |
| `.hjt` | `Treepad` |
| `.leo` | `Leo` |
| `.note` | `Tomboy` |
| `.txt` | `PlainText` |
| 其余（含 `.xml`、无扩展名、目录） | `UnsupportedFormat` |

`Zim`/`KeepNote`/`RedNotebook`/`NoteCase` 无法由扩展名区分（HTML/目录），`Auto` 不兜底，必须显式传入。

### 2.3 分发入口与分函数

```rust
/// 统一入口：`format = None` 等价 `ImportFormat::Auto`。
/// 目录型格式（Zim/KeepNote）接受目录；单文件型接受普通文件。
pub fn import_path(path: &Path, format: Option<ImportFormat>) -> Result<ImportResult, ImportError>

// 12 个显式分函数，签名固定：
pub fn import_html(path: &Path) -> Result<ImportResult, ImportError>
pub fn import_plain_text(path: &Path) -> Result<ImportResult, ImportError>
pub fn import_markdown(path: &Path) -> Result<ImportResult, ImportError>
pub fn import_tomboy(path: &Path) -> Result<ImportResult, ImportError>
pub fn import_zim(path: &Path) -> Result<ImportResult, ImportError>
pub fn import_keepnote(path: &Path) -> Result<ImportResult, ImportError>
pub fn import_mempad(path: &Path) -> Result<ImportResult, ImportError>
pub fn import_indented_list(path: &Path) -> Result<ImportResult, ImportError>
pub fn import_treepad(path: &Path) -> Result<ImportResult, ImportError>
pub fn import_leo(path: &Path) -> Result<ImportResult, ImportError>
pub fn import_rednotebook(path: &Path) -> Result<ImportResult, ImportError>
pub fn import_notecase(path: &Path) -> Result<ImportResult, ImportError>
```

分发规则：`ImportFormat::Auto` 走 §2.2 扩展名映射；显式格式跳过扩展名嗅探，直接进对应解析器（上游行为：菜单已选定 importer 后不再判扩展名）[S]。目录型 importer 收到普通文件、单文件型收到目录时返回 `UnsupportedFormat`。

### 2.4 `ImportResult`

```rust
pub struct ImportResult {
    /// 装配完成的游离文档：`storage_kind = None`，根节点为 `NodeId::ROOT`。
    pub document: Document,
    /// 实际使用的格式（`Auto` 解析后的结果）。
    pub format: ImportFormat,
    /// 原始输入路径（文件或目录，规范化前的入参原样保留）。
    pub source: PathBuf,
    /// 真实节点数量（不含隐式根；不含被跳过的虚拟包装根）。
    pub node_count: usize,
    /// 非致命告警：跳过的资源、未识别标记、降级项等，不上抛错误。
    pub warnings: Vec<ImportWarning>,
}

pub struct ImportWarning {
    pub kind: &'static str,   // 如 "image_dropped" / "unknown_tag" / "decode_replaced"
    pub message: String,
    pub node: Option<String>, // 告警所属节点名
}
```

### 2.5 `ImportError`（`thiserror`，`Send + Sync + 'static`，绝不 panic）

```rust
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// IO 失败（不存在、不可读、是目录/文件类型不符、权限）。
    #[error("cannot read {path}: {source}")]
    Io { #[source] source: std::io::Error, path: PathBuf },
    /// 无法识别/不支持的格式或扩展名（Auto 判定失败、类型不符）。
    #[error("unsupported format for {path}: {reason}")]
    UnsupportedFormat { path: PathBuf, reason: String },
    /// 结构非法：XML 不良构、二进制结构残缺、正则切分后对不齐、缺少必需节点。
    #[error("invalid data in {path}: {reason}")]
    InvalidData { path: PathBuf, reason: String },
    /// 编码解码失败（v1 仅接受 UTF-8；见 §4.1）。
    #[error("encoding error in {path}: {reason}")]
    Decode { path: PathBuf, reason: String },
}
```

约束 [R]：
- 所有解析器对畸形输入返回 `InvalidData`/`Decode`，禁止 `unwrap`/`expect`/索引越界/整数 panic；XML 解析错误由 `quick-xml` 错误包装为 `InvalidData`。
- 错误不包含用户输入内容原文之外的敏感信息；`reason` 为简短英文。
- `ImportError:Io` 包装 `std::io::Error`，天然满足 `Send + Sync + 'static`。

### 2.6 节点元数据默认值 [S][R]

每个导入节点在 `Document::create_node` 时使用：

| 字段 | 值 | 依据 |
| --- | --- | --- |
| `data.name` | 各 importer 规则见 §6 | `ct_actions_import.cc:431` |
| `data.syntax` | 富文本 importer：`RICH_TEXT_SYNTAX = "custom-colors"`；纯文本 importer（PlainText/Mempad/IndentedList/Treepad/Leo）：`PLAIN_TEXT_SYNTAX = "plain-text"` | `ct_imports.cc:459–460`；`ct_imports.h:62` |
| `data.tags` | `""` | 上游导入不写标签 |
| `data.is_readonly` / `custom_icon_id` / `is_bold` / `is_italic` / `is_underline` / ` is_strikethrough` / `exclude_*` | `false` / `0` / `false` | 上游默认位域 |
| `data.foreground_rgb24` | `None` | 上游导入不预置前景色 |
| `data.ts_creation` / `ts_last_save` | `0`（见 §9 KD-IM-02） | 上游 `time(nullptr)`；v1 取 0 保证可复现 |
| `shared_master_id` | `None` | 导入不产生共享节点 |

### 2.7 冻结常量（上游 `CtConfig` 默认值，v1 无配置对象，直接固化）[S]

定义在 `common.rs`：

| 常量 | 值 | 来源 |
| --- | --- | --- |
| `CHARS_LISTBUL: [&str; 6]` | `["•", "◇", "▪", "-", "→", "⇒"]` | `ct_const.h:92` `CHARS_LISTBUL_DEFAULT` |
| `CHARS_TODO: [&str; 3]` | `["☐", "☑", "☒"]` | `ct_const.h:94` `CHARS_TODO_DEFAULT` |
| `HRULE: &str` | `"~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~"`（33 个 `~`） | `ct_const.h:73` `HORIZONTAL_RULE_DEFAULT` |
| `CODEBOX_WIDTH` / `CODEBOX_HEIGHT` | `500` / `100`，`width_in_pixels = true`，`highlight_brackets = false`，`show_line_numbers = false` | `ct_config.h:196–198` |
| `TABLE_COL_WIDTH` | `60` | `ct_config.h:209` |
| `TABLE_CELLS_GO_LIGHT` | `25`（单元格总数 > 25 为 light 表） | `ct_const.h:283`；`ct_config.h:210` |
| `COLOR_HIGHLIGHT` | `"#bbbbbbbb0000"`（12-hex，Tomboy `<highlight>`） | `ct_const.h:102` |

## 3. 输入布局与树映射公共规则

### 3.1 目录遍历（Zim/KeepNote，上游 `traverse_dir`）[S]

1. 递归 `read_dir`；上游 `Glib::Dir` 不跳过隐藏文件，Rust 侧同样不按名字过滤（由各 importer 自行按扩展名/文件名排除）。
2. 目录条目 → 无内容节点；文件条目 → importer `import_file` 返回 `Some` 才成为节点；返回 `None`（扩展名不匹配）被跳过。
3. 空目录（无任何有效子节点）不产生节点。
4. 同名合并（对齐上游 `join_subdir_subnote` / `join_parent_dir_subnote`，`ct_imports.cc:196–242`）：
   - 子节点中"有内容、无子节点"与"无内容"同名者，交换子节点并删除空壳；
   - 父节点本身无内容且存在同名子节点，把内容复制到父节点并删除该子节点。
5. 排序：上游 `Glib::Dir` 顺序不保证；v1 对条目按文件名字典序排序以保证可复现 [R]（与上游顺序差异记入 §9 KD-IM-06）。

### 3.2 虚拟包装根处理 [S]

上游 `_create_imported_nodes`：`dummy_root=true` 跳过顶层包装；`dummy_root=false` 但顶层有内容则保留。Rust 侧冻结：

- Mempad / IndentedList / Treepad：上游虚拟根名为 `"Root"`（`ct_imports.cc:547–553`），**不落入 `Document`**，其子节点直接挂到 `NodeId::ROOT`。
- Leo：虚拟根 `"Leo Root"`（`ct_imports.cc:603–609`），不落入 `Document`。
- RedNotebook：虚拟根 `"RedNotebook Root"`（`ct_imports.cc:625–634`），不落入 `Document`。
- NoteCase：虚拟根 `"NoteCase Root"`（同上），不落入 `Document`。
- Zim/KeepNote：顶层目录节点以目录名作为节点名保留（上游 `traverse_dir` 根节点，`ct_imports.cc:175`）。
- HTML/PlainText/Markdown/Tomboy：单节点，直接挂根。

### 3.3 节点命名规则汇总

| 格式 | 节点名来源 |
| --- | --- |
| HTML | 文件主干名（`file.stem()`）[S] |
| PlainText | 文件主干名（`file.stem()`）[S] |
| Markdown | 文件主干名（`file.stem()`）[S] |
| Tomboy | `<title>` 文本；缺省 `"???"` [S] |
| Zim | 文件主干名；目录节点为目录名 [S] |
| KeepNote | `page.html` 的父目录主干名（**忽略 `node.xml` 内的 title**）[S] |
| Mempad | 页面记录中的名字 [S] |
| IndentedList | 行文本（去缩进后）[S] |
| Treepad | 节点名行（超长名合并后续行）[S] |
| Leo | `<vh>` 文本；缺省空串 [S] |
| RedNotebook | `<h1>` 文本；缺省 `"?"` [S] |
| NoteCase | DT 捕获组文本 [S] |

## 4. 编码、富文本与安全规则

### 4.1 编码处理（v1 冻结口径）[S][R]

- 所有输入先按字节读取；v1 **仅接受 UTF-8**：剥离 UTF-8 BOM（`EF BB BF`）后 `std::str::from_utf8` 严格解码；非法 UTF-8 → `ImportError::Decode`。
- v1 **不做**：UTF-16/UTF-32 BOM 解码、Windows-1252/其他字符集转码、uchardet 嗅探、替换字符回退。上游 `CtPlainTextImport::set_encoding` + `file_any_encoding_to_utf8` 路径（`ct_imports.cc:449–462`）在 v1 没有对应 API（无 `encoding_rs` crate 锁定，见 §8.2）。
- 上游纯文本 importer 还会按 MIME `text/*` 过滤；Rust 侧不做 MIME 嗅探，显式 PlainText 直接解码（扩展名校验仅在 `Auto` 路径）。
- 解码成功后所有节点文本统一为 Rust `String`（Unicode 标量）；后续富文本转换不再触碰字节。

### 4.2 富文本 → `ct-core` 映射公共规则

上游富文本槽序列在 Rust 侧投影为 `Vec<Block>` + `Vec<AnchoredObject>`（`NodeContent`）：

1. **断块**：换行（`\n`）结束当前 `Block`；行内连续样式片段组成 `TextSpan`。与 T1.4 读侧一致：换行 inclusive 保留在片段末尾 [H]。
2. **样式 → `SpanStyle`**：

| 上游 storage 属性 | `SpanStyle` 字段 | 取值 |
| --- | --- | --- |
| `weight="heavy"` | `weight: Some(Heavy)` | `ct_const.h:163` |
| `style="italic"` | `italic: true` | 同上 |
| `underline="single"` | `underline: true` | 同上 |
| `strikethrough="true"` | `strikethrough: true` | 同上 |
| `scale="h1".."h6"` | `scale: Some(H1..H6)` | `TextScale::parse` |
| `scale="small"` | `scale: Some(Small)` | 同上 |
| `scale="sup"` / `"sub"` | `scale: Some(Sup)` / `Some(Sub)` | 同上 |
| `family="monospace"` | `family: Some(Monospace)` | 同上 |
| `foreground` / `background` | 原样字符串（不解析不归一） | 与 T1.4 §3.3 口径一致 |
| `link` | `link: Option<String>` 原样串 | 链接回填见 §4.5 |
| `indent` | `indent: Option<u32>` | 上游导入路径一般不产生 indent |
| `invisible` | `invisible: bool` | 导入路径不产生 |

3. **未识别 HTML 标签**（`script`/`title`/`head`/`html`，`ct_const.h:679`）：整棵子树丢弃（上游 `_parsing_valid_tag = false`，`ct_parser_html.cc:255–258`）。
4. **空白折叠**（HTML 路径，对齐上游 `HtmlWhitespaceCollapsing` 用例）：非 `<pre>`/非 `white-space: pre` 上下文中，连续普通空白（空格/`\n`/`\r`/`\t`/`\f`/`\v`）折叠为单个空格；块首不补空格；**`&nbsp;` 不参与折叠**：实体解码为 U+00A0 后写回时替换为普通空格（`ct_parser_html.cc:893`），但 NBSP 位置保留其数量（`A&nbsp;&nbsp;B` → `A  B`）；表格单元格内普通空白同样折叠、NBSP 保留（`ct_parser_html.cc:808`）。`<pre>` 与 `white-space: pre/pre-wrap/break-spaces` 保留全部空白原样 [S]。
5. **实体**：HTML 文本中的 `&amp; &lt; &gt; &quot; &nbsp;` 等由解析器解码为对应字符；未知实体保留原文并记 warning（v1 不引 HTML 实体库）[R]。
6. **段落终止**：`p`/`div`/`blockquote`/`h1..h6`/`li` 闭合后补换行；`br` 补换行（对齐上游 endtag 规则，`ct_parser_html.cc:432–488`）。

### 4.3 列表与待办 [S]

- 无序列表项：`CHARS_LISTBUL[level] + " " + 文本`；`level` 越界钳到最后一项；`ul` 闭合 level 回退。
- 有序列表：上游 MD/Zim token schema 未接入 `add_ordered_list`（`add_ordered_list` builder 存在但无 importer 调用）；v1 对齐：`1. Item` 形式按普通文本保留序号，不生成有序列表项。
- 待办项（Zim `[*][x][>][ ]`）：`CHARS_TODO[state] + " " + 文本`；状态映射：`ticked=0, marked=1, marked=2, unchecked=2`（上游 `checkbox_state` 枚举，`ct_parser.cc:95–99`）。
- 缩进：上游 `add_list` 在标记前补 `level` 个 `\t`；v1 对齐。

### 4.4 代码框 / 表格 / 水平线 / 图片

| 锚点 | v1 处置 | 上游行为 |
| --- | --- | --- |
| Markdown 围栏代码块（` ``` ` / `~~~`） | `AnchoredObject::CodeBox`（text=代码正文，syntax=语言，其余用 §2.7 常量；`char_offset` 取当前节点拼接文本长度，`justification` 取默认，由 common.rs 装配器计算） | `add_codebox(lang, text)` [S] |
| 水平线 `***\n`（MD） / `hr`（HTML） | 普通文本行：`HRULE` + 换行（`add_hrule`） | `ct_parser.cc:175–179` [S] |
| HTML 表格 / MD 表格 | **降级为纯文本行**：每行单元格以 `" | "` 连接，行尾换行；不生成 `AnchoredObject::Table`（见 §9 KD-IM-03） | 上游生成 heavy/light 表 [S] |
| HTML 单格表（1×1） | 同上降级为文本（上游转 codebox，v1 不做） | `ct_parser_html.cc:481–482` [S] |
| 图片（HTML `img`/`v:imagedata`、MD `![alt](uri)`、Zim `{{uri}}`） | **丢弃图片 widget**；MD 图片的 alt 文本保留为纯文本；不嵌入 blob（见 §9 KD-IM-01） | 上游 data-URI base64 / http 下载 / 本地磁盘解码为 PNG [S] |
| 本地图片路径安全校验 | 即使 v1 不解码，仍复用上游守卫规则（见 §4.6）；不通过则不读盘、记 warning | `ct_parser_html.cc:726–748` [S] |

### 4.5 链接规则与内部链接回填 [S][R]

1. **URL 规范化**（对齐上游 `get_internal_link_from_http_url`，`ct_misc_utils.cc:1317–1322`）：
   - 以 `http://` / `https://` / `ftp://` / `www.` 开头 → `webs <url>`；
   - 以 `file://` 开头 → v1 保留 `file <base64>`（标准 base64，复用 `base64` 已锁定依赖）；
   - 其余 → `webs http://<url>`。
2. **内部链接**：MD `[[name]]`、Tomboy `link:internal`、MD `[text](内部名)` 等指向本导入树内节点的目标，装配完成后做回填：
   - 构建 `节点名 → NodeId` 映射（同名取首个；上游 `std::map` 按名唯一，`ct_actions_import.cc:416–419`）；
   - 命中：span `link` 写 `"node <id>"`；
   - 未命中：链接降级为纯文本（`link: None`），记 warning `unresolved_internal_link`。
3. 链接文本本身不变；`link` 属性仅作用于对应 span。
4. v1 不产生 `fold` 链接；`LinkTarget` 结构化解析复用 `ct-format`（T1.4）如需回填比对。

### 4.6 路径与安全规则 [S]

- 导入器**只读**输入：不在输入目录写任何文件、不创建临时文件落盘到输入目录；测试需要临时目录用 `tempfile`（dev 依赖已锁定）。
- 本地图片/相对路径守卫（对齐上游 `ct_parser_html.cc:733–738`）：含 `':'`、含 `".."`、或以 `/`、`\`、`~` 开头 → 拒绝读盘。
- 目录遍历时不跟随符号链接（上游清理逻辑排除 symlink，`ct_filesystem.cc:484`；v1 读目录跳过 symlink 条目并记 warning）[R]。
- 不做网络访问（v1 无 reqwest 等依赖；http 图片/链接不下载）。
- 资源大小上界：v1 预留保守上界（单文件 16 MiB；超出记 warning 并截断/拒绝，实现时在 `common.rs` 固化具体数值并在 handoff 说明）[R]。
- 禁止 `unsafe`（`#![forbid(unsafe_code)]` 由 `check.sh` 守卫）。

## 5. 测试向量与 fixtures 盘点（§7 详表）

- 现有 fixtures 覆盖 9 个格式；缺 Tomboy / IndentedList / Treepad，由规格内合成向量（单测内 `tempfile` 构造或内存输入）补齐，**不向 `ct-testkit/fixtures` 新增文件**。
- 测试位置：`crates/ct-import/tests/`（集成测试），每个格式一个文件；路径解析复用 `CARGO_MANIFEST_DIR/../ct-testkit/fixtures`（对齐 `ct-format/tests` 惯例）。
- 负向测试：文件不存在、非法 UTF-8、XML 不良构、二进制残缺、图片路径穿越/协议阻断（对齐上游 `HtmlImageFileProtocolAndTraversalBlocked`）、HTML 空白折叠（对齐上游 `HtmlWhitespaceCollapsing`）。

## 6. 逐格式规则（12 个）

> 证据列：`[S]` 上游源码；`[T]` 现有 fixture；`[R]` 规格推理。每个格式给：输入布局 / 识别 / 树映射 / 富文本转换 / 资源与降级 / 测试向量与期望。

### 6.1 HTML — `import_html` [S][T]

- **输入**：单文件 `.html`/`.htm`；`Auto` 按扩展名识别。读取全文字节 → §4.1 UTF-8 解码。
- **解析**：`html.rs` 内 Html2Xml SAX 核心（上游 `CtHtml2Xml`，`ct_parser_html.cc:145–898`）。
- **树映射**：单节点，名 = 文件主干；富文本语法。
- **标签映射**（对齐 `ct_parser_html.cc:250–380`）：

| HTML | 规则 |
| --- | --- |
| `strong`/`b` | `weight=Heavy` |
| `i`/`em` | `italic=true` |
| `u` | `underline=true` |
| `s` | `strikethrough=true` |
| `code` | `family=Monospace`（可附 `style` 解析） |
| `a[href]` | §4.5 链接规范化 |
| `sup`/`sub` | `scale=Sup`/`Sub` |
| `h1..h6` | 前置换行 + `scale=H1..H6` |
| `span`/`font`/`p`/`div` 的 `color`/`style`/`align`/`text-align`/`text-decoration`/`font-weight`/`font-style`/`font-size`/`white-space` | §4.2 样式映射；`text-decoration: underline/line-through`；`font-size` <11 → Small，13–18 → H3，≥19 → H2 |
| `br` | 换行 |
| `ol`/`ul`/`li` | §4.3 列表 |
| `pre` | 空白原样保留 + monospace 不强制（上游仅保空白） |
| `img`/`v:imagedata` | §4.4 丢弃 |
| `table`/`tr`/`td`/`th` | §4.4 降级文本行 |
| `script`/`title`/`head`/`html` | 整树丢弃 |
- **颜色**：上游 `_convert_html_color` 对近黑/近白返回空（用主题色）并做对比度保证；v1 不引颜色库，**颜色属性原样透传解析成功的值**，无法解析则丢弃（记 warning）[R]。
- **fixture**：`mimetype_html.html`（期望：单节点名 `mimetype_html`，正文富文本含 `scale=H1` 文本 `Foo - bar`）。另可参考 `test.export.html`、`clipboard_ms_input.txt`（剪贴板场景，非导入主路径）。
- **上游测试对齐**：`HtmlImageFileProtocolAndTraversalBlocked`（`file://`/绝对路径/`../` 不产生图片锚点）、`HtmlWhitespaceCollapsing`（折叠、nbsp、pre、链接前空格、表格单元格空白）。

### 6.2 纯文本 — `import_plain_text` [S][T]

- **输入**：单文件（`.txt`；上游 MIME `text/*` 过滤，v1 不嗅探 MIME）。
- **树映射**：单节点，名 = 文件主干；**纯文本语法**（`PLAIN_TEXT_SYNTAX`）。
- **正文**：全文解码后原样落入单个纯文本 `NodeContent`；不做任何标记/链接识别（上游 `import_file` 只构造一个 `rich_text` 裸文本槽，`ct_imports.cc:459`）。
- **编码**：§4.1；上游 WINDOWS-1252 等转码 v1 不支持（KD-IM-02）。
- **fixture**：`mimetype_txt.txt`；BOM 参考 `bom_utf8.txt`（UTF-8 BOM 剥离后文本一致）；`bom_utf16*.txt`/`bom_utf32*.txt` 在 v1 必须返回 `Decode`（负向向量）。
- **上游测试对齐**：`PlainTextExplicitEncoding`（WINDOWS-1252 转码路径 v1 不实现，KD-IM-02；UTF-8 合法路径必须通过）。

### 6.3 Markdown — `import_markdown` [S][T]

- **输入**：单文件 `.md`。
- **树映射**：单节点，名 = 文件主干；富文本语法。
- **token schema**：完整表见 `richtext-markup.md` §4.1（`ct_parser_md.cc:36–197`），v1 实现要点：

| 开/闭 token | 动作 |
| --- | --- |
| `** … **` / `__ … __` | `weight=Heavy` |
| `* … *` / `_ … _` | `italic=true` |
| `*** … ***` | italic + Heavy |
| `~~ … ~~` | `strikethrough=true` |
| `` ` … ` `` | `family=Monospace` |
| `[text](url)` | 文本 + §4.5 链接 |
| `<url>` | 原文 + 链接 |
| `![alt](uri)` | alt 纯文本 + 图片丢弃（KD-IM-01） |
| `[^ … ]` | 脚注未实现：原文回写（上游 todo） |
| ` ``` ` / `~~~` 围栏 | CodeBox（首行语言，正文其余） |
| `# ` / `## ` / `### `…`###### ` | H1/H2/H3（H4–H6 钳 H3） |
| 行尾 `==` / `----` | 上一文本行补 H1 / H2 |
| `* ` / `- ` 列表 | §4.3 无序列表 |
| `***\n` | 水平线 §4.4 |
| `| … |` 表格 | 降级文本（KD-IM-03） |
- **解析方式**：无 regex crate（未锁定），`markdown.rs` 手写逐字符扫描器，对齐上游 `CtTextParser` token 分桶语义 [R]。
- **fixture**：`md_testfile.md`（期望：H1 `H1`、H2 `H2`、H3 `H3`、H4 钳 H3、3 个无序列表项、删除线、粗斜体组合、链接 `https://google.com` 为 webs link）。

### 6.4 Tomboy / Gnote — `import_tomboy` [S][R]

- **输入**：单文件 `.note` XML（上游目录导入时遍历 Gnote/Tomboy 目录逐文件解析；v1 暴露单文件入口，目录收集可由调用方循环）。
- **识别**：`Auto` 按 `.note`；显式入口不判扩展名。
- **树映射**：
  - 根元素必须为 `<note>`；否则找首个 `<note>` 子元素；缺失 → `InvalidData`。
  - 节点名 = `<title>`；缺省 `"???"`；标题长度 > 18 且以 `" Notebook Template"` 结尾 → 跳过该节点（`import_file` 返回 `None` 语义，v1 记 warning 后不产节点）。
  - `<tags><tag>` 文本以 `system:notebook:`（16 字符）开头 → 剩余部分作为父节点名；v1 父节点同名合并为一个父节点挂根下（上游：每个 note 可包一层 notebook 父节点）[R]。
  - 缺 `<text><note-content>`：上游返回 `nullptr`（目录遍历跳过）；v1 显式 Tomboy 入口收紧为 `InvalidData`。
- **正文 walker**（上游 `_iterate_tomboy_note`，`ct_imports.cc:335–414`）：

| 元素 | 规则 |
| --- | --- |
| `<bold>` | `weight=Heavy` |
| `<i>`/`<italic>` | `italic=true` |
| `<strikethrough>` | `strikethrough=true` |
| `<highlight>` | `background=#bbbbbbbb0000` |
| `<monospace>` | `family=Monospace` |
| `<size:small>` / `<size:large>` / `<size:huge>` | `scale=Small` / `H2` / `H1` |
| `<link:url>` | `webs ` 前缀，文本并入 URL（§4.5） |
| `<list-item>` | 文本前补首级 bullet 标记 |
| `<link:internal>` | 内部链接（§4.5 回填） |
| 其他元素 | 递归穿透，不丢文本 |
- **fixture**：**无现有 fixture**。合成向量（上游 `tests_imports.cpp:34–39` 原样引用，tempfile 落盘）：

  ```xml
  <?xml version="1.0" encoding="utf-8"?>
  <note version="0.3">
    <title>Harmless Meeting Note</title>
    <tags><tag></tag></tags>
    <text><note-content version="0.1">This is a normal looking note.</note-content></text>
  </note>
  ```

  期望：单节点名 `Harmless Meeting Note`，正文纯文本；空 `<tag>` 不崩（对齐上游 `TomboyEmptyTagDoesNotCrash`）。另构造含 `<bold>`/`<i>`/`<link:url>`/`<link:internal>`/`<highlight>`/`<monospace>`/`<size:small|large|huge>`/`<list-item>` 的向量断言样式映射；负向：XML 损坏 → `InvalidData`；缺 `<text><note-content>` → `InvalidData`。

### 6.5 Zim Wiki — `import_zim` [S][T]

- **输入**：目录（递归，§3.1）；仅 `.txt` 文件成为节点；`notebook.zim` 等配置文件被扩展名跳过。
- **树映射**：目录层级 → 节点层级；同名合并 §3.1(4)；节点名 = 文件主干 / 目录名。
- **文件头跳过**：逐行扫描，直到出现含 `"Creation-Date:"` 的行；此前的 header（`Content-:`/`Wiki-Format:` 等）全部丢弃（`ct_parser.cc:585–601`）。
- **正文 token schema**（`ct_parser.cc:603–712`）：

| token | 动作 |
| --- | --- |
| `** … **` | 粗体 |
| `// … //` | 斜体 |
| `~~ … ~~` | 删除线 |
| `[[ … ]]` | 内部链接（§4.5） |
| `'' … ''` | verbatim 原文，不解析内部标记 |
| `^{ … }` / `_{ … }` | 上标 / 下标 |
| `[* … ]` / `[x … ]` / `[> … ]` / `[ … ]` | 待办：ticked / marked / marked / unchecked |
| `* ` 列表项；`\t` 提升列表层级 | §4.3 |
| `== … ==` 标题（首尾 `=` 包裹） | 层级 = `5 − n_eq`：`n_eq=2`→H3，`3`→H2，`4`→H1，`≥5` 按普通文本回写（上游 `count<0` 假警报分支），`count>3` 钳到 H3；`=` 字符从文本剔除（`ct_parser.cc:646–670`） |
| `http://` / `https://` | webs link + 文本 |
| `{{ … }}` | 图片，丢弃（KD-IM-01） |
- **fixture**：`ZimWiki/`（期望：根 `ZimWiki` → `Home`（正文含列表/粗斜/删除线/待办/上下标/标题层级/内部链接 `Sub_of_home`）→ `Sub_of_home` → `Yet_another_sub`；`[[Sub_of_home]]` 回填到对应节点）。

### 6.6 KeepNote — `import_keepnote` [S][T]

- **输入**：目录（递归，§3.1）。
- **排除规则**：路径片段含 `__TRASH__` 或 `__NOTEBOOK__` 的条目跳过（`ct_imports.cc:485–487`）；仅文件名恰为 `page.html` 的文件成为节点；其余文件（`node.xml`、`notebook.nbk`、`index.sqlite`、图片）跳过。
- **树映射**：`page.html` 节点名 = 父目录主干名；`node.xml` 内 `title` **忽略不用**；目录层级保留；同名合并 §3.1(4)。
- **正文**：`html.rs` Html2Xml 解析（§6.1 规则）。
- **fixture**：`KeepNote/`（期望：`toppage` 正文 `top page text`；`folder2` → `folder2-1` → `page3`（正文 `page3 text`）→ `page4`；`trash/` 下节点与 `emptyfolder` 被排除；`__NOTEBOOK__` 排除）。

### 6.7 Mempad — `import_mempad` [S][T]

- **输入**：单文件 `.lst`（二进制，null 分隔）。
- **格式**（`ct_parser.cc:477–503`，`ct_imports.cc:504–554`）：
  - 头：`MeMpAd` + 编码字符（`.` = UTF-8，空格 = 旧编码）+ 页码（最多 5 位数字）；v1 仅处理 UTF-8 编码标记；其余编码记 warning。
  - 页面序列：`level 字节` + 名字（到 `\0`）+ 正文（到 `\0`）；重复直到 EOF。
  - `level` 是原始字节数值；名字 = level 字节之后到首个 `\0`；正文 = 下一 `\0` 之间内容。
  - 残缺（名字/正文 `\0` 缺失）→ `InvalidData`。
- **树映射**：按 `level` 建树；level 1 = 根的直接子级；虚拟根 `"Root"` 不入库（§3.2）；**纯文本语法**。
- **fixture**：`mempad_test.lst`（期望：根下 `A page`（正文 `Some Text`）、`Second`（正文 `Some Text2`）；`x`（level 2，正文 `Q  A Child`）挂在 `A page` 下；具体层级以源码解析为准，B 实现后在报告固化逐节点期望）。

### 6.8 IndentedList — `import_indented_list` [S][R]

- **输入**：单文件纯文本（`.txt`；上游 MIME `text/*`）。
- **解析**（`ct_parser.cc:505–535`）：
  - 先剥 `\r`，按 `\n` 切行；
  - 每行前导空格/Tab 数 = 层级（初始 level 1）；去缩进后为空的行跳过；
  - 层级跳跃超过 1 时，补空名占位节点（`name=""`, 正文空）。
- **树映射**：缩进层级建树；虚拟根不入库；**纯文本语法**；节点正文为空（上游该格式节点不带正文）。
- **fixture**：**无现有 fixture**。合成向量：3 行两级缩进（根级 + 一个缩进项）；层级跳跃补占位节点；空行/空白行忽略。

### 6.9 Treepad — `import_treepad` [S][R]

- **输入**：单文件 `.hjt`。
- **解析**（状态机，`ct_parser.cc:537–578`）：
  1. `WaitingForNodeTag`：遇 `<node>` → `WaitingForNodeName`；
  2. `WaitingForNodeName`：当前行作为节点名 → `WaitingForNodeLevel`；
  3. `WaitingForNodeLevel`：纯数字行 → level；否则并入节点名（空格连接）；到 `CollectingNodeContent`；
  4. `CollectingNodeContent`：累积正文，直到 `<end node>` 行 → 回到 `WaitingForNodeTag`。
  - `\r` 行尾剥离；初始状态 `WaitingForNodeTag`。
- **树映射**：按 level 建树；虚拟根 `"Root"` 不入库；**纯文本语法**。
- **fixture**：**无现有 fixture**。合成向量：两个节点（含 level 数字与正文、`<end node>` 终止）；负向：缺 level/缺终止 → `InvalidData`。

### 6.10 Leo — `import_leo` [S][T]

- **输入**：单文件 `.leo` XML。
- **解析**（`ct_parser.cc:738–897`）：
  - `<vnodes>` 下嵌套 `<v t="<gnx>">`，子元素 `<vh>` = 节点名；嵌套 `<v>` = 子节点；
  - `<tnodes>` 下 `<t tx="<gnx>">` = 正文；gnx 关联 vh 与 t；
  - 缺 `<vnodes>`/`<tnodes>`、gnx 悬空 → `InvalidData`。
- **树映射**：vnodes 嵌套树即目标树；虚拟根 `"Leo Root"` 不入库；**正文为纯文本语法**（不做 RST/Markdown 二次解析）；正文 = `<t>` 子文本原样。
- **fixture**：`leo_test.leo`（期望：顶层 `Startup`、`===== Leo's cheat sheet` 等；80 个 `<v>` 节点；正文来自对应 `<t tx>`；悬空 gnx 不产生孤儿节点）。

### 6.11 RedNotebook — `import_rednotebook` [S][T]

- **输入**：单文件 HTML（txt2tags 导出）。
- **切片**（`ct_parser_html.cc:36–58, 905–929`）：
  - 按正则 `<p>\s?<span id="[12]\d{3}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])"></span>\s?</p>` 切分；日期年份 `[12]\d{3}`；
  - 首个片段（日期标记之前）丢弃；
  - 每片：首个 `<h1>(…)</h1>` 文本为节点名，缺省 `"?"`；其余正文经 Html2Xml 解析。
- **树映射**：虚拟根 `"RedNotebook Root"` 不入库；各日期节点并列挂根下；富文本语法。
- **正则**：无 regex crate，`rednotebook.rs` 手写日期标记扫描（按 `<span id="` 与 `"></span>` 定位）[R]。
- **fixture**：`rednotebook_data.html`（期望：节点 `Wednesday, 15/07/20`（正文 `Some Text` + italic `Italic` + bold `Bold`）、`Thursday, 16/07/20`（正文 `Second day`））。

### 6.12 NoteCase — `import_notecase` [S][T]

- **输入**：单文件 HTML（NoteCase Pro 导出）。
- **切片**（`ct_parser_html.cc:943–963`，`ct_parser.h:582–603`）：
  - 按正则 `<DT style="font-weight: bold;"><A name="[a-zA-Z0-9]{22}"></A>(…)</DT>` 切分；
  - 片段成对：奇数序号 = 节点名（DT 捕获文本），紧随片段 = 正文；尾部孤立片段丢弃；
  - 正文经 Html2Xml 解析。
- **树映射**：虚拟根 `"NoteCase Root"` 不入库；各 note 并列挂根下；富文本语法。
- **正则**：手写扫描（`DT` 行 + 22 字符 anchor 名），不引 regex [R]。
- **fixture**：`notecase_test.html`（期望：`Note 1`（正文 `cc`）、`Note 2`（正文 `cc2` + bold + italic）；文档尾部 footer 文本不产生节点）。

## 7. Fixtures 盘点结论

### 7.1 覆盖矩阵

| # | 格式 | 现有 fixture（`crates/ct-testkit/fixtures/`） | 状态 | 测试向量来源 |
| --- | --- | --- | --- | --- |
| 6.1 | HTML | `mimetype_html.html`；参考 `test.export.html`、`clipboard_ms_input.txt`、`clipboard_ms_result.txt` | 已有 | fixture + 上游测试向量（空白折叠/图片阻断，合成 HTML 入内存） |
| 6.2 | 纯文本 | `mimetype_txt.txt`、`bom_utf8.txt`；`bom_utf16be/le.txt`、`bom_utf32be/le.txt` 作负向 | 已有 | fixture + 负向编码向量 |
| 6.3 | Markdown | `md_testfile.md` | 已有 | fixture |
| 6.4 | Tomboy | — | **缺失** | 单测内合成 `.note` 文本（tempfile） |
| 6.5 | Zim | `ZimWiki/`（3 个 `.txt` + `notebook.zim`） | 已有 | fixture 目录 |
| 6.6 | KeepNote | `KeepNote/`（4 个 `page.html` + `node.xml` + `__NOTEBOOK__`/`trash`/`emptyfolder`） | 已有 | fixture 目录 |
| 6.7 | Mempad | `mempad_test.lst` | 已有 | fixture |
| 6.8 | IndentedList | — | **缺失** | 单测内合成文本（tempfile） |
| 6.9 | Treepad | — | **缺失** | 单测内合成文本（tempfile） |
| 6.10 | Leo | `leo_test.leo`（80 节点） | 已有 | fixture |
| 6.11 | RedNotebook | `rednotebook_data.html` | 已有 | fixture |
| 6.12 | NoteCase | `notecase_test.html` | 已有 | fixture |

### 7.2 缺口处置

- Tomboy / IndentedList / Treepad：**不新增 fixture 文件**；向量在 `crates/ct-import/tests/` 内以 Rust 字符串构造并落 `tempfile::TempDir`（或直接内存输入，解析器如支持字节切片入口）。规格 §6.4/6.8/6.9 给出最小输入样例与期望树。
- fixtures 全程只读：测试不得以写方式打开；`ct-testkit` 本身不归 T3.5 修改。

### 7.3 测试组织

- `crates/ct-import/tests/`：`html.rs`、`plain_text.rs`、`markdown.rs`、`tomboy.rs`、`zim.rs`、`keepnote.rs`、`mempad.rs`、`indented_list.rs`、`treepad.rs`、`leo.rs`、`rednotebook.rs`、`notecase.rs`、`common.rs`（负向/安全公共用例）。
- 每个 fixture 用例断言：节点树结构（名、层级、数量）、关键节点 `plain_text()`、关键 span 样式（粗斜/删除线/标题/链接）、节点 `syntax`；不做逐字节 XML 比对（Rust 侧不经 XML 中间表示）。
- 负向用例：不存在路径、非法 UTF-8、XML 不良构、二进制残缺、悬空 gnx、未解析内部链接 warning、图片穿越/协议不产锚点。

## 8. 实现边界与可拆分性

### 8.1 文件清单（B 实现独占）

| 文件 | 职责 |
| --- | --- |
| `src/lib.rs` | 模块声明、`ImportFormat`、`import_path` 分发、re-export `ImportResult/ImportError/ImportWarning` |
| `src/error.rs` | 错误与告警类型 |
| `src/common.rs` | 常量 §2.7、节点构造辅助、样式栈、断块/ span 装配、链接回填、路径安全、大小上界 |
| `src/html.rs` | Html2Xml SAX 核心（被 KeepNote/RN/NoteCase 复用） |
| `src/text.rs` | 纯文本直通 |
| `src/markdown.rs` | 手写 token 扫描器 + CodeBox 装配 |
| `src/tomboy.rs` | XML walker + notebook 父节点归并 |
| `src/zim.rs` | 目录遍历 + Zim token 扫描器 |
| `src/keepnote.rs` | 目录遍历 + 排除规则 + Html2Xml |
| `src/mempad.rs` | 二进制 null 分隔解析 + level 建树 |
| `src/indented_list.rs` | 缩进解析 + 占位节点 |
| `src/treepad.rs` | 状态机解析 |
| `src/leo.rs` | XML 双表关联（vnodes/tnodes） |
| `src/rednotebook.rs` | 日期切片 + Html2Xml |
| `src/notecase.rs` | DT 成对切片 + Html2Xml |

### 8.2 依赖边界（A 阶段冻结）

- **禁止修改** `crates/ct-import/Cargo.toml`、根 `Cargo.toml`、`Cargo.lock`。
- 已锁定可用于 T3.5 的依赖：`base64`、`ct-core`、`ct-format`、`quick-xml`、`rusqlite`、`sha2`、`thiserror`；dev：`ct-storage`、`tempfile`。
- **不可用**（不在 Cargo.lock，离线不可引入）：`regex`、`encoding_rs`、`scraper`、`html5ever`、`pulldown-cmark`、`image`、`png`、`reqwest` 等；需要任一依赖 → 写入 handoff 提报 A0，不得自行加依赖。
- `rusqlite`/`sha2` 在 v1 导入路径不使用属正常（KeepNote `index.sqlite` 被排除）；不为此新增代码。
- 不使用 `unsafe`；所有外部输入走 Rust 安全 API。

### 8.3 复杂度与拆分建议

- 子任务拆分对应 T3.5.1–T3.5.12（见任务卡）；建议顺序：common + html 核心先行（6.1/6.6/6.11/6.12 共用），再 text/markdown，再二进制与树结构型（mempad/indented/treepad/leo），最后 tomboy/zim。
- 每个格式最小可用且安全：只实现 §6 冻结规则；上游未实现的上游 todo（脚注、Zim 图片）保持原样/丢弃。

## 9. 已知差异建议（供 A0 登记 `known-diffs.md`；A 阶段不改该文件）

| 建议编号 | 差异 | 证据 | 影响 | 处置建议 |
| --- | --- | --- | --- | --- |
| KD-IM-01 | 图片不嵌入：data-URI base64、http 下载、本地图片均不解码为 PNG blob；MD alt 文本保留，其余图片 widget 丢弃 | [S] `ct_parser_html.cc:648–775`；无 `image`/`png` 依赖 | 导入文档不含图片锚点 | 接受（v1 headless 边界）；后续引入 image 解码 crate 后补 |
| KD-IM-02 | 编码仅 UTF-8：无 UTF-16/32、无 Windows-1252 等转码、无编码嗅探；非法 UTF-8 直接报错 | [S] `ct_imports.cc:449–462`；无 `encoding_rs` | 旧编码纯文本/笔记无法导入 | 接受（离线依赖边界）；后续 encoding_spike 后补 |
| KD-IM-03 | 表格降级纯文本：HTML/MD 表格不生成 `Table` 锚点，单元格以 `" | "` 连接成行 | [S] `ct_parser_html.cc:777–860`；上游 heavy/light 表语义未保留 | 表格结构丢失，仅保文本 | 接受（v1）；表格结构化重建转后续任务 |
| KD-IM-04 | 节点时间戳：v1 `ts_creation/ts_last_save = 0`，上游为 `time(nullptr)` | [S] `ct_actions_import.cc:434–435` | 时间戳不可复现为导入时刻 | 接受（确定性优先；挂载到真实文档时由上层补时间） |
| KD-IM-05 | 颜色解析简化：近黑/近白丢弃与对比度保证未实现，颜色串原样透传 | [S] `_convert_html_color` | 极端颜色可能与上游渲染略有差异 | 接受（渲染差异）；后续颜色工具函数补齐 |
| KD-IM-06 | 目录条目排序：v1 按文件名字典序，上游 `Glib::Dir` 顺序不确定 | [S] `traverse_dir` | 同目录兄弟顺序可能与上游 GUI 不同 | 接受（可复现优先；语义不损） |
| KD-IM-07 | Tomboy notebook 父节点归并：v1 把同 `system:notebook:` 名归并为单父节点，上游逐 note 包一层 | [S] `ct_imports.cc:324–328` [R] | 树层级与上游 GUI 可能差一层 | 接受（合成 fixture 待 B 对照上游确认后收敛） |
| KD-IM-08 | 无 GUI 交互：不弹父节点选择对话框、不弹编码选择、无状态栏下载提示 | [S] `ct_actions_import.cc:356–384` | 调用方必须自己指定父挂载点（本任务产物为游离 Document） | 接受（T6.x UI 接入层职责） |

## 10. 残余风险与未决问题

1. **HTML 解析器选择**：`quick-xml` 偏 XML，HTML 容错（未闭合标签、实体、属性无引号）可能不足；若 fixture/合成向量暴露解析缺口，B 在 handoff 提出，A0 决策是否手写容错 HTML 扫描器（不引外部 crate）。
2. **Mempad 层级语义**：fixture 期望树需 B 跑通后在报告固化（上游 `mempad_pages_to_nodes` level 递归规则，`ct_imports.cc:525–542`）；C 独立核对。
3. **Leo 同名/悬空 gnx**：上游 `std::map` 去重语义；v1 同名取首节点，悬空 gnx 跳过并 warning。
4. **Markdown 扫描器等价性**：上游 `CtTextParser` 基于 token 分桶 + 贪婪匹配；手写扫描器在 fixture 文本上必须字符级一致；边界 case（转义 `\`、交错标记）由单测覆盖。
5. **正则切片格式**：RedNotebook 日期、NoteCase 22 字符 anchor 正则在极端变体上可能与上游 glib regex 有差异；以现有 fixture 为准，变体差异记入 handoff。
6. **ct-storage dev 依赖用途**：v1 可用其做"导入 Document → 临时存储 → 读回"的冒烟，非必须；若不用，dev 依赖保留不产生警告即可。
