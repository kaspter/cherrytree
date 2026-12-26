# 目录型多文件（Multifile）读取规范（T1.6，v1.0）

> 目的：冻结 CherryTree 目录型多文件存储的只读加载契约：目录布局、CSV 索引解析、节点 XML 树与共享节点、sha256sum 外部 blob、畸形 XML 兜底、错误矩阵、安全边界、与上游的有意差异、fixture 测试向量与下游约束。T1.6 只做只读加载，不写盘、不实现写出（写出归 T2.3）。
> 关联文档：`docs/rust/spec/core-model.md` v1.0（模型字段/位域/不变量）、`docs/rust/spec/ctd-schema.md`（单文件 XML 解析、offset 归一化、共享节点两遍解析口径）、`docs/rust/spec/canonical-dump.md`（canonical 信封与归一化）、`docs/rust/spec/known-diffs.md`。

## 0. 范围、证据与边界

### 0.1 范围

- 输入：一个目录根路径，内部按 `<id>/node.xml` 层级组织节点，节点目录内放 sha256sum 命名的二进制 blob。
- 输出：`ct-core::Document`，`storage_kind == Some(StorageKind::MultiFile)`。
- 复用：单个节点的 XML 文档结构与 `.ctd` 完全同形（`<?xml ...?><cherrytree><node .../></cherrytree>`），节点属性、`rich_text`/`codebox`/`table`/`encoded_png` 投影、布尔/颜色/时间戳解析、anchor offset 归一化、共享节点 clone 口径一律沿用 `ctd-schema.md` §4；本文件只定义多文件特有的目录/索引/blob/兜底规则。
- 不在范围：多文件写出、备份/恢复、加密容器（T1.5）、`.ctb`/`.ctd` 读取器改动、全量 compare harness（T1.7）、富文本 token 全表规范化（T1.4）。

### 0.2 证据等级

| 标记 | 来源 |
| --- | --- |
| [S] | 上游 `master` 源码：`git show master:src/ct/ct_storage_multifile.cc`（常量 30–33；`read_blob` 570–613；`get_child_nodes_dirs` 615–626；`populate_treestore` 628–760）；`git show master:src/ct/ct_storage_xml.cc`（`get_parser` 333–357；`get_parser_header_only` 370–388；`node_from_xml` 450–503；`_create_image_from_xml` 717–781；slot nullptr 处理 581–596）；`git show master:src/ct/ct_misc_utils.cc`（`is_str_true` 1098–1107；`gint64_from_gstring` 1131–1143；`stoll_or_default` 1145–1166；`gstring_split_to_int64` 1191–1201；`replace_xml_body` 1950–1960）；`git show master:src/ct/ct_image.cc`（`is_safe_multifile_file` 820–845）；`git show master:tests/tests_filesystem.cpp`（`embedded_file_multifile_symlinks_are_rejected` 342–389；`multifile_read_blob_rejects_symlinks_and_invalid_hashes` 392–441）；`git show master:tests/tests_read_write.cpp`（embfile 从 `pathLastMultiFile` 读回同字节 746–771）；`git show master:tests/tests_exports.cpp`（SourCherry 导出 txt 预期 `# ChatGPT\nPARSING ERROR\n\n` 138） |
| [T] | fixtures 实测（只读，`crates/ct-testkit/fixtures/`）：`test_папка/**`、`SourCherry/**`；blob 字节、sha256、目录树、索引文件均在本文件 §9 记录 |

### 0.3 冻结接口（T1.7 依赖，不得改名/改签名）

- 模块：`ct_storage::multifile`
- `pub fn load_multifile(path: impl AsRef<Path>) -> Result<MultifileLoadResult, MultifileError>`
- `pub struct MultifileLoadResult { pub document: Document }`（可追加其他字段；`document.storage_kind == Some(StorageKind::MultiFile)`）
- `MultifileError` 必须可 `Display`，实现 `std::error::Error + Send + Sync + 'static`；变体名可自定，错误信息必须携带节点 id / 目录路径上下文。
- 实现约束：`#![forbid(unsafe_code)]`；不引入新依赖；生产加载器不写任何源目录、不读备份/配置目录。

## 1. 目录布局与常量

### 1.1 上游常量（`ct_storage_multifile.h/.cc`）

