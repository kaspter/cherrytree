# T3.2 验证记录（本地门禁 + 规格对照 + 上游静态取证 + 残余风险 / C 审查要点）

- 结论：**B 实现完成，本地门禁全绿；待 C 独立 AV 审查与 A0 合并**（31 个 txt 导出单测全绿，workspace 337 passed / 0 failed，5 个固定 fixture 单文件产物与 `test.export.txt` 字节一致，`check.sh` 全绿）
- 被验分支：`agent/T3.2`（基线 `acab8855`；A 规格提交；规格 `txt-export.md` v1.0；代码/docs 提交见本批次收尾）
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；cargo/rustc 1.101.0；复核日期 2026-12-27
- 复核范围：`crates/ct-export/src/txt.rs`、`txt_names.rs`、`txt_render.rs`、`txt_tests.rs`、`crates/ct-export/src/lib.rs`（最小导出行）；未改 `ct-core/**`、`ct-format/**`、`ct-storage/**`、`ct-testkit/**`、`ct-import/**`、`ct-cli/**`、`html*.rs`、fixtures、`scripts/**`、`status.json`、`known-diffs.md`、`Cargo.toml`/`Cargo.lock`。

## 1. 写域与合规

- 生产依赖：复用基线既有 `ct-core`、`ct-format`、`ct-storage`、`quick-xml`、`thiserror`、`base64`、`sha2`；dev `tempfile`；**未新增三方依赖**，未改 `Cargo.toml`/`Cargo.lock`。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 既有保留；unsafe 守卫通过，无 `unsafe`/`no_mangle`/`extern "C"`。
- 未读取系统时钟；未读环境变量（`CT_ORACLE_BIN` 仅测试门读取，见 §2.3）；未展开 `~`/主目录；未复制图片/嵌入文件资源；未产索引/书签清单/导航文件。
- 规格变更：本批未改规格文件；API 签名、字段、错误变体与 `txt-export.md` §1 逐字一致。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-export --offline --locked` | 0 | **31 passed, 0 failed, 0 ignored** |
| 2 | `cargo test --workspace --offline --locked` | 0 | **337 passed, 0 failed**（基线 306 + 新增 31；ct-core/ct-format/ct-storage/ct-testkit/ct-import/ct-cli/ct-ui 既有测试无回归） |
| 3 | `bash scripts/check.sh` | 0 | `[check] all checks passed`：依赖守卫 OK、unsafe 守卫 OK、fmt `--check` OK、clippy `-D warnings` OK、全 workspace 测试绿 |

### 2.1 实测输出摘录

```
test txt::txt_names::tests::reserved_device_names_get_prefix ... ok
test txt::txt_names::tests::duplicate_stems_get_suffix ... ok
test txt::txt_render::tests::codebox_renders_rule_around_text ... ok
test txt::txt_render::tests::table_promotes_last_row_to_header_and_preserves_empty_cells ... ok
test txt::txt_render::tests::latex_wrapper_is_stripped ... ok
test txt::txt_tests::ctb_single_file_matches_reference_bytes ... ok
test txt::txt_tests::ctd_single_file_matches_reference_bytes ... ok
test txt::txt_tests::ctx_single_file_matches_reference_bytes ... ok
test txt::txt_tests::ctz_single_file_matches_reference_bytes ... ok
test txt::txt_tests::multifile_single_file_matches_reference_bytes ... ok
test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

```
[check] dependency guard ... dependency guard OK
[check] unsafe guard ... unsafe guard OK
[check] cargo fmt --check
[check] cargo clippy -D warnings
[check] cargo test --workspace
[check] all checks passed
```

### 2.2 fixture 字节比对（参考 `crates/ct-testkit/fixtures/test.export.txt`）

| Fixture | 格式 | 口令 | 节点数 | 结果 |
| --- | --- | --- | --- | --- |
| `test_документ.ctb` | ctb | — | 10 | BYTE_EXACT（对参考文件 sha256 `3529302f1487854e1d270b5125246f983a2f672aae955fb1c2efb4586c06bba1`） |
| `test_документ.ctd` | ctd | — | 10 | BYTE_EXACT |
| `test_документ.ctx` | ctx | `7zr` | 10 | BYTE_EXACT |
| `test_документ.ctz` | ctz | `7zr` | 10 | BYTE_EXACT |
| `test_папка` | 多文件目录 | — | 10 | BYTE_EXACT |
| `MULTI_NODE_TEST_FIXTURE.ctd` | ctd | — | 46 | 导出成功，46 文件；未对参考 fixture 逐字节比对（规格 §6.3 标注） |
| `7zr.ctz` | ctz | `7zr` | 1 | 正文含 `NodeName` / `NodeContent` |
| `mimetype_ctb.ctb` | ctb | — | 5 | 导出成功，5 文件 |
| `SourCherry` | 多文件目录 | — | 1 | 正文含 `PARSING ERROR`（KD-15 兜底） |

