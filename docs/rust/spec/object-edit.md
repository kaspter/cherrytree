# T5.8 图片 / 锚点 / 嵌入文件 / LaTeX 对象编辑规格（M5 波次，A 阶段冻结稿 v1.0）

> 用途：冻结 T5.8「四类锚定对象插入与调整」在 `crates/ct-editor` 的行为口径、数据模型、公开 API 草案与测试矩阵；上游行为以 `out/oracle-src/src/ct/` 源码为准，引用处注明文件与行号。
> 阶段边界：本文件是 **A 阶段规格**；T5.1 文档桥尚未合入，所有跨越 bridge 的接口均为假设（§9），B 阶段落地后回填。本任务不改产品代码、不改 core/storage/format/testkit，不新增三方依赖。
> 上游取证基线：`dec99b4a`（`reimpl` 最新）对应的 oracle 快照；本规格不逐行翻译上游 C++，只冻结行为等价口径。
> 关联规格：`readonly-render.md` §4.4/KD-RO-02/03/08（M4 只读降级）、`core-model.md` §5（七类持久化对象 + transient Link）、`editor-transactions.md`（T5.2）、`text-input-ime.md`（T5.3）、`codebox-edit.md`（T5.6 同构对象编辑口径）。

## 1. 范围与依赖边界

### 1.1 本任务覆盖

四类持久化锚定对象在富文本节点内的插入、选择、调整与删除：

| 对象 | core 变体 | 上游类 |
| --- | --- | --- |
| 内嵌 PNG 图片 | `AnchoredObject::ImagePng(ImagePng)` | `CtImagePng` |
| 标题锚点（三态） | `AnchoredObject::ImageAnchor(ImageAnchor)` | `CtImageAnchor` |
| 嵌入文件 | `AnchoredObject::ImageEmbFile(EmbeddedFile)` | `CtImageEmbFile` |
| LaTeX 公式 | `AnchoredObject::ImageLatex(ImageLatex)` | `CtImageLatex` |

覆盖：对象选择与定位；尺寸/链接/锚状态/名称/源码编辑；删除与撤销边界；与只读渲染对象模型/桥层的映射；不可执行项（不编译 LaTeX、不真实打开嵌入文件）的明确降级。

### 1.2 本任务不覆盖（归属其他任务，禁止夹带）

| 能力 | 归属 | 说明 |
| --- | --- | --- |
| 图片/文件剪贴板落盘、拖拽放置 | T5.9 | 二进制 blob 交接走剪贴板层；本任务不实现文件选择器之外的 IO |
| 表格对象编辑 | T5.7 | heavy/light 表格见 `table-edit.md` |
| 代码框编辑 | T5.6 | 见 `codebox-edit.md` |
| 链接 span 格式化（文本内链接） | T5.4 | 对象自身 `link` 字段除外；普通文本链接在 span 层 |
| LaTeX 编译渲染、二进制调用 | v1 不开放 | 上游 `_get_latex_image` spawn latex/dvi-png 链（`ct_image.cc:586–709`）；v1 不编译、不渲染公式位图 |
| 嵌入文件真实打开/另存执行 | v1 不开放 | 上游 `embfile_open` 写临时文件后 `fs::open_filepath`（`ct_actions_others.cc:191–233`）；v1 不调系统打开器 |
| 锚点折叠/展开子树、文档内跳转 | T4.4 / 导航任务 | 状态字段保留；树内联动不在本任务 |
| 拼写检查 | T5.10 | 无关 |

### 1.3 上游取证清单

