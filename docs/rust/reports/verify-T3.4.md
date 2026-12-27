# T3.4 验证记录 — PDF 导出后端（B 实现，待独立复审）

- 结论：**B 实现完成，本地门禁全绿；poppler/pypdf 外部核验通过**。ct-export 14 个 PDF 用例 + 全量 workspace 测试 + fmt/clippy/check.sh 全绿；5 个 fixture PDF 结构/链接/图片/文本覆盖与 oracle 矩阵对照完成，唯一结构差异为内嵌文件附件图标未绘制（KD-PDF-04）与 MULTI 分页多 1 页（KD-PDF-01/02）。独立复审与 A0 合并由 organizer 后续安排。
- 被验分支：`agent/T3.4`（基线 `reimpl @ 4827313f`；B commit hash 见 `git log`）。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27。
- 复核范围：`crates/ct-export/src/pdf.rs`、`crates/ct-export/src/lib.rs`（仅 `pub mod pdf;`）；未改 ct-core/ct-format/ct-storage/ct-testkit、fixtures、scripts、`status.json`、`known-diffs.md`、其他 crate。

## 1. 写域与合规

- `git status --porcelain`：`M crates/ct-export/src/lib.rs`（diff 仅 +`pub mod pdf;`）、`?? crates/ct-export/src/pdf.rs`、本批文档；提交前以 `git diff --name-only` 复核白名单。
- 生产依赖：无新增；`Cargo.toml`/`Cargo.lock` 零改动（printpdf 由 A0 预置）。
- `unsafe`：`#![forbid(unsafe_code)]` 保留；生产代码无 `unsafe`；`expect`/`unwrap`/`panic!`/`unreachable!` 仅存在于 `#[cfg(test)]` 测试模块；生产路径三个资源 map 缺失分支转为 `Renderer` 错误，活动页队列经 `ensure_page` 保证非空。
- 未读环境变量、系统时钟、`/home`、`out/` 或上游源码树；渲染纯函数不调存储读取（加载仅测试侧经 `ct-storage` 加载 fixture）。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-export --offline --locked` | 0 | **69 passed, 0 failed, 0 ignored**（其中 pdf.rs 14 个） |
| 2 | `cargo test --workspace --offline --locked` | 0 | **511 passed, 0 failed** |
| 3 | `cargo fmt --check` | 0 | OK |
| 4 | `cargo clippy -p ct-export --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error |
| 5 | `bash scripts/check.sh` | 0 | 依赖守卫/unsafe 守卫/fmt/clippy/workspace 测试全绿；`[check] all checks passed` |

`pdf.rs` 用例清单（14 个，`mod tests`）：

```
sanitize_filename_follows_upstream_rules
uri_escape_matches_oracle_truth
file_uri_prefixes_absolute_paths
empty_document_produces_single_page_pdf
deterministic_export_sha256_matches
invalid_options_are_rejected
existing_target_without_overwrite_is_rejected
regular_file_parent_is_rejected
fixture_exports_without_panic_and_reports_counts
encrypted_and_multifile_fixtures_export
unicode_link_fixture_uris_match_oracle
node_with_blocks_and_anchor_renders_text
error_is_clone_send_sync_static
io_error_conversion_keeps_clone
```

## 3. 外部结构核验（poppler 22.02.0 + pypdf 5.9.0）

核验方式：throwaway harness（提交前已删除）将 5 个 fixture 各导出两份到 `/tmp/ct-t34-out/a`、`/tmp/ct-t34-out/b`（确定性比对）；`pdfinfo`/`pdffonts`/`pdftotext -layout`/`pdfimages` + pypdf 遍历 `/Annots` 与 `/XObject`。

### 3.1 与 oracle 矩阵对照（spec §4.3）