| 常量 | 值 | 语义 |
| --- | --- | --- |
| `SUBNODES_LST` | `subnodes.lst` | 某节点目录下的直接子节点 id 索引（CSV，逗号分隔） |
| `BOOKMARKS_LST` | `bookmarks.lst` | 根目录下的书签 id 索引（CSV，逗号分隔）；可选 |
| `NODE_XML` | `node.xml` | 节点目录内的节点 XML 文件 |
| `BEFORE_SAVE` | `.before` | 写出期 blob 暂存目录名；只读加载器不读取、不创建 |

### 1.2 目录树形态

```text
<root>/
├── subnodes.lst              # 根级直接子节点索引（T1.6 冻结为必需，见 §8.1）
├── bookmarks.lst             # 可选；书签 id 索引
├── <id>/
│   ├── node.xml
│   ├── <sha256sum>[.<ext>]   # 归属本节点的 blob（PNG / 嵌入文件）
│   └── <child_id>/
│       ├── node.xml
│       └── ...
└── ...
```

- 节点目录的**层级路径**为 `<root>/<ancestor_id>/.../<node_id>/`；blob 只在其归属节点自己的目录内查找（§4）。
- 叶节点可以没有 `subnodes.lst`：上游 `get_child_nodes_dirs` 把“文件不存在或不是普通文件”视为无子节点（[S] 615–626）。T1.6 沿用：非根节点目录缺 `subnodes.lst` ⇒ 无子节点，不报错；根目录缺 `subnodes.lst` 是冻结错误（§8.1）。
- 节点目录名只用于按索引导航；节点真实 id 取自 XML `unique_id`（§3.1），加载器不校验目录名与 XML id 一致（对齐上游）。
- 目录内除 `node.xml`、`subnodes.lst`、`bookmarks.lst`、blob 文件外的其他条目忽略；`.before` 备份目录在只读路径中不参与解析。

### 1.3 入口前置校验

1. `path` 必须存在且为目录；否则 `NotADirectory`（上游 `populate_treestore` 首检 `fs::is_directory`，[S] 633–636）。
2. 读取根 `subnodes.lst`；缺失/不可读按 §8.1 报错。
3. 递归按 §2 解析索引、按 §3 解析节点 XML；节点目录为符号链接直接拒绝（§7.1）。

## 2. CSV 解析规则（`subnodes.lst` / `bookmarks.lst`）

### 2.1 上游行为（证据）

- 上游 `gstring_split_to_int64`：按 `,` 切分，逐 token 交 `gint64_from_gstring`：token 中出现子串 `0x` 时按 16 进制解析，否则按 10 进制；空 token / `strtoll` 失败或溢出回退为 0（[S] 1131–1143、1191–1201）。
- `bookmarks.lst` 上游逐 token `bookmarks_add`，不在读取期校验节点是否存在（[S] 640–647）。

### 2.2 T1.6 冻结规则

**通用**：先按 `,` 切分；每个 token 去除 ASCII 首尾空白（空格、`\t`、`\r`、`\n`）。

**`subnodes.lst`（子节点索引）**：

| 输入形态 | T1.6 行为 |
| --- | --- |
| 文件为空（0 字节）或解析后全部为空 token | 无子节点（空列表），不报错 |
| 非空 token | 必须为十进制 `i64`（可选前导 `+`；不接受 `0x` 前缀/16 进制、不接受指数/前导空白内嵌字符）；解析失败 → `InvalidCsvToken` |
| 解析值 `<= 0` | `InvalidCsvToken`（真实节点 id 必须为正，`NodeId` 契约 core-model §2.1） |
| 同一索引内或跨树重复出现同一 id | `DuplicateNodeId`（上游 `7fb5f99b` 式自动改号不在只读路径复刻，§8.4） |
| 索引引用的节点目录不存在 / 目录内缺 `node.xml` | `MissingNodeXml`（§6） |

子节点顺序严格按索引文件顺序；递归进入子目录时 `sequence` 从 1 递增（对齐上游 `++child_sequence`，[S] 731–734）。

**`bookmarks.lst`（书签索引，可选）**：