- [S] `ct_image.h:62–94` `CtImagePng`（`link`/`set_link`/blob）；`:96–125` `CtImageAnchor`（`anchor_name`/`state`/`toggle_exp_coll_state`）；`:127–172` `CtImageLatex`（`latex_text`/uniqueId/安全判定/渲染）；`:174–223` `CtImageEmbFile`（`file_name`/`raw_blob`/`time`/uniqueId/安全路径）。
- [S] `ct_actions_edit.cc:112–132` `image_insert`（文件选择 → pixbuf → 图片对话框）；`:198–230` 代码框；`:235–295` `embfile_insert_path`/`embfile_insert`（大小上限、多文件磁盘命名）；`:320–324` `anchor_handle`；`:1066–1130`  latex/image/anchor 插入助手与对话框；`ct_actions_others.cc:88–126` 锚点切/复/删/编辑；`:131–246` 嵌入文件切/复/删/存/开/改名；`:248–296` LaTeX 存/编辑/切/复/删；`:307–388` 图片存/编辑/切/复/删/链接编辑/取消链接。
- [S] `ct_dialogs_anch_widg.cc:242–406` 图片属性对话框（旋转/翻转/裁剪/宽高，宽高按比例联动）；`:29–28`/`:726–733` LaTeX 源码对话框；`:261–` 锚点名称输入对话框。
- [S] `ct_image.cc:530–565` LaTeX 安全判定（危险命令过滤）；`:411–413` `LatexSpecialFilename=__ct_special.tex`、`LatexTextDefault`；`:327` 锚点 stock 图标三态；`:202–213` 图片标签更新。
- [T] core 模型：`crates/ct-core/src/anchor.rs:136–184`（`ImagePng/ImageAnchor/ImageLatex/EmbeddedFile` 字段）、`:204–236`（`AnchoredObject` 变体与持久化判定）。
- [T] 现有只读渲染：`crates/ct-editor/src/render/model.rs:56–79`（`RenderObject::ImagePng/ImageAnchor/ImageLatex/EmbeddedFile`）；gpui-rich 图片/内联对象 API 见 §5。

## 2. 通用对象模型与不变量

### 2.1 字段对照（core ↔ 上游）

| 对象 | 持久化字段 | 上游要点 |
| --- | --- | --- |
| ImagePng | `char_offset, justification, png: Vec<u8>, link: String` | blob 为 PNG 字节；`link` 为空串或 `webs/node/file/fold` 前缀串（`richtext-markup.md` §7） |
| ImageAnchor | `char_offset, justification, anchor_name, state: AnchorExpandedState` | 状态 `None/Expanded/Collapsed`；锚点名规则 `^h([1-6])-\d+$`（`core-model.md` §5.2）；`Link` transient 不入 anchors |
| ImageLatex | `char_offset, justification, latex: String` | 源码文本；`__ct_special.tex` 仅存储判定，不落文本；默认模板 `LatexTextDefault` |
| EmbeddedFile | `char_offset, justification, file_name, blob: Vec<u8>, time: i64` | `time` Unix 秒；文件名经 `sanitize_filename`；多文件磁盘模式下 blob 可空、引用 `pathLastMultiFile`（core 侧未存该路径，见 OBS-04） |

### 2.2 通用不变量

- 对象位置由 `char_offset`（Unicode scalar）表达；对象不贡献可搜索文本；同 offset 多对象保持稳定顺序（`core-model.md:211–216`）。
- 仅七类持久化对象进 `anchors`；`Link` 是 transient 搜索/视图对象，桥层不映射、不写回。
- 插入/编辑前统一门控：节点须为富文本且非只读（上游 `_node_sel_and_rich_text()` + `_is_curr_node_not_read_only_or_error()`）；只读节点可看、可选、可复制，不可插入/改/删。
- 每次对象调整（尺寸/链接/状态/名称/源码/删除）作为 T5.2 的 `Atomic` 一步；批量落树走非记录槽。

## 3. ImagePng（内嵌 PNG）

### 3.1 插入

- 入口：文件选择器读取图片 → pixbuf 解码 → 图片属性对话框 → 落入选区/caret 位置（`ct_actions_edit.cc:112–132`、`:1096–1110`）。
- 解码失败/非图片格式：上游弹「Image Format Not Recognized」错误；本地 v1 容错：拒绝插入并提示，不产生破损对象（对齐 `readonly-render.md` §4.4.1 降级：损坏 blob 渲染占位，不 panic）。
- 新插入图片 `link` 为空；链接经链接编辑动作后置入。

### 3.2 选择与尺寸调整

