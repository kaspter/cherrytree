# T3.3 验证记录 — HTML 导出器（B 实现 + C 一轮审查整改，待独立复审）

- 结论：**B 实现与 C 一轮审查整改完成，本地门禁全绿**（19 个 ct-export 单测 + 全量 workspace 测试 + fmt/clippy/check.sh 全绿；oracle 进程对照目录/单文件清单与 index 树数量对齐；committed 真值 token 级 diff 仅余已登记的代码高亮差异）。独立复审与 A0 合并由 organizer 后续安排，§9 为一轮 C findings 收口记录。
- 被验分支：`agent/T3.3`（基线 `reimpl @ 80472769`，A 规格提交 `05ba1650`；B/整改 commit hash 见 `git log`）
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27。
- 复核范围：`crates/ct-export/src/html.rs`、`crates/ct-export/assets/**`、`crates/ct-export/src/lib.rs`；未改 ct-core/ct-format/ct-storage/ct-testkit、fixtures、scripts、status.json、known-diffs、其他 crate。

## 1. 写域与合规

- `git status --porcelain`：`M crates/ct-export/src/lib.rs`（diff 仅 +`pub mod html;` 两行：空行 + mod 声明）、`?? crates/ct-export/src/html.rs`、`?? crates/ct-export/assets/`、本批文档；提交前以 `git diff --name-only` 复核白名单。
- 生产依赖：无新增；`Cargo.toml`/`Cargo.lock` 零改动（`git diff Cargo.lock` 为空）。
- `unsafe`：`#![forbid(unsafe_code)]` 保留；unsafe 守卫扫描全仓无 `unsafe`/`no_mangle`。
- 未引入 glib/gtk/HTML 解析库之外的新三方依赖；未读环境变量、系统时钟、`/home` 或源码树；`ct-storage` 仅测试侧加载 fixture，渲染纯函数不调存储读取。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-export --offline --locked` | 0 | **19 passed, 0 failed, 0 ignored** |
| 2 | `cargo test --workspace --offline --locked` | 0 | **325 passed, 0 failed**（ct-core 35 / ct-format 18+4+5 / ct-storage 194+4+7 / ct-testkit 39 / ct-export 19） |
| 3 | `cargo fmt --all --check` | 0 | OK |
| 4 | `cargo clippy -p ct-export --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error（ct-cli 与 ct-export manifest unused-dep 警告为既有基线，见 §6 OBS-3/OBS-5） |
| 5 | `bash scripts/check.sh` | 0 | 依赖守卫 OK、unsafe 守卫 OK、fmt OK、clippy `-D warnings` OK、workspace 测试绿；`[check] all checks passed` |

`ct-export` 用例清单（19 个，`mod tests`）：

```
embedded_assets_match_baseline
error_is_clone_send_sync_static
sanitize_filename_rules
synthetic_dir_mode_layout_and_report
synthetic_single_file_no_home_no_iframe
reproducible_two_runs_identical
invalid_basename_rejected
missing_root_rejected
output_parent_is_plain_file_rejected
overwrite_and_suffix
fixture_matrix_file_counts
real_fixture_single_fragments_and_resources
plain_render_functions_are_pure
node_name_with_html_is_escaped
index_tree_lists_each_node_once_with_unique_hrefs
multi_tree_lists_each_node_once_with_unique_hrefs
single_file_node_pages_record_filename_only
utf16_units_count_bmp_and_supplementary
embedded_same_name_overwrites_to_single_disk_file
```

## 3. 清单层与静态资源（spec §5.1/§5.3）

### 3.1 静态资源基线（单测 `embedded_assets_match_baseline`）

