# T5.9 剪贴板规格（M5 波次，A 阶段冻结稿 v1.0）

> 用途：冻结 `crates/ct-editor` 剪贴板服务：复制/剪切/粘贴的富文本（内部 CT 标记）、HTML、纯文本、图片、URI/文件链接双向粘贴与拖拽；平台后端抽象、core 文档往返、事务分组、门禁与 API 草案、对照上游 `tests_clipboard.cpp` 与 `ct_clipboard.cc` 的场景矩阵。
> 阶段边界：本文件是 **A 阶段规格**；T5.1 文档桥尚未合入，依赖桥面的签名标注 `[T5.1-ALIGN]`（§11）。本任务不改产品代码、不改 core/format/storage/import/search/testkit、不新增三方依赖、不新增 Cargo 条目。
> 关联规格：`core-model.md`（`NodeContent/Block/TextSpan/AnchoredObject`）、`richtext-markup.md`（CT 内部 XML 往返）、`importers.md` §4.2（HTML 解析）、`html-export.md`（HTML 渲染）、`editor-transactions.md` §5.1（粘贴事务分组）、`text-input-ime.md`（选区/插入点）、`char-format-edit.md`（字符格式边界）、`table-edit.md`（表行/列粘贴归属 T5.7）、`T5.8`（图片/锚点插入）。

## 1. 范围与边界

### 1.1 本任务覆盖

| 能力 | 上游入口 | 证据 |
| --- | --- | --- |
| 选区复制（富文本/纯文本/代码框/表格） | `CtClipboard::_copy_clipboard` → `_selection_to_clipboard` | `ct_clipboard.cc:111-155` |
| 选区剪切 | 复制后擦除选区；只读门禁下不擦除 | `ct_clipboard.cc:70-108` |
| 粘贴内部富文本（`CTD_RICH`） | `on_received_to_rich_text` / `from_xml_string_to_buffer` | `ct_clipboard.cc:968,1009` |
| 粘贴 HTML（`text/html`、`HTML Format`） | `on_received_to_html`，Win32 HTML Format 解包 | `ct_clipboard.cc:1126-1180` |
| 粘贴纯文本 | `TARGETS_PLAIN_TEXT` 优先级回退 | `ct_clipboard.cc:172-193,426-430` |
| 粘贴图片（PNG/JPEG/BMP/TIFF/WebP…） | `on_received_to_image`，`image_insert_png` | `ct_clipboard.cc:1200-1236` |
| 粘贴 URI/文件列表（`text/uri-list`、`CF_HDROP`） | `on_received_to_uri_list` / `_uri_or_filepath_list_into_rich_text` | `ct_clipboard.cc:1240-1330` |
| 拖拽（DnD）复用 URI/图片路径 | `fromDragNDrop` 标记，同一摄入链路 | `ct_clipboard.h:117,124` |
| 表行/表列复制粘贴 | `table_row/column_to_clipboard` / `_paste` | `ct_clipboard.cc:459-509`（归属 T5.7，本规格只定义数据格式交接） |
| 节点链接/锚点链接入剪贴板 | `node_link_to_clipboard` / `node_links_to_clipboard` | `ct_clipboard.cc:511-542` |

### 1.2 本任务不覆盖

| 能力 | 归属 | 说明 |
| --- | --- | --- |
| 图片解码/Blob 存储写入 | T5.8 / T3.x 存储 | 本规格只交付字节流与 `AnchoredObject::ImagePng` 构造；blob 落库与引用归 T5.8 |
| 表格单元格结构化粘贴 | T5.7 | 矩阵/行列解析在表格任务；交接格式见 §4.5 |
| 代码框文本粘贴 | T5.6 | `CTD_CODEBOX` 目标的摄入在代码框任务 |
| 剪贴板历史/跨会话剪贴板 | 后续波次 | v1 只对接系统当前剪贴板 |
| 剪贴板监视/同步服务 | 不做 | 无后台轮询、无网络 |
| RTF 双向交换 | v1 不做（§6.1） | 上游亦不交换 RTF；登记 KD-CB-01 |

### 1.3 上游取证清单