- 上游图片对话框（`ct_dialogs_anch_widg.cc:242–406`）：旋转 90° 左右、水平/垂直翻转、框选裁剪、宽高 SpinButton（1..10000）；宽高按宽高比联动（改宽推高、改高推宽）。
- gpui-rich 现状：`InlineObject::Image { asset_id, alt, width_pt, height_pt, valign }`（`model/inline.rs:164–170`）；视图提供拖拽缩放手柄，门禁 `EditingFeatures.image_resize` / `can_resize_images()`（`model/command.rs:684,781–782`、`gpui/view.rs:1234`）。
- **v1 口径**：
  1. 尺寸：支持拖拽手柄与宽高数值调整，宽高按比例联动；尺寸写入 `width_pt/height_pt`。
  2. 像素变换（旋转/翻转/裁剪）：gpui-rich 无像素变换路径，v1 **不实现**（OBS-01）；blob 保持原图字节。
  3. `alt`：上游无独立 alt 字段；v1 alt 取文件名/空（沿用只读渲染口径），不新增 core 字段。
  4. 尺寸边界：宽高 1..10000（px 近似 pt）；非正/越界拒绝。

### 3.3 链接编辑与取消

- `image_link_edit`（`ct_actions_others.cc:366–386`）：空链接默认 `Webs`；复用链接对话框（`LinkTarget` 四类前缀）；确认后 `set_link` 并刷新标签，`update_window_save_needed(nbuf, new_machine_state)`。
- `image_link_dismiss`（`:388–395`）：清空链接。
- v1：链接串经 `ct_format::LinkTarget` 结构化解析/回写；`Unknown` 目标不触发外部动作；链接分发归 host/动作层（`readonly-render.md` §4.5）。

### 3.4 剪切 / 复制 / 删除 / 另存

- 切/复：对象哨兵（`\u{FFFC}`）选区走剪贴板层 T5.9；删除：对象移出 anchors，清空当前图片指针并归还焦点。
- `image_save`（`:307–325`）：把当前 pixbuf 存为 PNG；v1 另存文件动作归 T5.9/后续，本任务只保留 blob 访问口径（OBS-02）。

## 4. ImageAnchor（标题锚点，三态）

### 4.1 插入与编辑

- 入口：`anchor_handle` → 锚点名称对话框（`ct_actions_edit.cc:320–324`、`ct_actions_others.cc:1005–1024`）；新建默认状态 `None`，编辑回显现有名称与状态。
- 名称：非空校验；命名规则 `^h([1-6])-\d+$` 为标题锚点规范（`core-model.md` §5.2）；自由名称在本地按原样保留（上游不强制正则）。
- 状态：`None / Expanded / Collapsed` 三态；`toggle_exp_coll_state()` 切换（`ct_image.cc:332`）。

### 4.2 选择与调整

- 可编辑项：锚点名、展开/折叠状态； justification 随对象位置。
- `anchor_link_to_clipboard`（`ct_actions_others.cc:126`）：把锚点链接复制到剪贴板；v1 交接 T5.9。
- 折叠/展开子树、点击跳转：v1 不实现（KD-RO-08，归 T4.4/导航）；状态图标静态呈现。
- 切/复/删：同 §3.4 通用口径；删除后清空当前锚点指针。

### 4.3 桥层编码

- gpui-rich 无原生「标题锚点」对象；桥层以 `SmartChip` 标签编码承载状态与名称（`ct:anchor|<state>|<name>`，见 T5.1 桥规格 §3.1）；反向解析失败丢弃 chip、不计入 anchors。`[T5.1-ALIGN]`

## 5. EmbeddedFile（嵌入文件）

### 5.1 插入

- 入口：文件选择 → 读 blob；大小超过 `embfile_max_size`（默认 10 MB，`ct_config.h:141`）：SQLite 文档二次确认后可继续，多文件/其他类型直接拒绝（`ct_actions_edit.cc:235–283`）。
- 多文件磁盘命名模式（`embfile_mfname_ondisk`，默认 false）：blob 落文档目录，对象持相对路径；core `EmbeddedFile` 只存 `file_name/blob/time`，路径引用项见 OBS-04。
- 文件名经 `sanitize_filename` 清洗；`time` 取插入时刻 Unix 秒。

### 5.2 调整与动作