| 落盘路径 | 字节数 | SHA-256（小写 hex） | 上游 `master` blob 复核 |
| --- | --- | --- | --- |
| `res/styles4.css` | 4654 | `c51b7d57261816132e6007a98050a60c6cb60cdc6ffb59f426a90d13e2720fb4` | `git show master:data/styles4.css` 一致 |
| `res/script3.js` | 2533 | `b4e14caaff39b79f28aa67758fbfe9777d6ce07a9b19ad0f59cd8366f2086ad3` | `git show master:data/script3.js` 一致 |
| `images/home.svg` | 6322 | `ceb9b82d09a042780f3ae9423b80c470b57773eb545c8efc50f8a38df4b7a905` | `git show master:icons/ct_home.svg` 一致 |
| `images/5-2.png`（LaTeX 占位，非上游基线） | 68 | `43739c566e26fd7cb88f69d3864ea34740372f5ee99acac169e090beffbce5c6` | 自生成 1×1 透明 PNG，见 §6.3 |

### 3.2 §5.3 矩阵文件数（单测 `fixture_matrix_file_counts`，14 组）

| Fixture | 模式 | 期望文件数 | 实测 |
| --- | --- | --- | --- |
| `test_документ.ctb` | 目录 | 17 | 17 |
| `test_документ.ctb` | 单文件 | 6 | 6 |
| `test_документ.ctd` | 目录 | 17 | 17 |
| `test_документ.ctd` | 单文件 | 6 | 6 |
| `test_документ.ctx` | 目录 | 17 | 17 |
| `test_документ.ctz` | 目录 | 17 | 17 |
| `test_папка`（多文件目录） | 目录 | 17 | 17 |
| `test_папка` | 单文件 | 6 | 6 |
| `mimetype_ctb.ctb` | 目录 | 11 | 11 |
| `MULTI_NODE_TEST_FIXTURE.ctd` | 目录 | 51 | 51 |
| `MULTI_NODE_TEST_FIXTURE.ctd` | 单文件 | 4 | 4 |
| `7zr.ctz` | 目录 | 5 | 5 |
| `test_pdf_unicode_link.ctd` | 目录 | 5 | 5 |
| `test_pdf_unicode_link.ctd` | 单文件 | 3 | 3 |

`.ctx/.ctz` 口令 `7zr`；加密 fixture 经 `ct_storage::crypt::load_encrypted` 加载。报告 `files` 按 rel_path 字典序；`images`/`embedded_files` 按资源路径排序；共享节点资源归属主节点 id，不重复登记。

## 4. 真值对照（committed fixture `test.export.html`）

### 4.1 方法

- committed 真值：Rust 加载 `test_документ.ctb`，单文件模式导出到 `/tmp/ct-t33-oracle-*`（仓库外，未写 fixtures）；产物 `index.html` 与 `crates/ct-testkit/fixtures/test.export.html` 按 §5.2 归一化（`<title>` 占位替换）后做 token 级 `difflib` 对照（`<[^>]+>` 与文本分别成 token）。
- 产物清单：`index.html`、`images/5-1.png`（2870 B，模型 PNG 原样落盘）、`images/5-2.png`（68 B 占位）、`EmbeddedFiles/5-йцукенгшщз.txt`（21 B，模型 blob 原样落盘）、`res/styles4.css`、`res/script3.js`，共 6 个，与 §5.3 一致。
- oracle 进程对照：使用绝对路径 oracle 二进制
  `/home/user/Doubao/chats/38461984709403650/cherrytree/out/oracle-src/build/cherrytree`，
  `--export_to_html_dir`（`-x`）/ `--export_single_file`（`-s`）/ `--export_overwrite`（`-w`），
  输出落 `/tmp/ct-t33-oracle-*`（仓库外，未改 fixtures）；`HOME` 重定向到临时目录避免写 `~/.config/cherrytree`。

### 4.2 diff 结论