- 文件缺失/不可读 ⇒ 空书签列表，不报错。
- 逐 token：去空白；空 token、非十进制整数、`<= 0` 跳过；其余按首次出现顺序入 `Document.bookmarks`，`HashSet` 去重（重复 id 跳过，保留首次位置）；`sequence` 从 1 起跨整个文档递增。
- **不校验**书签 id 是否存在于树中；悬空 id 保留（对齐上游 `bookmarks_add` 语义，ctd-schema §4.5 同口径）。

## 3. 节点 XML 解析与 tree/sequence/shared 节点

### 3.1 单节点 XML 文档

- 每个 `<id>/node.xml` 是独立 XML 文档：根 `<cherrytree>`，唯一子元素 `<node .../>`。解析复用 `ctd::parse_ctd_str`（T1.3 公开入口），**不得修改 `ctd/**`**；UTF-8（可带 BOM），非 UTF-8 / XML 语法错误按 §5 与 §6 处理。
- 节点属性、`rich_text`/`codebox`/`table`/`encoded_png` 分类与投影、布尔/颜色/时间戳/anchor 正则/offset 归一化，全部沿用 ctd-schema.md §3、§4.1、§4.4、§4.4.1；本文件不重复定义。
- 节点 id 取自 `unique_id`；`master_id` 解析规则同 ctd-schema §4.1：缺失/非法/`<= 0` ⇒ `None`；`> 0` ⇒ `Some(master)`。

### 3.2 树与 sequence

- 根级子节点顺序 = 根 `subnodes.lst` 顺序；任意节点的子节点顺序 = 其目录 `subnodes.lst` 顺序。
- 合成根 `NodeId::ROOT(0)`；`append_child(parent, child)` 重建树；children 的 1-based `sequence` 由树位置派生（core-model §2.3）。
- 目录递归遇符号链接节点目录 ⇒ 拒绝（§7.1）。

### 3.3 共享节点（`master_id > 0`）

口径与 ctd-schema §4.3 一致，多文件场景补充：

1. **第一遍**：遍历索引树，`master_id > 0` 的节点创建占位条目：`shared_master_id = Some(master)`，**不读取**其自身 `NodeData` 属性与内容子元素（上游 `node_from_xml` 在共享分支不填 data，[S] 481–485）；非共享节点直接投影 `NodeData`/`NodeContent`。
2. **第二遍**：对所有共享节点解析 master：
   - `cur = start`，沿 `master_id` 追踪到非共享 master；路径集合命中已访问 id ⇒ `SharedMasterCycle`（含自指）；追踪中 master 不存在 ⇒ `MissingMaster { node_id, master_id }`。
   - 找到非共享 master 后，把 master 的 `NodeData` 与 `NodeContent` **整体 clone** 到共享节点；共享节点保留自己的 `id`、`shared_master_id`、树位置与自身 children，不被 clone 覆盖。
3. **forward ref 允许**：master 节点可以出现在共享节点之后（fixture：节点 10 共享 master 5，根索引顺序 `1,2,4,10,5`，§9.1）；多级链（`2 → 1 → 5`）支持，终点内容来自最终非共享 master。
4. 共享节点自身可有子节点；其 children 与 `shared_master_id` 独立保存。
5. 重复 id 处理见 §2.2 / §8.4。

### 3.4 缺失 / 环 / 重复 id 错误

| 情形 | 错误变体（建议名） |
| --- | --- |
| `master_id > 0` 但全树无此 master | `MissingMaster { node_id, master_id }` |
| 共享链成环（含自指） | `SharedMasterCycle(id)` |
| 同一 `unique_id` 出现两次 | `DuplicateNodeId(id)` |
| `<node>` 缺 `unique_id` / 非正整数 | `InvalidNodeId(id)` |

## 4. `encoded_png` sha256sum blob 解析规则

### 4.1 分类顺序（与 ctd-schema §4.4 第 4 条一致，先 anchor → LaTeX → 嵌入文件 → PNG）

1. `anchor` 非空 ⇒ `ImageAnchor`，不读 blob；
2. 否则 `filename == "__ct_special.tex"` ⇒ `ImageLatex`，文本为 LaTeX 源码原文，**不 base64、不查 blob 文件**；
3. 否则 `filename` 非空 ⇒ `ImageEmbFile`；
4. 否则 ⇒ `ImagePng`。

### 4.2 多文件 blob 定位（上游 `read_blob`，[S] 570–613）

对归属节点目录 `dir_path`（层级路径 `<root>/<ancestors>/<id>/`）与属性 `sha256sum`：

