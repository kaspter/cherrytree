# Spike：PDF 导出/打印排版路线与中文字体可行性（T3.4，A 阶段）

- 日期：2026-12-27
- 状态：**A 阶段定稿；2026-12-27 AH 已选定 P2 `printpdf 0.14.0`（见 `decisions.md` D7、`spec/pdf-export.md` §7）**。本文件记录路线对比与原始实验；实现口径以 spec §7 为准。
- 关联任务：T3.4（`crates/ct-export/src/pdf*.rs`、本文件）；上游基线 `giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4 时代）。
- 输出目录：全部实验产物落在 `/tmp/ct-t34-spike/` 与 `/tmp/ct-t34-oracle/`，不入库。

## 0. 结论先行

1. **推荐主路线（P1）**：`cairo-rs 0.22.11` + `pango 0.22.9` + `pangocairo 0.22.9`，链接系统库（cairo 1.16.0 / pango 1.50.6 / pangocairo 1.50.6 / glib 2.72.4，本机已装），**不引 GTK**。该路线与上游 `CtExport2Pango → CtPrint`（Pango 排版 + Cairo 绘制到 PDF 表面）同构，文本测量/换行/整形/回退由 Pango 承担，分页与表格/代码框切分沿用上游已取证的算法口径。
2. **备选路线（P2，AH 批准后启用）**：纯 Rust `printpdf 0.14.0`（含自带 azul-layout 排版与 allsorts 字体解析，许可证 `MIT AND BSD-3-Clause`）；仅在 P1 系统绑定构建被否决或链接验证失败时回退。
3. **不采用**：`typst 0.15.1`（全量排版引擎，MPL-2.0，作为库嵌入富文本 PDF 后端体量/适配成本不匹配）；**不全量手写 PDF**（结构与内嵌子集 CID 字体已被实验证明可行，但字形度量/换行/双向/表格/代码框切分在 `ct-export` 现有依赖集内无任何字体度量库可复用，风险不接受）。
4. **阻塞条件**：P1/P2 均需 AH 按 §8.2 依赖流程批准并在 B 阶段写入 `Cargo.toml`/`Cargo.lock`；批准前 T3.4 B 实现保持 `blocked`。当前 `ct-export` 锁定依赖集（`base64/ct-core/ct-format/ct-storage/quick-xml/sha2/thiserror`）内不存在任何 PDF 写入、字体解析或文本排版 crate（§4.4 实测）。
5. 验收口径不受路线影响：产出 PDF 必须能被 `pdftotext`（poppler 22.02.0）抽取，文本/链接注释/图片 XObject 结构与 oracle 对齐；**版式不做逐像素要求**（`REIMPLEMENTATION_PLAN.md` §10.4 T3.4）。

## 1. 上游 PDF 管线取证 [S]

### 1.1 源码结构（只读 `out/oracle-src/src/ct/`）

- `ct_export2pdf.h/.cc` 单文件内实现三个类：`CtExport2Pango`（把节点富文本转成槽序列 `CtPangoText/CtPangoLink/CtPangoDest/CtPangoWidget/CtPangoNewPage`）、`CtExport2Pdf`（树/子树/选节点/选区四种导出入口）、`CtPrint`（分页、绘制、Cairo 标注）。快照中不存在独立 `ct_print.cc`，`CtPrint` 实现位于 `ct_export2pdf.cc`（头文件 `ct_export2pdf.h:291–370`）。
- 上游排版链路：`CtExport2Pango::pango_get_from_treestore_node`（`ct_export2pdf.cc:48–85`）→ 槽序列；`CtPrint::_on_begin_print_text`（`:630–688`）逐槽 `_process_pango_text/_process_pango_image/_process_pango_codebox/_process_pango_table` 完成分页；`_on_draw_page_text`（`:705–781`）经 Cairo 绘制到 `Gtk::PrintOperation` 导出的 PDF 表面。
- 页面与字体默认值（`ct_config.h:213–222`、`ct_const.h:74–77`）：富文本 `Sans 11`、纯文本 `Sans 11`、代码 `Monospace 11`；`fallbackFontFamily{"Sans"}`；页面默认 `iso_a4`（`ct_export2pdf.cc:557`）；底部页码 `n/N` 居中、`y = page_height + 17`（`:711–719`）。
- 导出入口落盘（`ct_actions_export.cc:195–256`）：headless 自动路径输出 `<export_dir>/<storage_file_name>.pdf`；`overwrite=false` 且目标已存在 → **直接停止，不做 `_PDF002` 递增后缀**（与 HTML 导出的 `_HTML002` 语义不同，`ct_actions_export.cc:246–250`）。
- `CtExportOptions`（`ct_types.h:330–339`）中被 PDF 消费的只有 `include_node_name{true}`、`new_node_page{false}`；`index_in_page/single_file/subfolders/exclude_node_id/include_empty_parents` 不被 PDF 导出器读取。节点间分隔：`new_node_page=true` 插 `CtPangoNewPage`，否则插 3 个换行槽（`ct_export2pdf.cc:442–451, 494–497`）。
- 链接转 PDF 动作（`ct_export2pdf.cc:345–380`）：`Webs` → `uri='<escaped url>'`；`File/Fold` → 绝对路径 `filename_to_uri` 后 `'` 转 `%27`，相对路径 `uri_escape_string(path, "/:", false)`；`Node` → `dest='n.<node_id>.<hash>'` 内部锚点；非法类型回退纯文本槽。PDF 注释最终由 Cairo `CAIRO_TAG_LINK` 写为 `/Annot /Subtype /Link /A << /S /URI /URI (...) >>`。
- 测试真值（`tests/tests_exports.cpp:148–165`）：PDF 非空、含 `%%EOF`；`test_pdf_unicode_link.ctd` 解压内容流后不得出现 `non_supported_encoding`，且必须保留 7 条 `/URI (...)` 链接注释（含反斜杠转义与百分号编码）。