| Fixture | 口径 | 页数 | 链接注释（URI / 内部目标） | 图片 XObject | 字节数 |
| --- | --- | --- | --- | --- | --- |
| `test_документ.ctd` | oracle | 3 | 10（6 URI / 4 命名 Dest） | 6 | 56 491 |
| `test_документ.ctd` | Rust | 3 | 10（6 URI / 4 GoTo） | 4 | 6 504 324 |
| `mimetype_ctb.ctb` | oracle | 2 | 5（3 URI / 2 命名 Dest） | 2 | 38 144 |
| `mimetype_ctb.ctb` | Rust | 2 | 5（3 URI / 2 GoTo） | 1 | 6 498 922 |
| `MULTI_NODE_TEST_FIXTURE.ctd` | oracle | 37 | 3（3 URI / 0） | 2 | 68 307 |
| `MULTI_NODE_TEST_FIXTURE.ctd` | Rust | 38 | 3（3 URI / 0） | 2 | 6 534 650 |
| `test_pdf_unicode_link.ctd` | oracle | 1 | 4（4 URI / 0） | 0 | 9 251 |
| `test_pdf_unicode_link.ctd` | Rust | 1 | 4（4 URI / 0） | 0 | 6 290 167 |
| `7zr.ctz`（口令 `7zr`） | oracle | 1 | 0（0 / 0） | 0 | 5 835 |
| `7zr.ctz`（口令 `7zr`） | Rust | 1 | 0（0 / 0） | 0 | 6 289 058 |

- 链接总数与 oracle 对齐；**内部节点链接机制差异**：oracle 用注释级 `/Dest` 命名目标（`n.<node_id>.<anchor>`，无锚点 `n.<node_id>`）；本实现用 `/A /GoTo` 指向目标页对象（spec §3.4 允许内部 GoTo 目标/命名目标两种）。未注册文档级命名目标目录；目标页引用有效（无 Null 对象、无 `Bad annotation destination`）。

- 页数/链接总数与 oracle 对齐；`test_pdf_unicode_link.ctd` 1 页、4 条 `/URI` 与上游真值逐串一致（见 §3.3）。
- 图片差异：Rust 少 2 个（test_doc 4 vs 6、mimetype 1 vs 2），差值恰为上游为每个 `ImageEmbFile` 绘制的内置附件图标占位；Rust 仅输出文件名标签（KD-PDF-04）。`ImagePng`/`ImageLatex` 占位图不丢。
- MULTI 多 1 页：printpdf 字体/行距度量与上游 Pango 不同导致的分页差（KD-PDF-01/02）；文本/链接/图片结构完整，非丢内容。
- 字节数差异：Rust 整字体嵌入（KD-PDF-06），单份 PDF 约 6.3–6.5 MB；oracle 子集嵌入约 6–68 KB。体积差异不影响结构/文本/链接验收。

### 3.2 结构健康

- 5 份产物均含 `%%EOF`；`pdfinfo` 页面尺寸 `595.276 × 841.89 pt (A4)`；pypdf `PdfReader` 解析 0 致命错误；poppler `pdftotext` 无 `Bad annotation destination` / 编码告警。
- 产物字节内不含 `non_supported_encoding`；无墙钟时间戳、无源文档绝对路径（确定性双跑字节一致，见 §3.4）。
- 内部 Node 链接：GoTo 目标页码落在有效页范围（修复了节点页码 off-by-one：标题槽记录当前活动页而非 `page_count()+1`）；无 Null 目标对象。

### 3.3 链接 URI 真值（`test_pdf_unicode_link.ctd`）

pypdf 提取的 4 条 `/URI`（与单测 `unicode_link_fixture_uris_match_oracle` 断言一致）：

```
D:%5Cfoo%5Cbar%20%28r%C3%A9sum%C3%A9%29.txt
C:%5Cfoo%5Cbar%20%28r%C3%A9sum%C3%A9%29.txt
C:%5Cfoo%5Ca%23b%26c%27d%25.txt
relative%5Cr%C3%A9sum%C3%A9.txt
```

- 绝对路径保留盘符/反斜杠转义；`# & ' %` 与空格/拉丁重音按 `%XX` 大写转义；相对路径不补 `file://`（KD-PDF-05，按 oracle 真值）。
- Web 链接原样透传；File/Fold 绝对路径（`/` 开头）补 `file://`。

### 3.4 文本覆盖（spec §7.4 文本层）

`pdftotext -layout` 抽取文本非空白字符与 `Document.plain_text()` 侧车逐字符比对（多重集合子集口径）：