1. **哈希校验**：`sha256sum` 长度必须为 64，且全部字符属于 `0–9`、`a–f`、`A–F`（大小写 hex 均合法）；否则 `InvalidSha256`。
2. **目录校验**：`dir_path` 不得是符号链接，且必须为目录；否则 `UnsafeBlob`。
3. **候选文件名**（仅在该节点目录的直接条目内枚举）：
   - 精确等于 `sha256sum`；或
   - 长度大于哈希长度、以 `sha256sum` 为前缀、且哈希位置紧接字符为 `.`（即 `sha256sum + "." + ext`，如 `<hash>.png` / `<hash>.txt`）。
   - 不匹配的条目跳过；`hash + "extra.txt"` 这类哈希后无点号的命名不匹配（上游测试 `nonExtSuffixBlob` 用例，[T] tests_filesystem 417–419、426）。
4. **文件类型与越界校验**（逐候选）：
   - 符号链接 ⇒ 该候选拒绝（上游 `FILE_TEST_IS_SYMLINK` 拒绝）；
   - 不是普通文件（目录/FIFO/…）⇒ 该候选拒绝；
   - `fs::canonicalize(filepath)` 的父目录必须等于 `fs::canonicalize(dir_path)`；越界 ⇒ 该候选拒绝。
5. **读取**：命中合规普通文件后读入全部字节，替换 `ImagePng.png` / `EmbeddedFile.blob`。错误归类：有匹配条目但全部因符号链接/非普通文件/越界被拒 ⇒ `UnsafeBlob`；目录内无任何匹配条目 ⇒ `MissingBlob`。
6. 哈希命名与写出期约定一致：写出时 blob 文件名 = SHA-256(blob) + 扩展名（`save_blob`，[S] 527–545）；读取侧不校验磁盘文件内容哈希与文件名一致（上游亦不校验；T1.7 truth 侧按 `sha256 + byte_len` 归一化比对）。

### 4.3 `sha256sum` 缺失 / 为空 / 文本非空的处理

| 情形 | T1.6 行为 |
| --- | --- |
| `sha256sum` 非空，命中合规 blob | 读文件字节为 blob（§4.2） |
| `sha256sum` 非空，但哈希非法 / 未命中 / 符号链接 / 越界 / 非普通文件 | 返回明确错误（`InvalidSha256` / `MissingBlob` / `UnsafeBlob`），**不丢弃 widget、不降级为空 blob**（§8.2） |
| `sha256sum` 为空，`filename` 非空（旧多文件） | 不按文件名回查磁盘；按 ctd 既有内联 base64 语义解析文本内容（去空白后严格解码；空文本 ⇒ 空 blob） |
| `sha256sum` 为空，`filename` 为空 | 同上；文本为空 ⇒ 空 `Vec`，不报错（对齐 ctd-schema §2 base64 空值口径） |
| `filename == "__ct_special.tex"` | LaTeX 内联文本；不查 blob、不 base64 |

> 上游备注：多文件下 `filename` 非空而 `sha256sum` 为空时，上游认为“文件名在磁盘上恒定”而不读 blob（[S] 754–760）；T1.6 不实现按文件名的磁盘回查（§8.6）。

### 4.4 其他对象字段

- `EmbeddedFile.file_name` 保留 XML `filename` 原文；读取期不做 `sanitize_filename`（ctd-schema §0 差异 5；消毒责任在提取/导出层）。
- `time` 属性缺失/非法 ⇒ 0；`ImagePng.link` 保留原始非空字符串；`justification` 缺失/未知 ⇒ `Left`。
- anchor 对象不读文本 blob；其 `state` 规则同 ctd-schema §4.4。

## 5. 畸形 XML header-only 兜底

### 5.1 触发条件

节点 `node.xml` XML 解析失败（语法错误、非法字符引用、未闭合标签等；fixture `SourCherry` 的 `&#55357;&#56384;` 是 UTF-16 代理半区码点，XML 1.0 禁止）。

### 5.2 上游兜底语义（`get_parser_header_only` + `replace_xml_body`，[S] 370–388、1950–1960）