- [S] `out/oracle-src/src/ct/ct_clipboard.h`（`CtClipboardData`、公共方法集）、`ct_clipboard.cc`（复制/粘贴/目标选择/URI/图片/表/代码框/HTML 全链路）。
- [S] `ct_const.h:689-701`（目标 MIME/私有格式常量与图片 MIME 列表）。
- [T] `out/oracle-src/tests/tests_clipboard.cpp`（仅 2 个用例：Win32 HTML Format `encode`/`convert_from_ms_clipboard`；富文本/纯文本/图片/URI 路径由 GUI 链路覆盖，无 headless 向量）。
- [H] 计划 §10.6 T5.9（3 AU，`crates/ct-editor/src/clipboard*.rs`，对照 `tests_clipboard.cpp` 用例）；依赖表 §3（`arboard 3.7.0`，公开 API 有 `set_html`，RTF 不在公开 API）。

## 2. 上游剪贴板数据模型（取证事实）

### 2.1 `CtClipboardData` 字段（`ct_clipboard.h:34-41`）

| 字段 | 含义 |
| --- | --- |
| `xml_doc` | 内部富文本 XML（`CTD_RICH` 载荷） |
| `html_text` | HTML 片段（`text/html` / `HTML Format` 载荷） |
| `plain_text` | 纯文本回退 |
| `rich_text` | 内部 XML 字符串（粘贴回 `from_xml_string_to_buffer`） |
| `pix_buf` | 图片位图 |
| `from_column_edit` | 列编辑模式标记（表格列编辑态，T5.7 边界） |

### 2.2 目标选择优先级（粘贴侧，`ct_clipboard.cc:382-440`）

富文本节点内按以下顺序取首个可用目标：

1. `CTD_RICH`（内部富文本，同应用互通）；
2. `CTD_CODEBOX`；
3. `CTD_TABLE`；
4. `HTML Format`（Win32）；
5. `text/html`；
6. `CF_HDROP`（Windows 文件拖放）；
7. `NSFilenamesPboardType`（macOS）；
8. `text/uri-list`；
9. 纯文本目标集（`UTF8_STRING` / `text/plain;charset=utf-8` / `COMPOUND_TEXT` / `STRING` / `TEXT` / `text/plain`）；
10. 图片 MIME 集（`image/png`、`image/jpeg`、`image/bmp`、`image/tiff`、`image/webp`、`image/x-MS-bmp`、`image/x-bmp`、`public.png`、`public.jpeg`、`public.tiff`）——图片排在最后（macOS 图标目标干扰，`ct_clipboard.cc:431-435`）。

代码框/纯文本节点：只接受纯文本（`force_plain_text` 语义，`ct_clipboard.cc:194,398`）。

### 2.3 复制侧产出的目标集（`ct_clipboard.cc:678-724`）

- 富文本选区：`CTD_RICH` + HTML 片段 + 纯文本；
- 表行/列：`CTD_TABLE` + `text/html` + `HTML Format` + 纯文本；
- 代码框：`CTD_CODEBOX` + HTML + 纯文本；
- 节点链接集合：`CTD_RICH` + 纯文本；
- 列编辑态：仅 `CTD_PLAIN_TEXT`。

### 2.4 上游未交换 RTF

`ct_const.h:689-701` 目标集中无任何 RTF 类型；`ct_clipboard.cc` 全文无 RTF 读写。上游与外部应用之间的富文本互通走 HTML 片段；内部互通走 `CTD_RICH` 私有 XML。

## 3. 本地栈数据往返（冻结口径）

### 3.1 内部富文本（`CTD_RICH`，本应用私有）

- 复制：选区对应的 `NodeContent`（blocks/spans/anchors）→ `ct-format::render_node_markup` 生成 CT 内部 XML（`richtext-markup.md` §6.1）。
- 粘贴：CT 内部 XML 串 → `ct-format::parse_node_markup` 还原 `NodeContent` → 经 T5.1 桥层插入当前选区（`[T5.1-ALIGN]`）。
- 不变量：往返后 `plain_text()` 相等；span 样式字段（`weight/italic/underline/strikethrough/scale/indent/family/foreground/background/invisible/link`）与锚定对象按 `richtext-markup.md` §5 规范化规则保留；空 span 剪枝、空 block 保留。