### 2.3 Oracle 对照门状态

- 本环境未构建上游 oracle 二进制（`out/oracle-src/build/cherrytree` 不存在，`which cherrytree` 无结果）；`oracle_byte_comparison_when_available` 检测二进制不可执行后 `eprintln!("oracle binary unavailable; skipping oracle byte comparison")` 并跳过，**不阻塞** `--offline --locked` 构建。
- 复现命令（oracle 可用时，仓库根）：

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
bash scripts/oracle/cherrytree.sh --export_to_txt_dir /tmp/ct-t32-dir-ctb crates/ct-testkit/fixtures/test_документ.ctb
bash scripts/oracle/cherrytree.sh --export_to_txt_dir /tmp/ct-t32-single --export_single_file crates/ct-testkit/fixtures/test_документ.ctb
bash scripts/oracle/cherrytree.sh --export_to_txt_dir /tmp/ct-t32-ctx --export_single_file --password 7zr crates/ct-testkit/fixtures/test_документ.ctx
# CT_ORACLE_BIN=/path/to/cherrytree 可覆盖二进制路径
```

- 离线沙箱未取得 oracle 运行期对照；本批字节口径以仓库内冻结参考 `test.export.txt` 为准（规格 §6.1 L2 比对层级）。

## 3. 规格 / 实现对照抽查

| 检查项 | 规格（txt-export.md） | 实现位置 | 实测 |
| --- | --- | --- | --- |
| 模块导出 | §1：`ct_export::txt`；`lib.rs` 仅追加 `pub mod txt;` 与最小 re-export | `lib.rs`；`txt.rs` | 既有 crate 结构不变；无多余公开类型/变体/字段 |
| 选项结构 | §1.1：六字段；默认仅 `include_node_name = true` | `TxtExportOptions` | 字段名/类型/默认值一致；`Debug/Clone` |
| 入口签名 | §1.2/§1.3：`export_txt_document` 纯 IR；`export_txt_dir` 路径分派 + 口令参数 | 同名函数 | 签名逐字一致；返回 `Result<TxtExportReport, TxtExportError>` |
| 错误变体 | §1.4：`Io/Storage/UnsupportedFormat/InvalidOption/WriteFailed`；`Send+Sync+'static`；不 panic | `TxtExportError` | 变体一一对应；thiserror；`Storage` 为 `Box<dyn Error+Send+Sync+'static>` |
| 报告字段 | §1.5：`root_dir/files/node_count/bytes_written` | `TxtExportReport` | 类型一致；`files` 为相对路径、前序顺序 |
| 遍历/标题 | §3.1/§3.2：前序；`#`×(depth+1)+空格+名称+换行 | `collect_preorder`/`render_node` | 合成层级用例断言 depth 0/1 标题层级 |
| 槽拼接 | §3.3：按锚点 `char_offset` 切槽；链接仅显示文本 | `render_content`/`render_anchor` | 图片/锚点/嵌入文件静默；链接不进正文 |
| 共享节点 | §3.5：自身标题、master 正文 | `render_node` | 合成共享节点用例断言别名标题 + master 正文 |
| CodeBox | §4.2：规则线包裹代码文本 | `render_anchor` | 33 `~`；单测逐字断言 |
| 表格 | §4.1：末行表头提头；空单元格占槽；`| cell |` 行格式 | `parse_table_matrix`/`render_table_matrix` | 合成含空单元格矩阵断言；fixture 表格段字节一致 |
| LaTeX | §4.3：剥 `\begin{document}…\end{document}`；规则线包裹 | `strip_document_wrapper` | 包装剥离后无前后导换行；裸公式保留 |
| 净化 | §2.5：替换/删除/trim/空格→`_`/控制符/尾点空格/保留名前缀/空名 `_` | `txt_names.rs` | 合成字符集与保留名用例覆盖；路径穿越用例无 `..` |
| 去重/截断 | §2.5：双槽位登记、` (n)` 后缀；142 字节上限、保留尾部、标量边界 | `unique_export_stem`/`utf8_truncate` | 大小写碰撞用例；超长 UTF-8 名截断边界用例 |
| 根目录冲突 | §2.2：`clean + "_TXT"`；overwrite 移除；否则 `002` 后缀 | `resolve_root_dir` | 目录布局用例断言根目录名后缀 |
| 分派 | §1.3：目录 multifile；扩展名 ctb/ctd/ctx/ctz；其余 `UnsupportedFormat`；缺口令 `InvalidOption` | `load_document` | 文本文件 → `UnsupportedFormat`；ctx 无口令 → `InvalidOption` |
| 边界冻结 | §0.2：不产索引/书签/资源副本；不做 hRule 覆盖；不实现 HTML/PDF/导入/CLI 退出码 | 模块边界 | `grep` 无 html/pdf/导入器引用；规则线冻结 33 `~` |