1. 读入文件文本；T1.6 不做编码转码/ sanitize 重试（沿用 ctd-schema §0 差异 3：仅接受 UTF-8）。
2. 正则（DOTALL）：`(.*?<cherrytree>.*?<node.*?>).*(</node>.*?</cherrytree>.*?)`；用 `\1 + <rich_text>PARSING ERROR</rich_text> + \2` 替换正文，只保留 `<cherrytree>` 与 `<node ...>` 头部。
3. 解析替换后的缓冲；将该 `<node>` 的 `readonly` 强制置 `"1"`。
4. 保留头部属性（`name`/`unique_id`/`prog_lang`/时间戳等）；正文为单个纯文本槽 `PARSING ERROR`。

### 5.3 T1.6 冻结行为

- 解析失败 ⇒ 直接进入 §5.2 兜底；**不尝试**备份目录（`.before`、`~` 轮转目录）恢复，不把坏文件改名 `_BAD.xml`，不复制备份覆盖原文件（§8.3）。
- 兜底产出：节点 `is_readonly = true`；`NodeContent` 为单块无样式纯文本 `PARSING ERROR`；节点其他属性来自头部 XML。
- 若头部本身无法提取（无 `<cherrytree>`/`<node ...>` 开头），兜底解析失败 ⇒ `Xml` 错误（不静默产空文档）。
- 非 XML 层面的 IO 错误（文件不存在/不可读）不进入兜底，按 §6 报 `MissingNodeXml`/`Io`。

## 6. 错误矩阵

| 变体（建议名） | 触发条件 | 上游对照 |
| --- | --- | --- |
| `NotADirectory { path }` | 入口路径不存在或不是目录 | 同上游 `populate_treestore` 首检 |
| `MissingRootIndex { path }` | 根目录缺 `subnodes.lst`（或不可读） | 上游视为空树；T1.6 冻结为错误（§8.1） |
| `MissingNodeXml { node_id, path }` | 索引引用的节点目录不存在，或目录内缺/不可读 `node.xml` | 上游先搜备份再 header-only；T1.6 直接报错（§8.3） |
| `InvalidCsvToken { file, token }` | 子节点索引 token 非十进制、`<= 0`、空文件以外的空 token | 上游 `strtoll` 静默回退 0 |
| `DuplicateNodeId(id)` | 同一 `unique_id` 出现两次 | 上游整树解析后自动改号（§8.4） |
| `InvalidNodeId(id)` | `<node>` 缺 `unique_id` / 非正整数 | 同 ctd-schema |
| `MissingMaster { node_id, master_id }` | 共享节点引用的 master 不在树中 | 上游延迟 clone，缺失行为未显式报错 |
| `SharedMasterCycle(id)` | 共享链成环（含自指） | 同 ctd-schema 口径 |
| `InvalidSha256 { node_id, hash }` | `sha256sum` 非 64 位 hex | 上游 warn + 丢弃 widget |
| `MissingBlob { node_id, hash, dir }` | 哈希合法但节点目录内无任何匹配条目 | 上游 warn + 丢弃 widget |
| `UnsafeBlob { node_id, path, reason }` | 有匹配条目但为符号链接/非普通文件，或 canonicalize 后越出节点目录，被安全校验拒绝 | 上游 warn + 跳过/丢弃 |
| `Xml { .. }` | XML 语法错误且 header-only 兜底失败；根元素非 `<cherrytree>` 等 | 上游转码/sanitize 后重试 |
| `InvalidUtf8 { .. }` | 文件非合法 UTF-8 | 上游 `convert_if_not_utf8` 转码 |
| `Io { path, source }` | 文件读取/目录枚举失败 | 同上游 |
| `Core(CoreError)` | 树/书签模型构造不变量失败（`#[from]`） | — |

错误消息不回显输入整段原文，仅含诊断用 id、路径、短错误信息；`MultifileError: Error + Send + Sync + 'static`。

### 6.1 建议变体 → 实际变体归并映射（C1 F5）

上表第一列为 **spec 建议变体名**（按错误语义划分）；B1 实现的 `MultifileError` 实际枚举变体按下表归并。触发条件语义不变，仅枚举归属不同：