### 3.2 HTML 片段（外部应用互通）

- 复制（出栈）：选区内容经 HTML 片段渲染（对齐上游 `CtExport2Html::selection_export_to_html`，`ct_clipboard.cc:698`）。**现状缺口**：`crates/ct-export` 仅有整节点页面渲染（`render_node_page`，`html.rs:791`），无选区片段入口；v1 片段渲染归 OBS-01；未开放前出栈 HTML 降级为纯文本（登记 KD-CB-02）。
- 粘贴（入栈）：HTML 串 → `ct-import::parse_html(html, &mut warnings)`（`crates/ct-import/src/html.rs:69`）得到 `NodeContent`，按 `importers.md` §4.2 空白折叠/实体解码/段落终止规则执行；解析 warnings 记录到状态栏/日志，不中断粘贴。
- Win32 `HTML Format` 载荷：先解包 `StartHTML/EndHTML/SourceURL` 信封取内部片段（对齐上游 `Win32HtmlFormat::convert_from_ms_clipboard`，`tests_clipboard.cpp:53-78`）；v1 不回写 SourceURL。

### 3.3 纯文本

- 复制：`NodeContent::plain_text()`（scalar 字符拼接，`core-model.md` §4.1）。
- 粘贴：按纯文本插入当前选区；不解析其中的格式标记/HTML/链接文本；多行文本按 `\n` 落块（对齐上游文本粘贴 `ct_parser_text` 口径，`importers.md` §4.3）。

### 3.4 图片

- 复制：图片锚定对象的原始字节（Blob）原样出栈；**禁止解码后重编码**（对齐存储 blob 不变量，`core-model.md` §5；计划依赖表 `image/png`：blob 必须原样字节）。
- 粘贴：字节流经图片解码器（`image` crate，baseline 已登记）生成 `AnchoredObject::ImagePng`；解码失败 → 记 warning，降级为纯文本文件名/URI 串，不弹模态、不 panic。
- 图片 MIME 接受集对齐上游 §2.2 末位列表；Blob 引用与落库归 T5.8。

### 3.5 URI / 文件列表

- 输入：`text/uri-list`（多行 URI，`#` 注释行跳过）或 `CF_HDROP` 路径列表；逐条处理（`ct_clipboard.cc:1290-1330`）。
- 分类落树：
  - Web 链接（命中 `WEB_LINK_STARTERS` 前缀）→ `webs <url>` 链接样式；
  - 图片文件 URI → 解码本地路径，插入图片锚点 + 尾随空格（对齐上游）；
  - 目录 → `fold <base64 路径>`；
  - 常规文件 → `file <base64 路径>`；
  - URI 解码失败 → 保留原始串作为纯文本。
- 链接目标解析/序列化复用 `ct-format::LinkTarget::parse/to_raw`（`richtext-markup.md` §7）；相对路径基准与 T4.4 链接分发口径一致。

### 3.6 表行/列、代码框、节点链接（交接格式）

- `CTD_TABLE` 载荷：序列化的表格矩阵 + 行列元数据；粘贴解析归 T5.7（`table-edit.md`）。
- `CTD_CODEBOX` 载荷：代码框文本 + 语言标识；粘贴归 T5.6。
- 节点链接集合：纯文本一行一节点引用；链接格式与 `LinkTarget` 一致；节点解析/跳转归 T4.4/T5.12。

## 4. 平台后端与依赖约束

### 4.1 后端抽象

- `ClipboardProvider` trait 隔离系统剪贴板后端：读（目标清单/文本/HTML/图片/URI）、写（多目标载荷）、清空；X11 与 Wayland 选择域差异由后端内部消化，编辑器层不接触 X11/Wayland 私有协议。
- v1 后端候选：`arboard`（baseline 声明 `=3.7.0`，计划 §3）。**现状**：`arboard` 仅登记在 `[workspace.metadata.ct-dependency-baseline]`，**未解析进 `Cargo.lock`，无任何 crate 依赖**（本轮已核验 `Cargo.toml:58`、`Cargo.lock`、`grep crates/` 均无引用）。
- 依赖提报：B 阶段开工前由 A0 批准把 `arboard` 写入 `ct-editor/Cargo.toml` 并解析 lockfile；**B 不得自行新增三方库**。若 A0 未批准：v1 剪贴板后端为占位（`ClipboardProvider` trait 空实现，复制/粘贴不接线），规格登记降级 KD-CB-03。