### 1.2 oracle 产物结构实测 [T]

oracle 二进制（绝对路径，`scripts/oracle/cherrytree.sh` 经 `xvfb-run` 启动）：

```
/home/user/Doubao/chats/38461984709403650/cherrytree/out/oracle-src/build/cherrytree
```

矩阵（2026-12-27，`/tmp/ct-t34-oracle/`；`pdfinfo`/`pdffonts`/pypdf 5.9.0 实测）：

| Fixture | 页数 | 字节 | 链接注释 | 图片 XObject | 嵌入字体族 |
| --- | --- | --- | --- | --- | --- |
| `test_документ.ctb` | 3 | 56 491 | 10 | 6 | WenQuanYi Zen Hei、DejaVuSansMono(-Bold/BoldOblique)、CairoFont |
| `test_документ.ctd` | 3 | 56 491 | 10 | 6 | 同上 |
| `test_документ.ctx`（口令 `7zr`） | 3 | 56 491 | 10 | 6 | 同上 |
| `test_документ.ctz`（口令 `7zr`） | 3 | 56 491 | 10 | 6 | 同上 |
| `test_папка`（多文件目录） | 3 | 56 491 | 10 | 6 | 同上 |
| `mimetype_ctb.ctb` | 2 | 38 144 | 5 | 2 | 8 族 |
| `MULTI_NODE_TEST_FIXTURE.ctd` | 37 | 68 307 | 3 | 2 | 5 族（WQY Zen Hei、DejaVuSansMono(-Bold)、CairoFont） |
| `test_pdf_unicode_link.ctd` | 1 | 9 251 | 4 | 0 | WQY Zen Hei、CairoFont |
| `7zr.ctz`（口令 `7zr`） | 1 | 5 835 | 0 | 0 | 2 族 |