## 4. 上游静态取证（[S]，`master @ 1d4923ea`，本工作树 `git show upstream/master:...`）

- 节点导出（`ct_export2txt.cc` L33–55）：标题 `#`×(1+depth)+空格+名称+换行；正文接 `selection_export_to_txt`；尾接两个换行；空正文节点同样只追加尾部换行。
- 全树遍历（同文件 L73–110）：`subfolders` 模式 stem = `名_<id>`（`exclude_node_id` 时仅名称），`unique_export_stem(also_folder=has_children, keep_tail=!exclude_node_id)`；空父节点折叠为文件夹，`include_empty_parents` 控制是否额外写文件；扁平去 id 模式走层级名 + `unique_export_stem(keep_tail=true)`；扁平带 id 模式层级名尾部挂 `_<id>`，不走去重。
- 根目录（`ct_actions.cc` L498–512）：`clean_from_chars_not_for_filename(new_folder) + "_TXT"`；`prepare_export_folder(dir, name, overwrite)` 处理冲突后缀/覆盖移除。
- 文件名净化（`ct_misc_utils.cc` L202–271）：`/ \`→`-`；`* ? : < > | " \n \r` 删除；trim；空格→`_`；`make_portable` 剥尾点/空格、保留名加 `_` 前缀、空 → `_`；保留名 `CON/PRN/AUX/NUL/COM1..9/LPT1..9`（点截断前、大写比较）。
- 去重与截断（同文件 L215–271/L287–329）：`utf8_truncate` 字节边界对齐、keep tail 切开头；`truncate_portable` 二次裁剪；去重键 = 规范化折叠后的 stem 与 stem+扩展名双槽位。
- LaTeX 剥包装（`ct_export2txt.cc` `get_latex_plain`）：`begin_doc2 = begin_doc + 17`（标记 16 字符，额外一步跳过随后换行），`end_doc - 1` 排除尾随换行；标记缺失/配对失败时保留原文。
- 单文件覆盖（`ct_actions.cc` L470–494）：目标普通文件先 `fs::remove` 再写，无兄弟后缀。
- Oracle 运行期对照：本沙箱未构建 oracle 二进制（无 GTK/构建链），未取得 CLI 退出码/文案；行为对照以源码静态核对 + 仓库内冻结参考字节为准（规格 §6.1/§6.3）。

## 5. 已知差异处置复核（KD-04/05/06/09/15/H-04）

- **KD-04（文件名消毒）**：所有落盘 stem 经 `portable_filename`/`unique_export_stem` 净化；恶意节点名用例断言无 `..` 组件；未把 `NodeData.name` 直接拼入路径。
- **KD-05/KD-06（double underline / invisible 层级）**：样式在 txt 整体丢弃，不为此扩展 core；产物不保留这些样式信息。
- **KD-09（脚注 token）**：`[^...]` 按原文文本输出，未结构化。
- **KD-15（坏 XML 兜底）**：`PARSING ERROR` 文本按节点正文原样导出；SourCherry 用例断言命中。
- **H-04（绝对路径归一化）**：txt 产物不含源绝对路径；链接路径字段按显示文本/静默规则处理，未引入新的路径输出。
- 未改 `known-diffs.md`。

## 6. 残余风险与 OBS 登记