### 4.2 arboard 能力边界（风险对照）

| 能力 | arboard 公开 API | v1 口径 |
| --- | --- | --- |
| 纯文本 | `set_text/get_text` | 可用 |
| HTML | `set_html`；读取侧按 `text/html` 目标 | 出栈可用；入栈 HTML 读取对齐上游目标优先级 |
| 图片 | `set_image/get_image`（位图） | 可用；字节原样要求在编辑器层保证 |
| RTF | 不在公开 API | v1 不实现（§6.1）；不自行实现 X11/Wayland 选区私有格式 |
| 私有目标（`CTD_RICH`/`CTD_TABLE`/`CTD_CODEBOX`） | arboard 自定义目标能力待 spike 核实（OBS-02） | 不可用则 v1 私有富文本只在进程内内存剪贴板保留；跨进程仅交换 HTML/纯文本/图片 |

### 4.3 不新增的能力

- 不引 GTK/GTKSourceView 绑定；不直连 X11/XCB/Wayland 协议；不自绘剪贴板；不读墙钟/网络；不 spawn 子进程访问剪贴板。

## 5. 门禁与事务分组

### 5.1 门禁

- 只读节点（`is_readonly=true`）：粘贴/剪切拒绝，文档与历史不变；复制允许（对齐上游 `ct_clipboard.cc:75,152` 只读判定后才擦除）。
- 代码框/纯文本节点：粘贴按纯文本口径（`force_plain_text`），不写入富文本/锚点。
- 图片/URI 解码失败：降级纯文本，不报错中断。

### 5.2 事务分组（对接 T5.2）

- 一次粘贴 = 一个 `Atomic` undo 步，动作前 `break_coalescing()`；粘贴内部的多块/多锚点插入不拆成多个步（`editor-transactions.md` §5.1「段落/结构动作」行）。
- 剪切 = 复制语义 + 选区删除；整体一个 `Atomic` 步；只读门禁下删除不执行。
- 粘贴 HTML 落树若属批量导入路径（整段结构重建），按 T5.2「程序化批量动作」非记录槽处理，槽结束按结果置 `nbuf`；该口径与 T5.2 对齐项见 §11 A2。
- 空变更（粘贴空载荷/目标不可用）不入栈；动作完成置脏 `nbuf`。

## 6. 降级与已知差异（提交 A0 复核后写入 `known-diffs.md`）

| 编号 | 条目 | 证据等级 | 处置建议 |
| --- | --- | --- | --- |
| KD-CB-01 | v1 不交换 RTF；上游亦不交换 RTF（无 RTF 目标） | [S] | 接受；外部富文本互通走 HTML，内部走 `CTD_RICH` |
| KD-CB-02 | 选区 HTML 片段渲染器未随 `ct-export` 落地前，出栈 HTML 降级纯文本 | [R] | 接受；片段渲染入口补齐后回填 |
| KD-CB-03 | arboard 未批准接入前，剪贴板后端为占位，复制/粘贴不接线 | [R] | 待 A0 决策；不影响纯函数往返单测 |
| KD-CB-04 | 私有 `CTD_*` 目标跨进程互通能力待 arboard spike 核实；不可用则进程内保留 | [R] | B 阶段核实后回填 OBS-02 |
| KD-CB-05 | HTML 粘贴的表格按导入器降级为文本行（`importers.md` KD-IM-03），不还原结构化表格 | [S] | 接受；结构化表粘贴归 T5.7 |

## 7. 公开 API 草案（`crates/ct-editor/src/clipboard*.rs`）

> 签名为 A 阶段假设，待 T5.1 桥定稿后 B 对齐（`[T5.1-ALIGN]`）。