- **唯一差异**：代码型节点（节点 3/6/8/9/7）与 codebox（节点 10）内，上游输出语法高亮包裹 `<span style="color:#7f0044|#ff9d00|#ff0044|#3ad900|#333333;font-weight:400|700">…</span>`；Rust 侧 core 模型无高亮 span，产物为无色代码行（`<pre>` / `<div class="codebox"><pre>`）。
- 真值侧独有 token 全部为高亮 `<span>` 开标签/闭标签与其内部代码词；Rust 侧独有 token 为对应未包裹代码行；两边无其他结构、文本、属性、链接或顺序差异。
- 已逐 token 对齐（单测 `real_fixture_single_fragments_and_resources` 断言）：
  - 富文本：`<span style="color:#ff0000;">fore</span>`、`<span style="background-color:#e6e6fa;">back</span>`、`<strong>bold</strong>`、`<em>italic</em>`、下划线/删除线、`<h1>h1</h1>`、`<small>small</small>`、`<sup><span style="indent:1;">super</span></sup>`、`<code>mono</code>`。
  - 表格：`<tr><th>h1</th><th>h2</th></tr><tr><td>йцукенгшщз</td><td>2</td></tr>`（末行表头先渲染）。
  - 锚点/图片/内嵌文件：`<a name="йцукенгшщз"></a>`、`<img src="images/5-1.png" alt="images/5-1.png" />`、`<img src="images/5-2.png" alt="images/5-2.png" />`、`EmbeddedFiles/5-йцукенгшщз.txt`。
  - 链接重写：`<a href="#d_4.html">`（单文件无锚点节点链接）、`<a href="#йцукенгшщз">`（带锚点节点链接）、`<a href="file:///etc">`、`<a href="file:///etc/fstab">`；Web 链接原样。
  - 共享节点 `e_10` 页面引用主节点 `5-1.png`/`5-2.png`/内嵌文件，清单归属主节点 5。

### 4.3 oracle 进程对照（一轮整改）

| Fixture | 模式 | oracle 文件数 | Rust 文件数 | oracle 树 `<li>` / href | Rust 树 `<li>` / href | 结论 |
| --- | --- | --- | --- | --- | --- | --- |
| `test_документ.ctb` | 目录 | 17 | 17 | 10 / 10 唯一 | 10 / 10 唯一 | 清单与树条目对齐 |
| `test_документ.ctb` | 单文件 | 6 | 6 | — | — | 清单对齐（无 home.svg） |
| `MULTI_NODE_TEST_FIXTURE.ctd` | 目录 | 51 | 51 | 46 / 46 唯一 | 46 / 46 唯一 | 清单与树条目对齐 |
| `test_pdf_unicode_link.ctd` | 目录 | 5 | 5 | 1 / 1 | 1 / 1 | 清单与树条目对齐 |

- `test_документ.ctb` 目录模式 index 树（`<div class='two-panels'>` 起）与 oracle 逐行 `difflib` 对照为空：树条目顺序、嵌套、`changeFrame('<文件名>')` href、`<ul class='subtree'>` 拼接位置、page-panel/iframe 收尾均一致。
- 其余 §5.3 矩阵 fixture（ctd/ctx/ctz/多文件目录/mimetype/7zr）由 Rust 模型加载核对文件数；oracle 进程未逐一复跑，留复审按需补。

## 5. 规格 / 实现对照抽查

