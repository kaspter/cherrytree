# T3.3 验证记录 — HTML 导出器（B 实现阶段，待 C 独立审查）

- 结论：**B 阶段本地 PASS**（单测 + 全量门禁 + fmt/clippy 全绿；committed 真值 token 级 diff 仅余已登记的代码高亮差异）。独立 C AV 审查与 A0 合并由 organizer 后续安排，本文件 §9 留 A0 回填。
- 被验分支：`agent/T3.3`（基线 `reimpl @ 80472769`，A 规格提交 `05ba1650`；B 代码 commit hash 见 `git log`）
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
| 1 | `cargo test -p ct-export --offline --locked` | 0 | **14 passed, 0 failed, 0 ignored** |
| 2 | `cargo test --workspace --offline --locked` | 0 | **320 passed, 0 failed**（ct-core 35 / ct-format 18+4+5 / ct-storage 194+4+7 / ct-testkit 39 / ct-export 14） |
| 3 | `cargo fmt --all --check` | 0 | OK |
| 4 | `cargo clippy -p ct-export --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error |
| 5 | `bash scripts/check.sh` | 0 | 依赖守卫 OK、unsafe 守卫 OK、fmt OK、clippy `-D warnings` OK、workspace 测试绿；`[check] all checks passed` |

`ct-export` 用例清单（14 个，`mod tests`）：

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

- 环境内无已构建 oracle 二进制（`out/oracle-src` 缺失），本轮以 Rust 加载 `test_документ.ctb`，单文件模式导出到 `/tmp/ct-t33-oracle-*`（仓库外，未写 fixtures）；产物 `index.html` 与 `crates/ct-testkit/fixtures/test.export.html` 按 §5.2 归一化（`<title>` 占位替换）后做 token 级 `difflib` 对照（`<[^>]+>` 与文本分别成 token）。
- 产物清单：`index.html`、`images/5-1.png`（2870 B，模型 PNG 原样落盘）、`images/5-2.png`（68 B 占位）、`EmbeddedFiles/5-йцукенгшщз.txt`（21 B，模型 blob 原样落盘）、`res/styles4.css`、`res/script3.js`，共 6 个，与 §5.3 一致。

### 4.2 diff 结论

- **唯一差异**：代码型节点（节点 3/6/8/9/7）与 codebox（节点 10）内，上游输出语法高亮包裹 `<span style="color:#7f0044|#ff9d00|#ff0044|#3ad900|#333333;font-weight:400|700">…</span>`；Rust 侧 core 模型无高亮 span，产物为无色代码行（`<pre>` / `<div class="codebox"><pre>`）。
- 真值侧独有 token 全部为高亮 `<span>` 开标签/闭标签与其内部代码词；Rust 侧独有 token 为对应未包裹代码行；两边无其他结构、文本、属性、链接或顺序差异。
- 已逐 token 对齐（单测 `real_fixture_single_fragments_and_resources` 断言）：
  - 富文本：`<span style="color:#ff0000;">fore</span>`、`<span style="background-color:#e6e6fa;">back</span>`、`<strong>bold</strong>`、`<em>italic</em>`、下划线/删除线、`<h1>h1</h1>`、`<small>small</small>`、`<sup><span style="indent:1;">super</span></sup>`、`<code>mono</code>`。
  - 表格：`<tr><th>h1</th><th>h2</th></tr><tr><td>йцукенгшщз</td><td>2</td></tr>`（末行表头先渲染）。
  - 锚点/图片/内嵌文件：`<a name="йцукенгшщз"></a>`、`<img src="images/5-1.png" alt="images/5-1.png" />`、`<img src="images/5-2.png" alt="images/5-2.png" />`、`EmbeddedFiles/5-йцукенгшщз.txt`。
  - 链接重写：`<a href="#d_4.html">`（单文件无锚点节点链接）、`<a href="#йцукенгшщз">`（带锚点节点链接）、`<a href="file:///etc">`、`<a href="file:///etc/fstab">`；Web 链接原样。
  - 共享节点 `e_10` 页面引用主节点 `5-1.png`/`5-2.png`/内嵌文件，清单归属主节点 5。

### 4.3 未做的对照

- 无 oracle 进程互读（二进制未构建）：§5.3 矩阵文件数由 Rust 模型加载核对，未经过上游进程二次产出；待 oracle 二进制可用后补一轮 `--export_to_html_dir` / `--export_single_file` 进程级对照。

## 5. 规格 / 实现对照抽查

| 检查项 | spec | 实现位置 | 实测 |
| --- | --- | --- | --- |
| 选项默认值 | §1.2 | `HtmlExportOptions::default` | roots=None、include_subnodes=true、include_node_name=true、index_in_page=true、single_file=false、overwrite=false、basename="" |
| basename 校验 | §1.6/§2.3 | `validate_options` | 空 basename、含 `/`/`\` → `InvalidOptions`；roots 含缺失 id → `InvalidOptions` |
| 输出父级校验 | §1.6/§6.2 | `ensure_parent_dir` | 父级分量是普通文件 → `InvalidOutputPath`；逐级向上判定 |
| 覆盖后缀 | §2.3 | `prepare_output_root` | 二次导出落 `_HTML002`；overwrite=true 清根重建，历史后缀不动 |
| 文件名消毒 | §2.2 | `sanitize_filename`/`truncate_tail` | `/\`→`-`，`*?:<>|"\n\r` 删除，空格→`_`，`#`→`~`，Unicode/`-().,` 保留；142 UTF-16 上限保留尾部 |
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

## 7. 给 C 独立复核的要点（spec §10）

1. API 签名/字段/错误类型与 spec §1 完全对齐；私有函数不外泄；测试/比对 harness 只能消费公开入口与报告字段。
2. 路径穿越：节点名、内嵌文件名、basename 全部经消毒；落盘 rel_path 无 `..`/绝对分量；`EmbeddedFiles/`、`images/` 内不逃逸。
3. 清单层：§5.3 14 组文件数、资源归属、静态资源 SHA-256；单文件真值 diff 仅剩 D-1 高亮包裹。
4. 下游边界：T3.4 仅用 `render_node_page` 片段；T3.6 仅用 `export_html_dir` + 选项；`lib.rs` 只加 `pub mod html;`，与 T3.2 `pub mod txt;` 共存由 A0 处理。
5. 无 unsafe、无新依赖、无 env/时钟/HOME 读取；生产代码无 panic/unwrap。
6. 可复现：两次导出报告 SHA 一致；产物不含时间戳/绝对路径/随机数。

## 8. 未决项

无阻塞。D-1..D-10、OBS-1..OBS-3 见 §6；`status.json` 由 A0 更新，本任务未改动。

## 9. 独立 C 复核结论（A0 回填）

- **结论：（待 C AV 审查回填）**
- 独立复跑命令：（待回填）
- findings 收口：（待回填）