- 元数据：`Producer: cairo 1.16.0`，PDF 1.5，A4 `595.276 × 841.89 pt`；无 PDF 大纲/书签（`pypdf.PdfReader.outline` 长度 0）；`/CreationDate` 带墙钟时间（上游产物本身不可复现，Rust 侧可复现口径见 spec §5.4）。
- 字体：`pdffonts` 显示全部 `emb=yes sub=yes uni=yes`；拉丁槽用 WinAnsi 编码，CJK/西里尔槽用 `CID TrueType / Identity-H`（WenQuanYi Zen Hei）；代码槽 `DejaVu Sans Mono`。
- 图片：`/Resources/XObject` 下 `/Subtype /Image`，`DeviceRGB`/`DeviceGray`，8 bpc，`FlateDecode`；上游 LaTeX 回退位图为 48×48 占位（`ct_export2pdf.cc:751–753` 走 `get_image_for_print()`；本机 `dvipng` 缺失，回退路径与 HTML 导出一致）。
- 内容流抽样（`test_pdf_unicode_link.ctd.pdf`）：文本以 `BT /F<n> 1 Tf <Tm> [(..)kern]TJ ET` 排版；链接用 `/Link << /MCID n >> BDC … EMC` 标记内容 + 蓝色（`0 0 1 rg`）下划线矩形；链接文本与 `/URI` 注释一一对应。
- `pdftotext -layout` 抽取实测：`test_документ.ctb.pdf` 抽出西里尔文 `йцукенгшщз`、代码 `int main(int argc, char *argv[])` 与各级标题；`test_pdf_unicode_link.ctd.pdf` 抽出 4 条链接文本与页码 `1/1`。

## 2. 环境与工具实测 [T]

### 2.1 PDF 校验工具（poppler，系统预装）

| 工具 | 版本/状态 | 用途 |
| --- | --- | --- |
| `pdftotext` | 22.02.0（poppler） | 文本抽取核对（验收主命令） |
| `pdfinfo` | 22.02.0 | 页数/页面尺寸/PDF 版本/元数据 |
| `pdffonts` | 22.02.0 | 字体嵌入/子集/ToUnicode/编码核对 |
| `pdftoppm` | 22.02.0 | 栅格化人工走查（不做逐像素比对） |
| `pypdf`（Python 3.12） | 5.9.0 | 注释/XObject/内容流结构核对（仅 spike 脚本使用，非 Rust 依赖） |

### 2.2 系统字体（`fc-list`，CJK 可直接解析）

| 字体族 | 文件 | 大小 | 备注 |
| --- | --- | --- | --- |
| WenQuanYi Zen Hei（3 面：Regular/Mono/Sharp） | `/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc` | 16 791 251 B | TTC；oracle 实际命中的 CJK/西里尔正文字体 |
| Noto Sans CJK SC（JP/KR/HK/TC 等同 TTC 10 面） | `/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc` | 19 484 784 B | CFF/OTF 轮廓；整包嵌入体积不可接受，需子集 |
| Noto Serif CJK SC 系列 | `/usr/share/fonts/opentype/noto/NotoSerifCJK-*.ttc` | 同量级 | 备选衬线 |
| AR PL UMing/UKai、Droid Sans Fallback、Unifont | `/usr/share/fonts/truetype/arphic/` 等 | — | 回退兜底 |
| DejaVu Sans（Regular） | `/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf` | 757 076 B | 拉丁正文字体 |
| DejaVu Sans Mono | `/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf` | 340 712 B | 代码字体（oracle 实测命中） |

- `fc-list :lang=zh` 共 50+ 族；本机 `fontconfig` 可把 `Sans`/`Monospace` 族名解析到上述字体。
- **TTC 注意**：`wqy-zenhei.ttc` 与 Noto TTC 为多面集合；PDF `CIDFontType2 /FontFile2` 要求单面 TTF/OTF 字节，嵌入前必须按面抽取（实验 D 用 fontTools 取面 0；Rust 侧若走 P1 由 Pango/fontconfig 处理字体选择，应用层不直接拼字体文件）。

### 2.3 系统绘图/排版库（P1 链接目标，`ldconfig`/`pkg-config` 实测）

| 库 | 版本 | `.pc` |
| --- | --- | --- |
| glib-2.0 | 2.72.4 | `glib-2.0` |
| cairo | 1.16.0（含 `cairo-pdf`、`cairo-ft`、`cairo-fc` 后端） | `cairo` |
| pango | 1.50.6（`pangoft2`/`pangocairo`/`pangofc`） | `pango`、`pangocairo` |
| harfbuzz | 系统 `libharfbuzz.so.0`（含 ICU 形态） | `harfbuzz` |
| fontconfig / freetype2 | 预装 | `fontconfig`、`freetype2` |