| Fixture | 期望非空白字符 | 覆盖率 | 缺失字符 |
| --- | --- | --- | --- |
| `test_документ.ctd` | 536 | 1.0000 | — |
| `mimetype_ctb.ctb` | 243 | 1.0000 | — |
| `MULTI_NODE_TEST_FIXTURE.ctd` | 23 111 | 1.0000 | — |
| `test_pdf_unicode_link.ctd` | 82 | 1.0000 | — |
| `7zr.ctz` | 11 | 1.0000 | — |

- 西里尔 `йцукенгшщз` 等非 ASCII 字符在抽取文本中保留；无乱码/缺字。
- 代码框/表格文本随节点 `plain_text()` 一并覆盖；行内空白/换行与上游可能不同（KD-PDF-01），字符集合不丢。

### 3.5 字体（本机实测命中）

| 槽位 | 候选顺序（spec §7.2） | 实际命中 | pdffonts |
| --- | --- | --- | --- |
| F1 正文 | WQY Zen Hei ttc face0 → Noto Sans CJK ttc face0 → 内置 Helvetica | `/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc` face 0 | CID TrueType, Identity-H, emb=yes, sub=no, uni=yes |
| F2 等宽 | DejaVuSansMono ttf face0 → DejaVuSans ttf face0 → 内置 Courier | `/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf` face 0 | CID TrueType, Identity-H, emb=yes, sub=no, uni=yes |

- 候选文件缺失时回退内置字体；解析失败上抛 `Renderer`，不 panic。
- `sub=no`：未启用 printpdf `text_layout` 特性，`ParsedFont` 不能子集化，整字体嵌入（KD-PDF-06）。
- 上游 oracle 基线为 WQY Zen Hei + DejaVuSansMono 子集嵌入（`sub=yes`）；字体族对齐，子集化差异见 KD-PDF-06。

### 3.6 确定性

- 5 个 fixture 在 `/tmp/ct-t34-out/a` 与 `/tmp/ct-t34-out/b` 各导出一次，SHA-256 两两一致（字节级相同）。
- 资源 id 固定命名（`F1/F2/X{n}`）；trailer `/ID` 替换为等长固定常量；`Producer/Creator/Title` 固定常量；无墙钟时间戳/随机数/绝对路径。

## 4. 规格 / 实现对照抽查

| 检查项 | spec | 实现位置 | 实测 |
| --- | --- | --- | --- |
| 选项默认值 | §1.2 | `PdfExportOptions::default` | roots=None、include_subnodes=true、include_node_name=true、new_node_page=false、overwrite=false、basename="" |
| basename/root 校验 | §1.6 | `export_pdf` | 空 basename、含 `/`/`\` → `InvalidOptions`；roots 含缺失 id → `InvalidOptions` |
| 输出父级校验 | §1.6/§2.3 | `export_pdf` | 父级分量普通文件 → `InvalidOutputPath`；`create_dir_all` 逐级创建 |
| 覆盖语义 | §2.3 | `export_pdf` | `overwrite=false` 已存在 → `InvalidOutputPath`，无 `002` 后缀；`overwrite=true` 截断重写 |
| 文件名消毒 | §2.1 | `sanitize_filename`/`truncate_tail` | 规则与 HTML 导出同口径；142 UTF-16 码元上限保尾 |
| 页面几何 | §3.1 | `PdfPage::new(Mm(210), Mm(297), ops)` | A4 纵向 595.276×841.89 pt；页脚 `n/N` 灰色居中 |
| 链接解析 | §3.4 | `resolve_link`/`file_uri`/`uri_escape` | Webs 原样；File/Fold 绝对路径补 `file://`、相对裸转义；Node 命中 GoTo、缺失降级纯文本；Unknown 不注释 |
| 图片解码 | §3.5/§7.3 | `decode_image`/`flatten_white` | RGBA8/BGRA8/RG8 合成白底；`ImagePng`/`ImageLatex` 注册 XObject；`ImageAnchor` 不可见 |
| 代码框/表格 | §3.5/§7.3 | `render_codebox`/`render_table` | 等宽带框；末行表头；单元格折行；逐行换页继续，文本不丢 |
| 内嵌文件 | §3.5 | `render_emb_file` | 仅消毒文件名标签行；blob 不入 PDF；不画图标、不挂 File 注释（KD-PDF-04，按 oracle 真值） |
| 错误契约 | §1.6 | `PdfExportError` + 手动 `From<io::Error>` | `Clone + Send + Sync + 'static`；Io 分支 `Arc<io::Error>`；`error_is_clone_send_sync_static`/`io_error_conversion_keeps_clone` 固化 |
| 可复现性 | §4.4 | 导出流程 | 两次导出字节一致；无墙钟/随机数/绝对路径 |