| 检查项 | spec | 实现位置 | 实测 |
| --- | --- | --- | --- |
| 选项默认值 | §1.2 | `HtmlExportOptions::default` | roots=None、include_subnodes=true、include_node_name=true、index_in_page=true、single_file=false、overwrite=false、basename="" |
| basename 校验 | §1.6/§2.3 | `validate_options` | 空 basename、含 `/`/`\` → `InvalidOptions`；roots 含缺失 id → `InvalidOptions` |
| 输出父级校验 | §1.6/§6.2 | `ensure_parent_dir` | 父级分量是普通文件 → `InvalidOutputPath`；逐级向上判定 |
| 覆盖后缀 | §2.3 | `prepare_output_root` | 二次导出落 `_HTML002`；overwrite=true 清根重建，历史后缀不动 |
| 文件名消毒 | §2.2 | `sanitize_filename`/`truncate_tail` | `/\``→`-`，`*?:<>|"\n\r` 删除，空格→`_`，`#`→`~`，Unicode/`-().,` 保留；142 **UTF-16 码元**上限按字符边界保留尾部（BMP=1、补充平面=2，不拆代理对） |
| 导航树根层 | §2.5 | `selected_root_ids`/`render_tree_node` | 根层只取 `options.roots` 或根的直接子节点，子节点递归交给 `render_tree_node` 并按选中集合过滤；不再把整棵 preorder 当根层（MAJOR-1 修复）；树 `<li>` 数 = 导出节点数，href 唯一 |
| 单文件 `node_pages` | §3.2 | `export_html_dir` 单文件分支 | 记录锚点名（= html 文件名），不带 `index.html#` 前缀；`single_file_node_pages_record_filename_only` 固化 |
| 内嵌同名文件 | §6.1 | `plan_node_resources` | 对齐上游 `g_file_set_contents` 同名路径重复写盘、后者覆盖；清单按最终落盘文件去重，保留后写 blob；`embedded_same_name_overwrites_to_single_disk_file` 固化 |
| 落盘前缀加固 | §6.2 | `allowed_resource_prefix`/`write_resource` | 仅允许根层 HTML、`res/`、`images/`、`EmbeddedFiles/` 一级目录；其他一级分量或绝对/`..` 路径 → `InvalidOutputPath` |
| 实体转义 | §4.2 | `xml_escape` | `& " ' < >` 转义；其余 UTF-8 原样；节点名作为标题/锚点同样转义 |
| 近白前景反色 | §4.2 | `normalize_color` | 前景走 `rgb_to_no_white`（阈值 2.2×max），背景只归一化；输出 `#rrggbb` 小写 |
| 表格表头 | §4.4 | `render_table`/`parse_table_matrix` | XML 末行作 `<th>` 先渲染，其余 `<td>` 原序，空单元格空格 |
| 缺失链接目标 | §4.6 | `resolve_href` | Node id 查不到 → 空 href，不包 `<a>`；Unknown 不包 `<a>` |
| 共享节点 | §4.5 | `resolve_node`/`plan_node_resources` | 页面渲染主节点内容；资源回指主节点前缀；清单不重复登记 |
| 可复现性 | §5.4 | 导出流程 | 无墙钟时间/随机数/绝对路径；两次导出报告 SHA-256 逐项一致（`reproducible_two_runs_identical`） |
| 错误契约 | §1.6 | `HtmlExportError` + 手动 `From<io::Error>` | `Clone + Send + Sync + 'static`；`std::io::Error` 非 Clone，Io 分支 `Arc` 装箱（对齐 `ConfigError` 既有模式），`error_is_clone_send_sync_static` 固化边界 |
| 路径穿越防护 | §6.2 | `write_resource` | 资源 rel_path 含 `ParentDir` 分量 → `InvalidOutputPath`；内嵌文件名经 basename 消毒 |
| 不聚合整份 HTML | §6.5 | IO 流程 | 逐节点渲染落盘；index 拼接为单页字符串（M3 规模，未做流式分块；见 §6 OBS-1） |

## 6. 残余风险 / 已登记偏离