| 编号 | OBS 内容 | 状态 |
| --- | --- | --- |
| O1 | 去重键以 `to_lowercase()` 近似 NFC + casefold；非拉丁/兼容字符碰撞可能与上游不完全一致 | **保留登记**（规格 §8.2 项 5）。基线禁止新依赖；极端 Unicode 名差异转后续版本。 |
| O2 | 路径/文件名余量按 UTF-8 字节计量，上游按 UTF-16 长度；极端长名截断边界可能不同 | **保留登记**（D4）。字节上界不低于 UTF-16 长度；未观测 fixture 命中。 |
| O3 | 缺口令打开 `.ctx`/`.ctz` 的上游 CLI 行为未取证（挂起/对话框/退出码/文案） | **保留登记**（规格 §8.2 项 1）。本侧 `InvalidOption` 早返，不挂起；T3.6 对齐 CLI 时复核。 |
| O4 | 空文档、全净化字符节点名等极端样例上游无 fixture；Rust 口径由合成单测固化 | **保留登记**（规格 §8.2 项 2）。待 oracle 可用后补运行期对照。 |
| O5 | 表格之间单空格行来源未完全定位；本批提取结果与参考 fixture 字节一致，未见差异 | **基本关闭**。若后续 fixture 变化复现差异，再登记 known-diffs。 |
| O6 | `h_rule` 自定义配置未读取；规则线冻结 33 个 `~` | **保留登记**（规格 §8.2 项 4）。T6.x 首选项集成后复核。 |
| O7 | 上游写失败收集后抛 `runtime_error`、app 层捕获仍 exit 0；本侧以 `Result` 返回结构化错误，CLI 退出码映射未做 | **保留登记**。退出码归属 T3.6；`WriteFailed` 只收集已失败路径，报告只含成功写入文件。 |
| O8 | 表格片段 quick-xml 解析在异常 XML 上静默退出当前片段（不 panic）；单元格文本不含内嵌富文本标签语义 | **保留登记**。上游表格矩阵同为止存纯文本；解析失败不 panic，空矩阵产出空串。 |
| O9 | 非 UTF-8/OsStr 文件名：`to_string_lossy` 降级；不做 OsStr 级命名保留 | **保留登记**。与基线其他落盘层口径一致。 |

补充：本批未在运行的 GUI 捕获真实导出目录清单；fixture 覆盖以仓库内冻结参考字节为准；`MULTI_NODE_TEST_FIXTURE.ctd`（46 节点）仅做导出成功与文件数断言，未逐字节比对（规格 §6.3 标注）。

## 7. 给后续复核的审查要点

- **API 冻结一致性**：`TxtExportOptions`/`TxtExportReport`/`TxtExportError` 字段、函数签名、错误变体是否与 `txt-export.md` §1 逐字一致；有无多余公开类型/变体/字段；错误类型是否满足 `Debug + Display + Error + Send + Sync + 'static'`；`#[source]` 链是否保留。
- **布局与命名**：三形态（单文件/扁平/子目录镜像）文件清单与层级；根目录名 `clean + "_TXT"` 与 `002` 后缀/overwrite 移除；层级名 `--` 拼接与 `_<id>` 尾部；去重后缀 ` (n)`；保留名前缀；空名 `_`；142 字节截断保留尾部与标量边界。
- **渲染正确性**：前序顺序；标题深度；槽拼接偏移；共享节点标题/正文分离；CodeBox/表格/LaTeX 规则线与换行；表头提头；空单元格占位；图片/锚点/嵌入文件/链接静默；节点尾部双换行。
- **分派与错误**：目录/扩展名识别；ctb/ctd/crypt/multifile 加载器错误打包；`UnsupportedFormat`/`InvalidOption`/`Storage`/`Io`/`WriteFailed` 分类；缺口令早返不挂起；不产半成品目录。
- **路径安全**：净化字符集是否恰好 `/ \`→`-`、`* ? : < > | " \n \r` 删除；有无 `..` 组件/路径拼接越界；文件名不含目录分隔符。
- **边界冻结**：无 html/pdf/导入器/CLI 退出码逻辑；无资源副本/索引/书签；不读时钟/环境变量/主目录；无 `unsafe`；无新三方依赖；`Cargo.toml`/`Cargo.lock` 未变；未触碰 `html*.rs` 与其他 crate。
- **测试独立性**：tempdir 隔离、无固定路径/时钟依赖；fixture 只读；oracle 门在二进制缺失时跳过不阻塞；31 个单测是否覆盖 §5/§9 B 要点与全部冻结场景。
- **写域隔离**：`git diff` 仅含 `txt*.rs`、`lib.rs` 最小导出行与 T3.2 三份文档；未触碰 ct-core/ct-format/ct-storage/ct-testkit/ct-import/ct-cli/fixtures/脚本/状态文件/锁文件。

## 8. 独立 C 复核结论（A0 回填）

- 待 C 独立 AV 审查回填；本批次为 B 实现交付，审查报告路径与结论由 A0 补充。