## 5. 残留风险 / 已登记偏离

| # | 项目 | 状态 / 处置 |
| --- | --- | --- |
| KD-PDF-01 | 行内空白/换行与上游度量不同 | printpdf 字体/空白度量异于 Pango；允许行内空白/换行差异，字符集合不丢（覆盖率 1.0）。待 AH 确认登记 KD。 |
| KD-PDF-02 | 代码框/表格未做行内/单元格二分切分 | 实现为逐行/逐行 `reserve` 换页；超高行整体跳下一页，行内不分裂。上游二分切分算法待 fixture 触发后补。 |
| KD-PDF-03 | RTL/双向未实现 | 按 LTR 单向排版；无方向探测/行内切换。当前 fixtures 未触发；待方向字段/工具落地。 |
| KD-PDF-04 | 内嵌文件附件图标未绘制 | 上游画内置 48×48 人形/文档图标占位；Rust 仅文件名标签。缺图标资产；图片计数少 2（test_doc/mimetype 各 1）。 |
| KD-PDF-05 | File/Fold 相对路径 URI 不补 `file://` | 按 oracle 真值实现；spec §3.4 早期“`file://` + 转义路径”措辞已在 §5.4 回填。 |
| KD-PDF-06 | 字体整字体嵌入 | 未启用 `text_layout` 特性，不能子集化；`subset_fonts=false`，产物约 6.3–6.5 MB/份。瘦身待后续评估 `text_layout` 或换子集方案。 |
| OBS-1 | `Unsupported` 变体 | 冻结契约保留；当前模型锚点类型均有渲染路径，无生产分支触发。 |
| OBS-2 | 子树导出 `roots`/`include_subnodes` | API 落地；fixture 矩阵未逐一覆盖子树用例，合成用例覆盖缺失/非法 root。 |
| OBS-3 | 加粗/斜体无独立字体变体 | 候选环境无可用粗/斜 CJK 字体，且 printpdf Op 未暴露文本描边/合成粗体；`weight=heavy`/`italic` 回退常规正文字体，节点标题同为 19pt 常规字重；文本不丢、抽取不缺。spec §7.2 允许不逐像素对齐。链接文本蓝色 + 下划线已按上游口径绘制。 |

## 6. 未决项 / 待 AH 拍板

- KD-PDF-01…06 是否登记入 `docs/rust/spec/known-diffs.md`（本轮按写域禁令未改该文件）。
- spec §3.5“EmbFile 标签挂 File 链接注释”与 oracle 实测（不挂注释）口径冲突：实现按 oracle 真值，spec §5.4 已回填；请 AH 确认以哪一方为准。
- 字体子集化：是否后续任务评估启用 printpdf `text_layout` 特性（引入 azul-layout 依赖）以瘦身 CJK 产物。

## 7. 复审要点（spec §10）

1. API 签名/字段/错误类型与 spec §1 对齐；私有函数不外泄；测试/harness 只消费公开入口与报告字段。
2. 链接/图片/表格/代码框结构与 §3.4/§3.5 一致；URI 转义对齐 `test_pdf_unicode_link.ctd` 真值；文本覆盖率 1.0。
3. 路径安全：basename/内嵌文件名/节点名全部消毒；落盘 rel_path 无 `..`/绝对分量；blob 不写磁盘。
4. 边界：未改 html/txt/core/format/storage/fixtures/scripts/status/known-diffs；无 unsafe、无新依赖、无 env/时钟/HOME 读取。
5. 可复现：两次导出字节一致；产物无时间戳/绝对路径/随机数。

- **复审结论：（待独立复审回填）**
- 独立复跑命令：`export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true`；`cargo test -p ct-export --offline --locked`；`cargo test --workspace --offline --locked`；`cargo fmt --check`；`cargo clippy -p ct-export --all-targets --offline --locked -- -D warnings`；`bash scripts/check.sh`。