| # | 项目 | 状态 / 处置 |
| --- | --- | --- |
| D-1 | 代码型节点/codebox 语法高亮 span 缺失（§6.4） | core v1.0 代码文本无颜色 span；M3 输出无色 `<pre>`/codebox。与 committed 真值的唯一 HTML 差异即上游高亮包裹；不阻塞 L2 清单/结构对齐。待 core markup 携带高亮 token 后补 `<span style="color:#…;font-weight:…">` 包裹。 |
| D-2 | ImageLatex alt 口径 | 上游 `ct_export2html.cc:489` 公共路径 `alt = image_rel_path`，真值实测 alt 为相对路径；spec §4.4 原文“alt=LaTeX 源码”已回填为相对路径口径，实现跟随真值。 |
| D-3 | LaTeX 占位位图 | 自生成 1×1 透明 PNG（68 B），非上游 `ct_warning` 48×48 位图；位图字节差异登记；HTML 结构/清单对齐。完整 LaTeX 栅格化随 T3.4/PDF spike 另立任务。 |
| D-4 | File/Fold 相对路径 canonical | 导出层只持有 basename、无文档父目录；`file://` 相对路径未按文档父目录 canonical（spec §4.6）。留 T3.6 组装层（掌握源文件路径）补做；当前 `file://` 字符串与 `\`→`/`、UTF-8 lossy 已对齐。 |
| D-5 | 嵌套列表 `ul/ol/li` 层级 | 上游 `_html_process_list_info_change`；本轮 fixtures 未触发嵌套列表；当前列表行作为普通文本行输出，待 fixture 到位后补层级还原与断言。 |
| D-6 | RTL `dir="rtl"` | 上游由 `CtStrUtil::get_rtl_for_lines` 按文本字符派生；core v1.0 无该工具，本轮不输出 `dir="rtl"`；待方向字段/工具落地。 |
| D-7 | `invisible` 样式 | 上游 serialize 无该分支；Rust 不消费、不写入 style（KD-05 不补造层级）。 |
| D-8 | `index_in_page=false` 分支 | 已按源码实现节点页 home.svg + Index 回链；合成 doc 覆盖，无真实 fixture 触发。 |
| D-9 | 书签面板 | `ct_export2html.cc` 无书签渲染；M3 不输出书签专节。 |
| D-10 | KD-20 | 父级普通文件上游静默无产出，Rust 收紧 `InvalidOutputPath`；待 AH 确认后登记 `known-diffs.md`，本轮未改该文件。 |
| OBS-1 | 流式写盘 | 单文件 index.html 与节点页在进程内拼接为 `String` 后 `write_all`；M3 文档规模下内存可接受，超大文档流式分块留后续。 |
| OBS-2 | `Unsupported` 变体 | 冻结契约保留；当前模型无锚点类型落到该分支，无生产路径触发。 |
| OBS-4 | Io 错误装箱 | spec §1.6 示例写作 `Io(#[from] std::io::Error)`，但 `std::io::Error` 非 `Clone`，与同节 `Clone + Send + Sync + 'static` 要求冲突；实现对齐 `ct_storage::ConfigError` 既有模式，Io 分支 `Arc<io::Error>` 装箱 + 手动 `From`，语义不变。 |
| OBS-3 | ct-storage 测试侧依赖 | `ct-storage` 仅测试加载 fixture 使用；`cargo build` 可能报 unused manifest dependency 警告，属既有基线，非本轮引入。 |
| OBS-5 | `base64` 预置依赖未使用 | `ct-export/Cargo.toml` 的 `base64` 为预置依赖，源码未 `use`/未引入 import；按写域禁令未改 Cargo.toml/Cargo.lock，unused manifest 警告属既有基线，复审如需瘦身另开依赖清理任务。 |
| OBS-6 | 反引号消毒口径 | 实现把 `` ` `` 并入 `/\`→`-`；上游 `clean_from_chars_not_for_filename` 禁用字符集未含反引号。差异按 spec §2.2 保留，待 AH 确认后决定是否并入 KD。 |
| OBS-7 | PNG 原始字节保留 | 实现按 spec §2.4 将 `ImagePng.png` blob 原样落盘；上游经 GdkPixbuf 走图片解码/重编码，字节可能变化。本轮未复现上游位图重编码链路，待 AH 确认后登记 KD；行为差异不影响 HTML 结构/清单。 |
| OBS-8 | 空节点尾部段落 | 空/仅含锚点节点的尾部 `<p>` 空白换行与上游可能存在排版差异；当前无 fixtures 稳定复现，待 AH 确认后回填口径，不阻塞清单/结构对齐。 |

## 7. 复审要点（spec §10）

1. API 签名/字段/错误类型与 spec §1 完全对齐；私有函数不外泄；测试/比对 harness 只能消费公开入口与报告字段。
2. 路径穿越：节点名、内嵌文件名、basename 全部经消毒；落盘 rel_path 无 `..`/绝对分量；一级目录前缀白名单校验；`EmbeddedFiles/`、`images/` 内不逃逸。
3. 清单层：§5.3 14 组文件数、资源归属、静态资源 SHA-256；oracle 进程对照目录/单文件清单与树 `<li>`/href 对齐；committed 真值 diff 仅剩 D-1 高亮包裹。
4. 下游边界：T3.4 仅用 `render_node_page` 片段；T3.6 仅用 `export_html_dir` + 选项；`lib.rs` 只加 `pub mod html;`，与 T3.2 `pub mod txt;` 共存由 A0 处理。
5. 无 unsafe、无新依赖、无 env/时钟/HOME 读取；生产代码无 panic/unwrap/expect（`expect`/`unwrap` 仅存于测试）。
6. 可复现：两次导出报告 SHA 一致；产物不含时间戳/绝对路径/随机数。

## 8. 未决项

无阻塞。D-1..D-10、OBS-1..OBS-8 见 §6；`status.json` 由 A0 更新，本任务未改动。

## 9. 一轮 C 审查 findings 收口（待独立复审）

| 编号 | 级别 | findings | 处置 | 回归覆盖 |
| --- | --- | --- | --- | --- |
| MAJOR-1 | 阻断 | 目录模式 index 导航树把全量 preorder 当根层遍历，非根节点重复展开、嵌套错位（11 `<li>` 对 oracle 10；MULTI 89 对 46，重复 href） | 根层改为 `selected_root_ids`（`options.roots` 或根直接子节点），递归交给 `render_tree_node` 并按选中集合过滤；非-leaf `<li>` 与 `<ul class='subtree'>` 同行拼接、two-panels 收尾对齐 oracle | `index_tree_lists_each_node_once_with_unique_hrefs`、`multi_tree_lists_each_node_once_with_unique_hrefs`（li 数 = 节点数，href 唯一；oracle 对照 10/10、46/46） |
| MINOR-1 | 一般 | 单文件 `node_pages` 记 `index.html#<文件名>`，不符 spec §3.2 | 改为记录锚点名（= html 文件名），去掉 `index.html#` 前缀 | `single_file_node_pages_record_filename_only` |
| MINOR-2 | 一般 | UTF-16 截断计数按字节/标量潜伏错误 | 字符 UTF-16 码元 BMP=1、补充平面=2；尾部截断按 Unicode 标量边界，不拆代理对 | `utf16_units_count_bmp_and_supplementary` |
| MINOR-3 | 一般 | 3 处生产路径 `expect` 可 panic | `resolve_node`/`node_html_filename` 返回 Option/兜底名；`render_table` 空表早退；生产代码无 `expect`/`unwrap` | 编译期守卫 + 全仓扫描；`error_is_clone_send_sync_static` 保留 |
| MINOR-4 | 一般 | index 空白换行位置与 oracle 不符 | 非-leaf `</li>` 与 `<ul class='subtree'>` 同行；page-panel `</div></div>` 同行收尾；oracle 目录 index 逐行 diff 为空 | 树对照测试（§4.3） |
| MINOR-5 | 一般 | 未使用的 `base64` 依赖 | 源码未引入 import；不改 Cargo.toml/Cargo.lock，预置 unused 依赖登记 OBS-5 | 静态扫描无 `use base64` |
| MINOR-6 | 一般 | 内嵌同名文件未追加序号 | 对齐上游同名路径重复写盘、后者覆盖；清单按 rel_path+kind 去重，保留后写 blob | `embedded_same_name_overwrites_to_single_disk_file` |
| MINOR-7 | 加固 | 落盘前缀缺校验 | 新增 `allowed_resource_prefix`：仅根层 HTML/`res/`/`images/`/`EmbeddedFiles/`，其余一级分量拒绝 | `output_parent_is_plain_file_rejected` + 路径穿越扫描 |
| OBS-7 | 观察 | PNG 原始字节 vs 上游 GdkPixbuf 重编码 | 行为按 spec §2.4 原样落盘；差异待 AH 确认登记 KD（OBS-7） | — |
| OBS-8/9 | 观察 | 反引号消毒口径、空节点尾部段落 | 记录 OBS-6/OBS-8，待 AH 确认后回填 KD | — |

- **复审结论：（待独立复审回填）**
- 独立复跑命令：（待回填）