## 3. 手写 PDF 结构实验（验证无三方字体库时的可达边界）[T]

实验脚本：`/tmp/ct-t34-spike/make_minimal_pdf.py`（A/B/C）、`exp_d_cjk.py`（D）、`exp_e_link_image.py`（E）。PDF 均手工拼对象/xref，等价于纯 Rust 标准库 + 既有 `base64/flate2 类` 手写器会产出的结构。

| 实验 | 内容 | 结果（命令实测） |
| --- | --- | --- |
| A | 标准 14 字体 `Helvetica`，拉丁文本 `Hello, ciao plain 123` | `pdffonts`：Type1/Standard/**未嵌入**；`pdftotext` 与 pypdf 均抽取 `Hello, ciao plain 123`；文件 608 B |
| B | 同一 Helvetica 槽塞入 UTF-8 CJK `你好 世界` | 抽取为乱码（poppler `‰¥‰ ‚`；pypdf 八进制/UTF-8 混排 mojibake）；**证明 WinAnsi 标准字体不能承载 CJK，必须内嵌 CID 字体 + ToUnicode** |
| C | 子集 DejaVuSans.ttf 作 `CIDFontType2 / Identity-H` + `Type0` + ToUnicode CMap（`beginbfchar`） | `pdffonts`：CID TrueType/Identity-H/**emb=yes uni=yes**；`pdftotext`、pypdf 均正确抽取 `Hello, ciao plain 123`；子集 14 字形后 17 490 B |
| D | 子集 `wqy-zenhei.ttc` 面 0 承载 `你好 世界 йцукенгшщз` | 同上结构；`pdftotext`、pypdf 抽取中文+西里尔全部正确；13 字形 5 201 B |
| E | 一页内含 `/Annot /Subtype /Link /A << /S /URI /URI (https://example.org/foo) >>` 与 4×4 DeviceRGB 图片 XObject（FlateDecode） | pypdf 读到注释 URI 与矩形、图片宽高/颜色空间；poppler 正常解析；1 050 B |

- 结构层结论：目录/页树/文本对象/链接注释/图片 XObject/内嵌子集 CID 字体 + ToUnicode，**纯手写均可达成可抽取 PDF**；实验 C/D 的 ToUnicode 映射子集 GID→Unicode，CIDToGIDMap `/Identity`。
- 手写路线未解决（也是拒绝全量手写的根因）：字形度量与换行断行、双向段落、字体回退族选择、表格/代码框跨页切分、标题/上下标/行距/缩进排版；当前 `ct-export` 锁定依赖内无 `ttf-parser/swash/read-fonts/fontdb` 等度量/整形库（§4.4），全部自写工作量与回归风险不可接受。

## 4. 候选渲染路线对比

### 4.1 P1：`cairo-rs 0.22.11` + `pango 0.22.9` + `pangocairo 0.22.9`（推荐）

- 版本取工作区 `[workspace.metadata.ct-dependency-baseline]` 已记录的 `cairo-rs = "=0.22.11"`、`pango = "=0.22.9"`；`pangocairo = 0.22.9`（稀疏索引 `index.crates.io` 可查三 crate 最新 0.22.11/0.22.9/0.22.9）。
- 系统绑定，经 `pkg-config`/`system-deps` 链接 §2.3 系统库；**不引入 GTK/gtk-sys**。Rust 侧不使用上游 `Gtk::PrintOperation`，直接创建 Cairo PDF 表面（`cairo::PdfSurface`），headless 无显示依赖（对齐上游 CLI 经 `xvfb-run` 即可导出的事实）。
- 排版能力：Pango `Layout` 承担槽内文本测量、单词/字符换行、整形、族回退；与上游 `CtPrint::_process_pango_text`（`ct_export2pdf.cc:783–908`）的 `LayoutLine` 宽高测量、行内 x 累积、跨页判断一一对应，规格可直接沿用其分页口径。
- 许可证：`cairo-rs`/`pango`/`pangocairo` Rust 绑定为 MIT OR Apache-2.0 系（**[O] B 阶段引入前由 C2 按 R7 复核 crate `LICENSE` 与 sys 绑定传递许可**）；系统库 cairo/pango 属 LGPL-2.1/MPL 系动态链接，不并入手二进制。
- 风险/待验：① 三个绑定在本机 Rust 工具链下 `cargo build -p ct-export` 链接通过（A 阶段不改 Cargo，留 B 闸门首验）；② glib 绑定随 `pango` 间接引入，需确认不拖入 GTK 符号；③ Pango 布局与上游 `Pango::SCALE`、`page_dpi_scale = dpi_x/72`（`ct_export2pdf.cc:651`）的换算口径需在规格固定。

### 4.2 P2：`printpdf 0.14.0`（纯 Rust 备选）

- 实测包体：`https://static.crates.io/crates/printpdf/printpdf-0.14.0.crate`（6.5 MB，HTTP 200）；`Cargo.toml` 许可证 `MIT AND BSD-3-Clause`，edition 2021，rust-version 1.88。
- 核心依赖（`printpdf-0.14.0/Cargo.toml`）：`allsorts-azul 0.17.4`（字体解析）、`azul-core/azul-css/azul-layout 0.0.24`（排版，经 `text_layout`/`html` 可选特性）、`lopdf 0.48.0`、`flate2 1.0.35`、`base64 0.23.1`、`encoding_rs 0.8`、`smallvec`、`image 0.25.2`（可选）、`rust-fontconfig 5.x`（可选，字体发现）、`xmlparser`（可选）。
- 能力面（仓库内 examples/tests）：TTF/OTF 嵌入与子集（`otf-font-subset`、`font_embedding`、`cid_encoding_e2e`、`cmap`）、多字体、阿拉伯整形、HTML/CSS 排版、分页、表格跨页、链接、图片、SVG（`svg2pdf`）、书签、PDF/A。
- 取舍：自包含、不链接系统 GTK/Pango；但排版内核是 azul-layout（CSS 盒模型），与上游 Pango 行内槽模型不同，表格/代码框/上下标/缩进的对齐需要二次适配；CJK 实际换行/分页质量在本环境未实测（列入 §6 [O]）。默认 `html` 特性会拉入排版引擎；若 B 选用，应裁剪特性，只保留底层字体嵌入 + 显式坐标放置能力。

### 4.3 P3：`typst 0.15.1`（不采用）

- 计划备选（`REIMPLEMENTATION_PLAN.md` §依赖表）；typst 为全量文档排版编译器（Markdown/typst 源码 → PDF），作为库嵌入既有富文本 IR 的后端需要把 `Document` 反向编译为 typst 源码/模型，适配面大；许可证 MPL-2.0（计划已标注，C2 复核）。体量与契合度均劣于 P1/P2，本轮排除。

### 4.4 P4：标准库手写 PDF（拒绝全量实现，仅保留结构积木）

- 现有 `ct-export` 锁定依赖 99 个 crate（`Cargo.lock` 实测），其中无 PDF 写入、无字体解析、无文本排版/度量 crate；`registry/cache` 离线快照 746 个 crate 中亦无 `printpdf/typst/cairo-rs/pango/pangocairo`（A 阶段不得改 `Cargo.toml`/`Cargo.lock`）。
- §3 实验证明结构可行，但排版/度量/整形/表格切分无现成积木；若 P1/P2 均被否决，应转 `blocked` 提报 AH，而不是在 `pdf*.rs` 内自写字体引擎。

## 5. 依赖提报（待 AH 批准，B 阶段写入 Cargo）

> 依据 `REIMPLEMENTATION_PLAN.md` §8.2：不擅自引入运行库；以下为最小集合，用途/许可/替代/体积一并提报。

| 候选 crate | 版本 | 用途 | 许可证（待 C2 复核） | 替代方案 | 体积/权重 |
| --- | --- | --- | --- | --- | --- |
| `cairo-rs` | 0.22.11 | PDF 表面、路径/图片/颜色绘制 | MIT OR Apache-2.0 [O] | P2 `printpdf` 自带图片/形状绘制 | 绑定薄；链系统 cairo |
| `pango` | 0.22.9 | 文本测量/换行/整形/字体回退 | MIT OR Apache-2.0 [O] | P2 azul-layout | 绑定薄；链系统 pango |
| `pangocairo` | 0.22.9 | Pango Layout → Cairo 表面桥接 | MIT OR Apache-2.0 [O] | 无（P1 内部配套） | 绑定薄 |
| （备选）`printpdf` | 0.14.0 | 纯 Rust PDF 写入 + 字体嵌入 + 可选排版 | MIT AND BSD-3-Clause | P1 系统绑定 | 拉入 azul-layout/allsorts/lopdf 等一串 crate |

- 网络可达性实测：稀疏索引 `https://index.crates.io/...` 返回版本 JSON；静态包 `https://static.crates.io/crates/<name>/<name>-<ver>.crate` HTTP 200（`crates.io/api/v1` Web API 403，不参与 cargo 解析）。新 crate 首次 `cargo fetch` 需联网；离线/CI 构建须预取缓存并以入库 `Cargo.lock` 锁定（计划 R13）。
- 不申请：GTK/gtk-sys、`gspell`、外部 `latex`/`dvipng` 子进程、PDF 栅格化工具链。

## 6. 未决项（[O]，B/C 回填，不在本阶段写成定论）

1. P1 三绑定在本机工具链的实际链接与编译结果（B 闸门首验；若链接失败转 P2 提报）。
2. P2 `printpdf` 在本环境的 CJK 换行/分页/表格跨页实测质量；若 AH 先批 P2，需补一轮最小可运行样例再定规格细节。
3. 字体子集策略：P1 由 Pango/Cairo 产出子集（oracle 实测 `sub=yes`）；应用层是否需要按文档字形集合二次裁剪，B 阶段按产物体积实测。
4. 内嵌图片编码：oracle XObject 为 FlateDecode RGB/Gray；源 PNG 透明通道（RGBA）在 PDF 表面的合成口径，B 阶段对照 `testimage.png`（120×62 RGBA）实测后回填 spec。
5. 代码框/表格跨页切分、嵌套列表、RTL 段落：上游算法在 `ct_export2pdf.cc:1018–1488`；现有 fixtures 触发面有限，规格先按 §1.1 已取证口径冻结，未触发分支留 [O]。

## 7. 复现命令清单

```bash
export PATH="$HOME/.cargo/bin:$PATH"
# oracle PDF 导出（口令 7zr 仅 .ctx/.ctz/.7zr.ctz）
bash scripts/oracle/cherrytree.sh crates/ct-testkit/fixtures/test_документ.ctb \
  --export_to_pdf_dir /tmp/ct-t34-oracle
bash scripts/oracle/cherrytree.sh crates/ct-testkit/fixtures/test_pdf_unicode_link.ctd \
  --export_to_pdf_dir /tmp/ct-t34-oracle
bash scripts/oracle/cherrytree.sh crates/ct-testkit/fixtures/7zr.ctz \
  --export_to_pdf_dir /tmp/ct-t34-oracle --password 7zr
# 结构核对
pdfinfo /tmp/ct-t34-oracle/test_документ.ctb.pdf
pdffonts /tmp/ct-t34-oracle/test_документ.ctb.pdf
pdftotext -layout /tmp/ct-t34-oracle/test_документ.ctb.pdf -
# 手写 PDF 实验
python3 /tmp/ct-t34-spike/make_minimal_pdf.py
python3 /tmp/ct-t34-spike/exp_d_cjk.py
python3 /tmp/ct-t34-spike/exp_e_link_image.py
pdffonts /tmp/ct-t34-spike/c_embedded_ttf.pdf
pdftotext -layout /tmp/ct-t34-spike/d_cjk_embedded.pdf -
# 上游源码取证（out/ 为 gitignored 抽取目录）
sed -n '1,120p'   out/oracle-src/src/ct/ct_export2pdf.h
sed -n '345,402p' out/oracle-src/src/ct/ct_export2pdf.cc
sed -n '630,908p' out/oracle-src/src/ct/ct_export2pdf.cc
sed -n '195,256p' out/oracle-src/src/ct/ct_actions_export.cc
sed -n '148,165p' out/oracle-src/tests/tests_exports.cpp
```