```text
pub enum ClipFormat {
    PlainText,
    RichMarkup,      // CTD_RICH 内部 XML
    Html,
    ImageBytes { mime: String, bytes: Vec<u8> },
    UriList(Vec<String>),
}

pub struct CopyPayload {
    pub plain: String,
    pub rich_markup: Option<String>,
    pub html: Option<String>,
    pub image: Option<ClipImage>,
    pub uris: Vec<String>,
}

pub enum PasteOutcome {
    Inserted(NodeContent),
    InsertedPlain(String),
    ImageInserted(/* anchor index */ usize),
    UriListInserted,
    RejectedReadOnly,
    UnsupportedTarget,
    DecodeFailedFallbackPlain(String),
}

pub trait ClipboardProvider {
    fn read(&mut self) -> Result<Option<CopyPayload>, ClipboardError>;
    fn write(&mut self, payload: &CopyPayload) -> Result<(), ClipboardError>;
}

pub trait ClipboardEditor {
    fn copy_selection(&mut self) -> Result<CopyPayload, ClipboardError>;
    fn cut_selection(&mut self) -> Result<CopyPayload, ClipboardError>;
    fn paste(&mut self, payload: Option<CopyPayload>) -> Result<PasteOutcome, ClipboardError>;
}

pub enum ClipboardError {
    OutOfRange, ReadOnly, BackendUnavailable, DecodeFailed,
    UnsupportedTarget, /* ... */
}
```

- 模块建议：`clipboard.rs`（载荷/错误/纯函数往返）、`clipboard_provider.rs`（系统后端 trait 与 arboard 接线，OBS-02）、`clipboard_pane.rs`（选区/插入点桥接 T5.3、门禁与事务包裹）。
- 约束：不 `panic!`/`unwrap`/`expect`（单测除外）；`#![forbid(unsafe_code)]`；gpui 类型不回渗 core；错误类型 `thiserror` 派生，`Send + Sync + 'static'`。

## 8. 场景用例矩阵

> 纯函数往返（NodeContent ↔ markup/HTML/纯文本/URI）可无显示环境单测；系统后端读写与 DnD 为 Xvfb 冒烟项。

| # | 场景 | 前置 | 操作 | 期望 |
| --- | --- | --- | --- | --- |
| C-01 | 纯文本复制 | 纯文本选区 | copy | `plain` = `plain_text()`；无 rich/html/image |
| C-02 | 富文本复制 | 含粗体/链接/字号 span | copy | `rich_markup` 经 `parse_node_markup` 往返 `plain_text()` 相等；样式字段保留 |
| C-03 | 内部富文本往返 | C-02 载荷 | paste | 选区被同构 `NodeContent` 替换；undo 一步还原 |
| C-04 | HTML 入栈 | 外部 HTML 片段（含 `<p>/<br>/&nbsp;/实体`） | paste | `parse_html` 结果落树；空白折叠/实体解码对齐 `importers.md` §4.2；warnings 记录 |
| C-05 | Win32 HTML Format 解包 | 含 `StartHTML/EndHTML/SourceURL` 信封 | paste | 取内部片段；SourceURL 不回写；解包失败降级纯文本 |
| C-06 | 纯文本入栈 | 多行纯文本 | paste | 按 `\n` 落块；不解析标记/链接 |
| C-07 | 图片入栈 | PNG 字节 | paste | 构造 `ImagePng`，字节原样；解码失败降级纯文件名 |
| C-08 | 图片 MIME 集 | JPEG/BMP/WebP 等 | paste | 按上游 §2.2 末位 MIME 集接受；不支持类型记 warning |
| C-09 | URI Web 链接 | `https://example.com` | paste | 落 `webs https://example.com` 链接样式 |
| C-10 | URI 本地目录 | `file:///tmp/dir` | paste | 落 `fold <b64>`；路径解码正确 |
| C-11 | URI 图片文件 | `file:///tmp/a.png` | paste | 插入图片锚点 + 尾随空格；Blob 引用归 T5.8 |
| C-12 | URI 列表多条 | 混合 URL/目录/文件 | paste | 逐条分类；注释行跳过；失败项保留原文 |
| C-13 | 剪切 | 可写节点选区 | cut | 先复制载荷再删选区；一个 undo 步；载荷与 copy 等价 |
| C-14 | 只读节点粘贴 | `is_readonly=true` | paste | `RejectedReadOnly`；文档/历史不变 |
| C-15 | 只读节点复制 | 同上 | copy | 允许；载荷正常产出 |
| C-16 | 代码框/纯文本节点粘贴 | 非富文本节点 | paste 富文本/HTML | 按纯文本口径写入；不产生锚点/富文本 span |
| C-17 | 空载荷 | 剪贴板无可用目标 | paste | `UnsupportedTarget`；不入栈；文档不变 |
| C-18 | 表行/列交接 | 表格选区 | copy/paste | 载荷带 `CTD_TABLE` 标记；结构化解析归 T5.7（本规格不验收单元格还原） |
| C-19 | DnD 图片/URI | 拖入面板 | drop | 复用 C-07/C-09..C-12 链路；`fromDragNDrop` 不产生额外事务步 |
| C-20 | 节点链接集合 | 选中多节点 | copy | 纯文本一行一引用；链接格式对齐 `LinkTarget` |