| spec 建议变体 | B1 实际变体 | 归并 / 触发条件说明 |
| --- | --- | --- |
| `Xml` | `NodeXmlParse` | XML 语法错误、根元素非 `<cherrytree>`、header-only 兜底失败；ctd `CtdError::Xml` / `InvalidRoot` 经适配层上抛后归并到 `NodeXmlParse` |
| `InvalidNodeId` | `NodeXmlParse` | `<node>` 缺 `unique_id` / 非正整数；经 ctd/core 上抛，归并进 `NodeXmlParse`，不单独保留变体 |
| `InvalidUtf8` | `Io` | 文件非合法 UTF-8；归并到 `Io`（文件读取/解码失败），不单独保留变体 |
| 其余变体（`NotADirectory` / `MissingRootIndex` / `MissingNodeXml` / `InvalidCsvToken` / `DuplicateNodeId` / `MissingMaster` / `SharedMasterCycle` / `InvalidSha256` / `MissingBlob` / `UnsafeBlob` / `Core`） | 与建议名一一对应 | 无归并；实际变体名可在对齐建议语义前提下自定，错误信息须保留节点 id / 路径上下文 |

> 备注：`NodeXmlParse` 对应建议表中的 `Xml`；`InvalidNodeId`、`InvalidUtf8` 不再作为独立枚举变体出现。下游 T1.7 真值/报告按触发条件语义归类，不依赖被归并的建议变体名。

## 7. 安全边界

### 7.1 符号链接与目录逃逸

- **节点目录**：递归前 `file_test(IS_SYMLINK)` 为真 ⇒ 拒绝（上游 `runtime_error: symbolic link node directory is not supported`，[S] 655–658）。
- **blob 文件**：见 §4.2 第 4 条；符号链接拒绝；`canonicalize` 父目录必须等于 canonical 后的节点目录；禁止 `..` 越界、禁止指向根目录之外的任意本地文件。
- **嵌入文件名**：读取模型保留原文；任何落盘提取/导出路径必须经 `sanitize_filename`（61fca359，ctd-schema §6.5），T1.6 不在读取期做路径拼接落盘。
- 上游 `is_safe_multifile_file`（[S] ct_image.cc 820–845）语义：canonical 后相对路径不得以 `..` 开头，逐级向上不得穿过符号链接，且必须为普通文件；T1.6 安全校验按此口径执行。

### 7.2 只读、不写盘、不碰备份/配置

- 加载器对源目录**只读**：不创建/修改/删除任何文件，不写 `.before`、`_BAD.xml`、临时副本或备份轮转目录。
- 不读写用户配置目录、备份目录；SourCherry 类坏文件直接 header-only 兜底，不尝试备份恢复（§5.3、§8.3）。
- 不引入 `unsafe`；不做网络/进程/ GUI 调用；blob 大小配额限制不在 T1.6（后续安全加固任务）。

### 7.3 不做的事

- 不解析/执行 LaTeX、不渲染图片、不校验 PNG 魔数；blob 原样进内存。
- 不修复重复 id、不重排节点、不补写索引文件。

## 8. 与上游有意差异（必须在 known-diffs 登记）

| # | 差异 | 上游行为 | T1.6 冻结行为 | 理由 |
| --- | --- | --- | --- | --- |
| 8.1 | 根 `subnodes.lst` 缺失 | `get_child_nodes_dirs` 返回空列表，打开空文档 | `MissingRootIndex` 错误 | 任务卡冻结；防止把“拷贝不完整/选错目录”误判为空文档 |
| 8.2 | 缺失/非法/不安全 blob | `_create_image_from_xml` 返回 nullptr，slot 中止并 warn，widget 丢弃（[S] 581–585、761–764） | `InvalidSha256`/`MissingBlob`/`UnsafeBlob` 硬错误 | 只读契约要求可复现、可诊断；不静默丢内容 |
| 8.3 | 备份恢复 | 解析失败后遍历 `.before`/`~` 备份目录 100 次，命中则复制回原文件并把坏文件改名 `_BAD.xml`（[S] 666–705） | 直接 header-only 兜底；无备份搜索、无写盘 | 只读加载器不写盘；备份/恢复归后续任务 |
| 8.4 | 重复节点 id | 整树解析后 `node_id_get()` 自动分配新 id（[S] 773–777） | `DuplicateNodeId` 错误 | 只读不修改输入；对齐 ctd-schema §0 差异 1 |
| 8.5 | CSV 数值解析 | token 含 `0x` 按 16 进制；空/非法 token 回退 0 | 严格十进制 i64；空白容忍；非法/`<=0`/重复报错 | 口径明确、可测；避免静默 0 污染树结构 |
| 8.6 | 无 sha256sum 的多文件嵌入文件 | 不读 blob，rawBlob 留空，UI 从 `pathLastMultiFile` 按文件名读回（[S] 746–771） | 仅按内联 base64 语义解析文本；不按文件名回查磁盘 | 读取期不做磁盘文件名猜测；旧 fixture 若缺 blob 则为空 blob |
| 8.7 | 编码/坏 XML 恢复 | `convert_if_not_utf8` 转码 + sanitize 后重试 safe_parse | 仅 UTF-8；解析失败走 §5 header-only 兜底 | 沿用 T1.3 决策（ctd-schema §0 差异 3） |
| 8.8 | 写出 | 全量 save/export/备份轮转 | 不实现任何多文件写出（T2.3） | 任务边界 |