- `embfile_rename`（`ct_actions_others.cc:235–246`）：改名对话框 → `set_file_name` → 更新标签 → 置脏。
- `embfile_save`（`:160–189`）：blob 另存为磁盘文件；多文件磁盘模式且 blob 为空时按安全路径复制。
- `embfile_open`（`:191–233`）：写临时文件后调系统打开器，带定时清理哨兵；**v1 不实现真实打开**（OBS-02）。
- 切/复/删：通用口径；删除后清空当前文件指针。

### 5.3 v1 容错

- blob 为空（多文件外部引用）：渲染文件 chip + 文件名；不解码、不尝试打开。
- 文件名截断/图标占位沿用只读渲染 §4.4.4；`time` 不展示。

## 6. ImageLatex（LaTeX 公式）

### 6.1 插入与编辑

- 入口：`latex_insert` → LaTeX 源码对话框，默认模板 `LatexTextDefault`（`ct_actions_edit.cc:103–109`、`:1066–1080`）；`latex_edit` 回显现有源码。
- 编辑：源码文本替换；确认后删旧对象、在原位插新对象（上游 erase 旧哨兵后重建）。
- 切/复/删：通用口径；`latex_save`（渲染位图存 PNG）v1 不实现（无编译后端）。

### 6.2 安全与降级

- 上游 `isLatexTextSafe`（`ct_image.cc:530–565`）过滤危险命令；`-safer` 不可靠的注释在源码内。**v1 不编译即不暴露该攻击面**；源码文本原样存储与展示，不 spawn 任何 latex/dvi-png 子进程。
- 渲染：leaf 占位块 + `LaTeX` 标签 + 源码摘要（KD-RO-02，`readonly-render.md` §4.4.3）；tooltip/alt 保留完整源码。
- 公式渲染后端（equation feature / mermaid / 外部链）接入属决策门项（OBS-03），不在本任务夹带。

## 7. 对象选择、删除与撤销边界

### 7.1 选择模型

- 对象在文本流中占哨兵位置；选中对象 ≠ 框内文本选区。当前对象指针（上游 `curr_image_anchor` 等四类）在本地由视图选择状态持有，随焦点/切换/删除清空。
- 跨对象多选 v1 不支持；剪贴板交接按 T5.9。

### 7.2 删除与撤销

- 删除对象：从 `anchors` 移除对应变体；经 T5.2 事务可 undo 还原（对象字段整体回退）。
- 对象删除不影响主缓冲其他文本；「保留文本」类语义仅代码框有（T5.6），图片/锚点/嵌入/LaTeX 删除即对象移除。
- 只读节点：插入/改名/改链接/改状态/删除全部拒绝；复制可用。

### 7.3 与存储往返边界

- 桥反向重建必须保留：PNG blob 字节、锚点名+状态、文件 blob+名称+time、LaTeX 源码；对照 `tests_read_write.cpp:647–760` 七对象断言（链接串、PNG 像素比对、文件名、time、LaTeX 全文）。
- transient `Link` 对象不进 anchors；普通文本链接真值在 `SpanStyle.link`。

## 8. gpui-rich 对象能力对照（取证）

| 能力 | gpui-rich 0.1.0-pre.3 | v1 落地 |
| --- | --- | --- |
| 内联图片 `InlineObject::Image` | `asset_id/alt/width_pt/height_pt/valign` | ImagePng 映射 |
| 图片拖拽缩放 | 手柄 + `image_resize` 门禁 | 支持尺寸拖拽/数值调整 |
| 图片旋转/翻转/裁剪 | 无像素变换路径 | 不实现（OBS-01） |
| 标题锚点原生对象 | 无；`AnchorStore` 是书签/脚注概念，**与本锚点无关** | 桥层 SmartChip 编码（§4.3） |
| 嵌入文件 chip | 无原生；自定义 inline/leaf 对象可注册 | 占位 chip + 文件名（沿用只读模型） |
| LaTeX 块 | 无原生；自定义块 kind `ct:latex` 承载源码 | 占位块 + 源码摘要 |
| 内联对象选择/删除 | 经视图输入与对象 id | 选择/删除走 T5.3 + 本任务动作 |

## 9. 对 T5.1 文档桥的假设与 B 阶段对齐项

> T5.1 桥尚在并行实现，以下为假设；bridge 合入后逐条核对，不一致回填本节并登记 KD。