## 9. 与上游/存储的一致性

- 内部 markup 往返遵守 `richtext-markup.md` §5 规范化与 §6.5 往返律；HTML 入栈遵守 `importers.md` §4.2；纯文本/链接目标口径与 T4.4 链接分发一致。
- 图片 Blob 字节原样，不解码重编码；锚点 `char_offset` 插入后由 T5.1 桥层/锚定对象簿记维护（对齐 `core-model.md` §5.3）。
- 不修改存储层；粘贴产生的锚定对象引用与 Blob 落库归 T5.8。

## 10. 验收命令（B 阶段，预期 exit 0）

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
cargo test -p ct-editor clipboard --offline --locked
cargo test -p ct-editor --offline --locked
cargo test --workspace --offline --locked
bash scripts/check.sh
# 后端接线后：Xvfb 冒烟——复制选区→读回载荷→粘贴往返；DnD 图片/URI
```

- 判据：C-01..C-18 纯函数往返通过；C-19/C-20 冒烟记录；只读拒绝路径覆盖；无 unsafe、无 panic/unwrap/expect（单测除外）；gpui 类型未回渗 core；未越写域。

## 11. 对 T5.1 / T5.2 / T5.3 / T5.8 的假设

1. **假设 A1**：T5.1 桥层提供选区 → `NodeContent` 读取与 `NodeContent` → 选区插入的回写入口；粘贴落树经桥层，本任务不直改 core 结构。`[T5.1-ALIGN]`
2. **假设 A2**：粘贴/剪切的事务包裹、`break_coalescing`、脏标记由 T5.2 执行；整段 HTML 重建是否走非记录槽以 T5.2 定稿为准，B 阶段对齐回填。
3. **假设 A3**：选区范围、插入点、光标/焦点状态复用 T5.3；本任务不实现输入/选区逻辑。
4. **假设 A4**：图片 Blob 存储写入、`ImagePng` 锚定对象引用挂接归 T5.8；本规格交付字节流与构造口径。
5. **B 对齐项**：桥层合入后核对 markup ↔ gpui-rich 模型往返；核对 HTML 解析 warnings 的展示出口；核对 arboard 后端在 X11/Wayland 的实际目标可用性。

## 12. OBS / 待 A0 决策项

| 编号 | 事项 | 现状 |
| --- | --- | --- |
| OBS-01 | 选区 HTML 片段渲染入口（对齐上游 `selection_export_to_html`）是否随 T5.9 补齐到 `ct-export`；未补齐前出栈 HTML 降级纯文本 | 待 A0 排期 |
| OBS-02 | arboard 自定义私有目标（`CTD_RICH`/`CTD_TABLE`/`CTD_CODEBOX`）跨进程互通能力；需 spike 核实 set/get 自定义 MIME 是否可用 | B 阶段核实回填 KD-CB-04 |
| OBS-03 | arboard 接入审批：baseline 已声明 `=3.7.0`，未入 lockfile；写入 `ct-editor/Cargo.toml` 与 lockfile 需 A0 批准 | 决策门：不批准则后端占位（KD-CB-03） |
| OBS-04 | 粘贴 HTML 中的样式/脚本/图片外链阻断口径（对齐上游 `ct_parser_html` 安全规则）；v1 不下载外链图片 | 待 B 阶段对照 importers 规则复核 |
| OBS-05 | 剪贴板图片落库后是否复用 T5.8 图片压缩/格式转换策略；v1 保持字节原样 | 与 T5.8 对齐 |

## 13. B 阶段回填（2026-12-28，分支 `agent/T5.9-impl`，基线 `2053b4ed`）

> 本节为 B 实现落地后的对齐记录；§2–§5、§7 冻结语义未改。实现落点：
> `crates/ct-editor/src/clipboard.rs`（载荷/错误/纯函数往返/服务）、
> `crates/ct-editor/src/clipboard_provider.rs`（后端 trait 与占位）、
> `crates/ct-editor/tests/clipboard_edit.rs`（C-01..C-20 矩阵）。

### 13.1 落地范围与边界

- B 阶段只交付 **core 上的纯函数服务层**：`ClipboardService` 直接变异/读取
  `&mut NodeContent`，不构造 gpui-rich 文档、不持有事务栈、不接线系统剪贴板。
- 系统后端以 [`ClipboardProvider`] trait 隔离；v1 仅提供 [`NullProvider`] 占位
  （`KD-CB-03`，`arboard` 未获 A0 批准、未入 lockfile，`OBS-03` 不变）。
- HTML 解析经 `ClipHost::import_html` 宿主边界注入；生产适配器后续包装
  `ct_import::parse_html`。本层不直接依赖 `ct-import`（`Cargo.toml/lock` 未改）。
- 选区/插入点/光标归 T5.3；事务分组/脏标记归 T5.2；图片 Blob 落库/引用挂接归
  T5.8；结构化表粘贴归 T5.7；代码框粘贴归 T5.6。

### 13.2 实际公开 API（§7 草案对齐结果）

```text
pub struct ClipImage { mime: String, bytes: Vec<u8> }
pub struct CodeboxPayload { text: String, syntax: String }
pub enum ClipFormat { PlainText, RichMarkup, Html, ImageBytes { mime, bytes }, UriList(Vec<String>) }
pub struct CopyPayload { plain, rich_markup, html, image, uris, codebox, table }
pub enum PasteOutcome {
    Inserted(NodeContent), InsertedPlain(String), ImageInserted(usize),
    UriListInserted, RejectedReadOnly, UnsupportedTarget, DecodeFailedFallbackPlain(String),
}
pub enum ClipboardError { OutOfRange, ReadOnly, BackendUnavailable, DecodeFailed, UnsupportedTarget }
pub trait ClipHost { fn import_html(&self, html: &str) -> NodeContent;
                     fn local_uri_kind(&self, raw: &str) -> LocalUriKind; }