## 9. Fixture 事实与具体测试向量

### 9.1 `test_папка`（10 节点；共享 10↔5）

**索引文件**

| 文件 | 内容 |
| --- | --- |
| `subnodes.lst` | `1,2,4,10,5` |
| `bookmarks.lst` | `1,2` |
| `2/subnodes.lst` | `3,6,7` |
| `2/6/subnodes.lst` | `8,9` |

**树顺序（前序）**：`1, 2[3, 6[8, 9], 7], 4, 10, 5`，共 10 个真实节点。

**书签**：`[(NodeId(1), seq 1), (NodeId(2), seq 2)]`。

**共享关系**：节点 `10` 的 XML 为 `<node unique_id="10" master_id="5"/>`（空元素）；master 为节点 5，且 10 在根索引中先于 5 出现（forward ref）。加载后节点 10 的 `NodeData`/`NodeContent` 必须与节点 5 逐字段相同；`10.shared_master_id == Some(5)`；节点 5 自身非共享。

**节点 5 锚定对象（XML 文档顺序；raw offset 为 GTK buffer offset，归一化按 ctd-schema §4.4.1 扣除此前锚点占位）**：

| # | 类型 | raw `char_offset` | prior anchors | 归一化 offset | 关键事实 |
| --- | --- | --- | --- | --- | --- |
| 1 | CodeBox | 28 | 0 | 28 | `syntax_highlighting="python"`；`frame_width=297`、`frame_height=50`、`width_in_pixels=1`、`highlight_brackets=1`、`show_line_numbers=0`；文本 `def test_function:\n    print "hi there йцукенгшщз"` |
| 2 | ImageAnchor | 39 | 1 | 38 | anchor 名 `йцукенгшщз`（非 header 正则，state=None） |
| 3 | TableHeavy | 49 | 2 | 47 | `col_min=60`、`col_max=60`、`col_widths=105,75`；3 行 2 列 |
| 4 | TableLight | 51 | 3 | 48 | `is_light="1"`；同表结构 |
| 5 | ImagePng | 61 | 4 | 57 | `link="webs http://www.ansa.it"`；blob 见下 |
| 6 | ImageEmbFile | 79 | 5 | 74 | `filename="йцукенгшщз.txt"`、`time=1565442560`；blob 见下 |
| 7 | ImageLatex | 98 | 6 | 92 | `filename="__ct_special.tex"`；文本 `\documentclass{article}\n\pagestyle{empty}\n\begin{document}\n$a^2+b^2=c^2$\n\end{document}` |

**节点 5 目录内 blob（`test_папка/5/`）**：

| 文件名（= sha256） | 大小（字节） | 内容/校验 |
| --- | --- | --- |
| `5fca3acaf280d30c46d74bf1a281324ceda43272ddad16942010a1cbfcda3107.png` | 2870 | PNG；文件字节 SHA-256 与文件名一致 |
| `e3e7946d63c8627b1d0633cd03b18493166ddd2c0fa1b8b17bc7c590abaa8bcb.txt` | 21 | UTF-8 文本 `йцукенгшщз\n`（字节 `d0 b9 d1 86 d1 83 d0 ba d0 b5 d0 bd d0 b3 d1 88 d1 89 d0 b7 0a`）；文件 SHA-256 与文件名一致；等价 base64 `0LnRhtGD0LrQtdC90LPRiNGJ0LcK` |

**其他节点事实**：