1. **假设 O1**：桥提供七类持久化对象的只读访问与「替换/新增/移除锚定对象」的变更入口；对象编辑不直接改 core 节点结构。
2. **假设 O2**：`char_offset` 由桥层在重排时维护；本任务不自行计算偏移。
3. **假设 O3**：节点只读位由桥层传入；本任务不自行查询节点状态。
4. **假设 O4**：锚点 chip 标签编码（`ct:anchor|…`）、嵌入文件块编码（`ct:embfile|…`）、LaTeX 块 kind（`ct:latex`）以 T5.1 桥规格 §3 为准；反向解析失败的容错口径对齐桥规格。
5. **假设 O5**：二进制 blob 经 base64/asset 管线传输；PNG 解码失败容错沿用只读渲染 §4.4.1。
6. **B 对齐项**：桥合入后核对四类对象 → rich 载体（Image/SmartChip/自定义块）映射齐全；核对 `link`/`state`/`file_name`/`time`/`latex` 往返与 storage T2.x 一致。

### 9.1 B 阶段回填（`agent/T5.8-impl`，基线 `cc372031`）

- **落点**：服务层纯逻辑实现于 `crates/ct-editor/src/object_edit.rs`，直接作用于
  `ct_core::NodeContent`；未构造 gpui-rich 文档，未改 bridge/render 语义。
- **O1 核对**：桥已合入（T5.1 `674b0367`）；本服务不持有桥文档句柄，对象定位以
  anchors 索引 `ObjectTarget` 表达；索引 → 块/文档 id 的视图层解析仍留待视图接线。
- **O2 核对**：`char_offset` 由插入调用方传入；服务不自行计算/重排偏移。
- **O3 核对**：只读位由 `ObjectEditService::new(readonly)` 注入；服务不查询节点状态。
- **O4 核对**：chip/embfile/latex 编码以桥层 `bridge.rs` 现有辅助为准；桥往返可逆子集
  由 `tests/object_edit.rs::bridge_roundtrip_keeps_reversible_subset` 覆盖。
- **O5 核对**：PNG 校验为 8 字节魔数 + 非空；全像素解码为渲染/资产层职责，损坏 blob
  沿用只读渲染占位容错（KD-RO-02）。
- **遗留 KD**：KD-BR-06（PNG 宽高无 core/可逆载体）、KD-BR-07（块内中段偏移/空文档 tail）、
  KD-BR-09（部分 justification 不可逆）；正式 known-diffs 登记由 A0 合并流程处理。

## 10. 公开 API 草案（`crates/ct-editor/src/object_edit*.rs`）

> 命名与模块划分可在不改变语义的前提下调整；签名待 T5.1 桥合入后对齐（`[T5.1-ALIGN]`）。

- 模块：`crates/ct-editor/src/object_edit.rs`（B 阶段落点；或 `object_edit/mod.rs` + `object_edit/image.rs/anchor.rs/embfile.rs/latex.rs`）；`lib.rs` 追加 `pub mod object_edit;`。B 阶段实际签名见 `docs/rust/reports/T5.8.md` §5。
- 类型草案：
  - `ObjectTarget`：对象定位（对象 id / 块位置，桥面 `[T5.1-ALIGN]`）。
  - `ObjectEditService`：
    - `insert_png(caret, blob: Vec<u8>, width_pt: Option<f32>, height_pt: Option<f32>)`；
    - `insert_anchor(caret, name: String, state: AnchorExpandedState)`；
    - `insert_embfile(caret, file_name: String, blob: Vec<u8>, time: i64)`；
    - `insert_latex(caret, source: String)`；
    - `edit_image(target, size: ImageSize, link: Option<String>)`；
    - `edit_anchor(target, name: String, state: AnchorExpandedState)`；
    - `rename_embfile(target, name: String)`；
    - `edit_latex(target, source: String)`；
    - `delete_object(target)`；
    - `object_cut/copy(target)`（交接 T5.9）。
  - `ImageSize { width_pt: f32, height_pt: f32, keep_ratio: bool }`。
- 不向 core 暴露 GPUI 类型；对象变更经桥层回写 `NodeContent.anchors`。