pub trait ClipboardProvider { fn read(...) -> Result<Option<CopyPayload>, ClipboardError>;
                              fn write(...) -> Result<(), ClipboardError>; }
```

与 §7 草案的差异（不改冻结语义）：

1. 错误类型命名 `ClipboardError`（草案 `ClipboardError` 一致）；无 `thiserror`
   派生（crate 未声明该依赖），手写 `Display` + `std::error::Error`，满足
   `Send + Sync + 'static'`。
2. `CopyPayload` 增加 `codebox: Option<CodeboxPayload>`、`table: Option<String>`
   两个 T5.6/T5.7 交接字段；v1 粘贴路径不消费它们，落纯文本回退。
3. HTML 导入/本地 URI 分类经 `ClipHost` 宿主边界（对应 §11 A1/A3 桥层接入点）；
   `FallbackHost` 为纯文本降级 + 扩展名猜测的测试默认实现。
4. `clipboard_pane.rs` 未在本阶段创建；选区/门禁/事务接线归 T5.3/pane。

### 13.3 T5.1 / T5.2 / T5.3 / T5.8 对齐核对（§11 假设 A1–A4）

| 假设 | B 阶段核对结果 |
| --- | --- |
| A1 桥层提供选区 → `NodeContent` 读取与 `NodeContent` → 选区插入回写入口 | **对齐假设保留**：服务层以 scalar `DocRange` 操作 `NodeContent`；桥层/pane 负责选区换算与 `ClipHost` 适配器接入。T5.1 bridge 已在基线落地，但剪贴板回写入口属 T5.3/pane 边界。 |
| A2 粘贴/剪切事务包裹、`break_coalescing`、脏标记由 T5.2 执行 | **已落实对接点**：服务层只产出 [`PasteOutcome`] 与变更结果；一次粘贴/剪切一个 `Atomic` 步、动作前 `break_coalescing()`、空变更（`UnsupportedTarget`/`RejectedReadOnly`）不入栈，归 T5.2。整段 HTML 重建是否走非记录槽以 T5.2 定稿为准（`editor-transactions.md` §2.5/§5.1）。 |
| A3 选区范围、插入点、光标/焦点复用 T5.3 | **保留**：本层不实现输入/选区；cut 擦除区间由 `DocRange` 表达，插入点簿记归 T5.3。 |
| A4 图片 Blob 存储写入、`ImagePng` 引用挂接归 T5.8 | **保留**：本层构造 `ImagePng` 字节流与锚点描述；Blob 落库/压缩/格式转换归 T5.8（`OBS-05`）。URI 图片文件的本地读取同样交接 T5.8。 |

### 13.4 语义落地核对

- **目标优先级**（§2.2）：内部富文本 → 代码框 → 表 → Win32 HTML → text/html →
  CF_HDROP → URI-list → 纯文本 → 图片末位。代码框/表载荷 v1 落纯文本回退；
  CF_HDROP 原始字节解码属平台后端边界，v1 经 `UriList` 通道交接。
- **往返**（§3.1）：内部 markup 走 `render_node_markup` / `parse_node_markup`；
  往返 `plain_text()` 相等、样式字段保留。HTML 入栈经宿主 importer；纯文本走
  `plain_text()` / `content_from_plain`（按 `\n` 落块）；图片字节原样不解码重编码。
- **门禁**（§5.1）：只读节点粘贴/剪切拒绝（`RejectedReadOnly` / `ReadOnly`），
  复制允许；解码失败降级纯文本（`DecodeFailedFallbackPlain`），不弹模态、不 panic。
- **URI 分类**（§3.5）：`http://`/`https://`/`www.`/`ftp://` → `webs`；本地目录 →
  `fold <base64>`；常规文件 → `file <base64>`；图片文件 → 路径保留、对象插入归
  T5.8；未识别保留原文。`#` 注释行跳过；链接序列化复用 `LinkTarget::to_raw`。
- **空变更**（§5.2）：空载荷 → `UnsupportedTarget`，不入栈；`CopyPayload::is_empty`
  供调用方判定。

### 13.5 OBS / KD 状态（B 阶段复核）

| 编号 | B 阶段状态 |
| --- | --- |
| OBS-01 | 选区 HTML 片段渲染入口未补 `ct-export`；出栈 HTML 写 `None`，降级纯文本（KD-CB-02）。 |
| OBS-02 | arboard 自定义私有目标跨进程互通能力未 spike；v1 私有富文本仅进程内（KD-CB-04）。 |
| OBS-03 | 未批准接入 arboard；后端占位 `NullProvider`（KD-CB-03）；未自行换库或加依赖。 |
| OBS-04 | HTML 粘贴样式/脚本/外链图片阻断口径待对照 importers 安全规则复核；v1 不下载外链图片。 |
| OBS-05 | 粘贴图片保持字节原样；压缩/格式策略与 T5.8 对齐。 |
| KD-CB-01 | v1 不交换 RTF（上游亦无 RTF 目标）；未实现 X11/Wayland 私有 RTF。 |
| KD-CB-05 | HTML 表格按导入器降级文本行；结构化表粘贴归 T5.7。 |