- 节点 1：`name="йцукенгшщз"`、`prog_lang="plain-text"`、`tags="йцукенгшщз"`、`ts_creation=1564836930`。
- 节点 2：`custom-colors`，含 fill/center/right 对齐、heavy/italic/underline/strikethrough、h1–h6/small/sup/sub、indent 1/2、monospace、foreground `#ffff00000000`、background `#e6e6e6e6fafa`。
- 节点 4：`readonly=1`、`custom_icon_id=45`、`is_bold=1`、`foreground="#ff0000"`、`tags="ciao"`。
- 节点 6：`nosearch_me=1`、`nosearch_ch=1`；节点 8 `nosearch_me=1`；节点 9 `nosearch_ch=1`。
- 节点 3/7/8/9：代码类纯文本节点（c / python3 / html / xml）。

**断言清单（单测）**：10 节点；树顺序如上；bookmarks `[1,2]`；节点 10 与节点 5 的 data/content 相同；节点 5 七个锚点的类型/偏移/字段如上；两个 blob 字节与磁盘文件一致、SHA-256 与文件名一致。

### 9.2 `SourCherry`（1 节点；畸形 XML 兜底）

**索引**：`subnodes.lst` = `113`；无 `bookmarks.lst`。

**节点**：`113/node.xml`，头部 `name="ChatGPT" unique_id="113" master_id="0" prog_lang="custom-colors" ... ts_creation=1761266669 ts_lastsave=1761266669`；正文含 `&#55357;&#56384;`（代理半区码点），XML 解析失败。

**兜底断言**：

- 恰好 1 个节点；`name="ChatGPT"`、`unique_id=113`；`is_readonly == true`；
- 正文纯文本为 `PARSING ERROR`（单块无样式）；
- 上游 txt 导出预期：`# ChatGPT\nPARSING ERROR\n\n`（[S] tests_exports 138）。

### 9.3 负向用例（`tempfile::tempdir()` 构造，仅测试；生产加载器不写盘）

缺根 `subnodes.lst`；入口非目录；节点目录缺 `node.xml`；节点目录为符号链接；非法 sha256（短串/非 hex）；blob 缺失；blob 为符号链接；blob canonicalize 越界；共享 master 缺失；共享环；`subnodes.lst` 非法 token / 重复 id。

## 10. 下游约束

### 10.1 T1.7 compare 真值 walker

- 真值侧独立目录 walker：自己读根/子目录 `subnodes.lst`、`bookmarks.lst`、`<id>/node.xml`，按 §4 定位 blob；**不调用** `ct-storage::multifile` 读取器（沿用 T1.3 truth 独立性，ctd-schema §5）。
- canonical `storage_kind="multifile"`；`source_sha256` 为各文件 `path\0sha256` 规范列表的哈希（排序规则固定，canonical-dump §1）。
- 共享节点去重口径同 ctd-schema §5：anchors 只在非共享 master 节点计数；共享 clone 不再重复计入 codeboxes/grids/images。
- 二进制对象统一表示 `{sha256, byte_len}`；anchor 对象无 blob；`SourCherry` 真值按 §5.3 冻结的 header-only `PARSING ERROR` + `readonly=1` 语义构造。
- 多文件 fixture 发现规则：根含 `subnodes.lst` 的目录；`KeepNote`/`ZimWiki` 等导入素材目录不纳入。

### 10.2 T2.3 多文件写出

- 布局/常量/CSV 顺序/blob 命名（SHA-256 + 扩展名）必须与 §1、§2、§4.2 对齐，保证往返可读。
- 写出时 `char_offset` 逆变换：第 k 个锚定对象 XML offset = 归一化 offset + k（ctd-schema §4.4.1 下游约束）。
- 备份/`.before`/`~` 轮转、坏文件改名恢复属于写出期职责，T1.6 不预定义语义。
- 嵌入文件名落盘前必须 `sanitize_filename`；`filename` 原文仍在模型中保留。

### 10.3 与其他读取器的边界

- 不改 `ctd/**`、`ctb/**`、`crypt/**`、`ct-core/**`、`ct-format/**`、`ct-testkit/**`；不修改 fixtures。
- 节点 XML 解析复用 `ctd::parse_ctd_str`；若 ctd 侧后续调整 offset 归一化/分类顺序，本文件 §3、§4 自动跟随，差异须回写 ctd-schema。