## 11. 测试用例矩阵（对照上游行为）

| # | 场景 | 预期 |
| --- | --- | --- |
| T5.8-1 | 插入 PNG（合法字节） | 对象落 caret；blob 往返一致；link 初始为空；alt 取文件名/空 |
| T5.8-2 | 图片尺寸调整 | 宽高按比例联动；越界拒绝；尺寸写入 rich 载体并回写 core |
| T5.8-3 | 图片链接编辑 / 取消链接 | 链接串结构化解析/回写；清空后 link 为空；脏标记置位 |
| T5.8-4 | 非图片/损坏 blob 插入 | 拒绝插入并提示；不产生破损对象；渲染占位容错 |
| T5.8-5 | 插入锚点（名称 + None/Expanded/Collapsed） | 名称与状态往返；chip 编码/解码一致 |
| T5.8-6 | 锚点改名 / 状态切换 | 一次原子事务；图标三态映射正确 |
| T5.8-7 | 插入嵌入文件 | 名称清洗、blob、time 落库；超过大小上限按策略拒绝/确认 |
| T5.8-8 | 嵌入文件改名 | 名称更新；标签刷新；原 blob/time 不变 |
| T5.8-9 | 插入 LaTeX | 源码原样存储；占位块渲染；不产生编译/子进程 |
| T5.8-10 | LaTeX 源码编辑 | 旧对象移除、原位新对象；源码往返一致 |
| T5.8-11 | 四类对象删除 | 移出 anchors；undo 可还原字段整体；焦点归还主缓冲 |
| T5.8-12 | 只读节点 | 插入/改名/链接/状态/删除被拒；复制可用 |
| T5.8-13 | 桥往返 core → rich → core | 对照 `tests_read_write.cpp:647–760`：链接串、PNG 字节、锚点名、文件名/time、LaTeX 全文一致 |
| T5.8-14 | transient Link | 不进 anchors；文本链接仍走 `SpanStyle.link` |
| T5.8-15 | 空 blob 嵌入文件 | chip + 文件名渲染；不解码、不打开 |
| T5.8-16 | 跨对象多选 | v1 不支持；单对象选择/删除路径正确 |

## 12. 验收命令（B 阶段，预期 exit 0）

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
cargo test -p ct-editor --offline --locked
cargo test --workspace --offline --locked
bash scripts/check.sh
# Xvfb 冒烟（有显示环境；产物不入库）
cargo run -p ct-editor -- object-edit-walkthrough --fixtures crates/ct-testkit/fixtures
```

- 判据：T5.8-1..16 纯函数/桥往返用例全通过；fixtures 打开/切换无 panic；只读节点不可编辑；不改 core/format/storage/testkit/fixtures/scripts/status/known-diffs；无新增三方依赖、无 `unsafe`、不直连 `gpui`；不 spawn LaTeX/系统打开器子进程。

## 13. OBS / 待 A0 决策项

| 编号 | 事项 | 现状 | 待决策 |
| --- | --- | --- | --- |
| OBS-01 | 图片旋转/翻转/裁剪 | gpui-rich 无像素变换路径；blob 保持原图 | A0 决定后续是否引入图像变换库；v1 仅尺寸调整 |
| OBS-02 | 图片/嵌入文件另存、嵌入文件真实打开 | 上游文件 IO + 系统打开器 | v1 不开放；纳入 T5.9 或后续波次由 A0 拍板 |
| OBS-03 | LaTeX 公式渲染后端 | v1 占位 + 源码；不编译、不 spawn | 决策门：equation feature / 外部链 / 不渲染；选型另立任务 |
| OBS-04 | 多文件磁盘模式外部引用（blob 空 + 相对路径） | core `EmbeddedFile` 未存路径字段；桥/存储层口径待 T2/T5.1 复核 | B 阶段确认空 blob 对象在本地的重建与保存路径 |
| OBS-05 | 锚点折叠/展开子树、文档内跳转 | v1 静态图标；归 T4.4/导航 | 不在本任务实现 |
| OBS-06 | 锚点名称正则强校验 | 上游不强制；本地原样保留 | 是否按 `^h([1-6])-\d+$` 强约束由 A0 拍板 |
