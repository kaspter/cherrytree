# T3.5 验证记录（本地门禁 + 规格对照 + 上游静态取证 + 整改复核）

- 结论：**C 审查 4 项 MAJOR 与指定 MINOR 已整改，本地门禁全绿；待 C 独立复审与 A0 合并**（ct-import 49 passed，workspace 355 passed，`check.sh` 全绿）
- 被验分支：`agent/T3.5`（C 审查基线 `f3d4fd2b8c07d3d3fb58ca3bd56aa109edcc1e9b`；整改 commit 见收尾 `git log`）
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；cargo/rustc 1.101.0；复核日期 2026-12-27
- 复核范围：`crates/ct-import/src/**`、`crates/ct-import/tests/**`；未改 `ct-core/**`、`ct-format/**`、`ct-storage/**`、`ct-testkit/**`、fixtures、`scripts/**`、`status.json`、`known-diffs.md`、`Cargo.toml`/`Cargo.lock`。

## 1. 写域与合规

- 生产依赖：复用既有基线清单（`base64`、`ct-core`、`ct-format`、`quick-xml`、`rusqlite`、`sha2`、`thiserror`； dev: `ct-storage`、`tempfile`）；**未新增** baseline 外三方依赖；源码未 `use` `regex`/`encoding_rs`/`scraper`/`html5ever`/image crate。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 生效；unsafe 守卫通过，全 crate 无 `unsafe`/`no_mangle`；每个 `tests/*.rs` 也带 `#![forbid(unsafe_code)]`。
- 未读系统时钟、未访问网络、未展开环境变量/主目录；输入目录只读；不写回源文件。
- 规格变更：整改阶段未改冻结 API、签名、错误变体；`spec/importers.md` 本批次未改动。
- 未用依赖：`rusqlite`/`sha2`/`ct-format` 在 v1 导入路径未被 `use`，属既有基线清单，本轮按约束未改 `Cargo.toml`，登记待后续清理。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-import --offline --locked` | 0 | **49 passed, 0 failed, 0 ignored**（48 集成 + 1 lib 单测） |
| 2 | `cargo test --workspace --offline --locked` | 0 | **355 passed, 0 failed**（其余 crate 无回归） |
| 3 | `cargo fmt --all --check` | 0 | 无 diff |
| 4 | `cargo clippy --workspace --all-targets -- -D warnings` | 0 | ct-import 代码零错误；清单级 unused-dep 警告为既有基线 |
| 5 | `bash scripts/check.sh` | 0 | `[check] all checks passed`：依赖守卫 OK、unsafe 守卫 OK、fmt OK、clippy `-D warnings` OK、workspace 测试绿 |

### 2.1 实测输出摘录（ct-import 按测试二进制）

```
Running tests/common.rs .......... 0 passed
Running tests/dispatch.rs ........ 6 passed
Running tests/html.rs ............ 8 passed
Running tests/indented_list.rs ... 3 passed
Running tests/keepnote.rs ........ 2 passed
Running tests/leo.rs ............. 2 passed
Running tests/markdown.rs ........ 7 passed
Running tests/mempad.rs .......... 2 passed
Running tests/notecase.rs ........ 1 passed
Running tests/plain_text.rs ...... 4 passed
Running tests/rednotebook.rs ..... 1 passed
Running tests/tomboy.rs .......... 8 passed
Running tests/treepad.rs ......... 1 passed
Running tests/zim.rs ............. 3 passed
lib 单测 .......................... 1 passed
test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

```
[check] dependency guard ... dependency guard OK
[check] unsafe guard ... unsafe guard OK
[check] cargo fmt --check
[check] cargo clippy -D warnings
[check] cargo test --workspace
[check] all checks passed
```

## 3. 规格 / 实现对照抽查

| 检查项 | 规格（importers.md） | 实现位置 | 实测 |
| --- | --- | --- | --- |
| 统一入口 | §2.3 `import_path(path, format)`；`None`=Auto | `lib.rs::import_path` | 12 分函数全部转发到同一入口；`Auto` 先经 `detect_format` |
| 结果类型 | §2.2 `ImportResult{document,format,source,node_count,warnings}` | `lib.rs` | 字段齐全；`node_count` 不含隐式根与虚拟包装根 |
| 错误类型 | §2.4 四变体 `Io/UnsupportedFormat/InvalidData/Decode`；不 panic | `error.rs` | thiserror 派生；`Io` 带 `#[source]`；构造器齐备 |
| 警告类型 | `ImportWarning{kind,message,node}` | `error.rs` | `in_node` 附加归属节点；kind 为稳定标记 |
| 类型守卫 | §2.3 目录 importer 拒文件、文件 importer 拒目录 | `lib.rs::check_type` | Zim/KeepNote 要求目录；其余要求文件；违例 → `UnsupportedFormat`（`dispatch.rs`） |
| 编码 | §4.1 仅 UTF-8；BOM 剥离；非法 → `Decode` | `common::read_utf8`、`text.rs` | UTF-8 BOM 剥离；UTF-16/32/损坏字节 → `Decode`（`plain_text.rs`） |
| HTML SAX | §6.1 标签/样式映射、空白折叠、实体解码、断块、丢弃脚本/标题/头部 | `html.rs` | fixture H1 `Foo - bar`；`<pre>` 保空白；NBSP 保数量；图片无锚点 + warning；M1 栈探针通过 |
| Markdown | §6.3 标题/列表/粗斜/删除线/链接/围栏 CodeBox/setext/HRULE | `markdown.rs` | fixture 标题/列表/删除线/粗斜齐全；外链 `webs https://google.com`；围栏进 `CodeBox`；`__`=Heavy；setext/HRULE 探针通过 |
| Tomboy | §6.4 title/模板/notebook 归并/样式继承 walker/不良构 | `tomboy.rs` | 8 合成向量覆盖缺 title、模板跳过、父节点归并、两类 `InvalidData`、嵌套样式继承 |
| Zim | §6.5 递归/header 丢弃/token/标题层级/回填 | `zim.rs` | 3 节点树；内部链接回填 `node <id>`；2→H3/3→H2/4→H1/≥5 普通文本；悬空链接 warning |
| KeepNote | §6.6 仅 `page.html`、父目录命名、排除规则、不可读跳过 | `keepnote.rs` | 5 节点树；trash/emptyfolder/__NOTEBOOK__ 不出现；不可读页 `unreadable_note` warning |
| Mempad | §6.7 null 分隔、level 建树、残缺 `InvalidData` | `mempad.rs` | 3 节点树 + 残缺负向用例 |
| IndentedList | §6.8 层级/跳层占位/空行忽略 | `indented_list.rs` | 两级、跳层占位、空行 3 用例 |
| Treepad | §6.9 状态机/level 并入名/无 panic | `treepad.rs` | 两节点 + 正文用例；源码无 `expect` |
| Leo | §6.10 vnode/tnode 关联、悬空 gnx、正文原样 | `leo.rs` | 80 节点；malformed XML → `InvalidData`；正文不 trim |
| RedNotebook | §6.11 日期切片/首片段丢弃/h1 为名 | `rednotebook.rs` | 2 节点名/正文/样式对齐 fixture |
| NoteCase | §6.12 anchor 成对切片/尾孤丢弃 | `notecase.rs` | 2 节点；footer 不产节点 |

## 4. 上游静态取证（[S]，`master @ 1d4923ea`，`out/oracle-src/src/ct/`）

- 统一编排/目录包装：`ct_actions_import.cc:471-477` 顶层无内容时 children 直接挂根；`ct_actions_import.cc:434-435` 时间戳取 `time(nullptr)`；`ct_actions_import.cc:356-384` 父节点/编码/下载为 GUI 交互（KD-IM-08）。
- HTML：`ct_parser_html.cc:184-191` 片段包壳；`252-258` 每开标签压样式/空白栈、丢弃 script/title/head/html；`648-775` 图片解码/本地路径守卫；`777-860` 表格矩阵；`531-533` 表格态空白折叠。
- 目录遍历/同名合并：`ct_imports.cc:196-242` `join_subdir_subnote`/`join_parent_dir_subnote`；`ct_imports.cc:175` 根节点。
- KeepNote 排除：`ct_imports.cc:485` `{"__TRASH__", "__NOTEBOOK__"}`。
- Tomboy：`ct_imports.cc:324-328` `system:notebook:` 父节点归并（KD-IM-07）；`335-347` `_curr_attributes` 跨递归样式累积。
- Markdown：`ct_parser_md.cc:66-86` `__`/`**`=Heavy、`_`/`*`=italic、`***`=Heavy+italic；`134-141` setext `==`/`----`；`151-155` HRULE `***`。
- Zim：`ct_parser.cc:585-601` header 到 `Creation-Date:` 丢弃；`603-712` token schema；`646-670` 标题等号计数 `count = 5 − n_eq`；`add_scale_tag`（`ct_parser.cc:203`）输出 `h{level}`。
- Mempad：`ct_parser.cc:477-503`；`ct_imports.cc:504-554` level 建树。
- Leo：`ct_imports.cc:603-609` 虚拟根 `"Leo Root"`。
- RedNotebook/NoteCase：`ct_imports.cc:625-634` 虚拟根；HTML 切片见 `ct_parser_html.cc`。
- Oracle 运行期对照：上游导入仅 GUI，无头模式不提供 import CLI（规格 §5.3）；本任务以源码静态核对 + 独立 fixture/合成向量探针为准，不做 GUI 实测。

## 5. 已知差异处置复核（KD-IM-01…08）

- 全部按规格 §9 v1 边界落地：图片不解码、编码不转码、表格降级文本、时间戳取 0、颜色简化、字典序排序、Tomboy 归并口径、无 GUI 交互。
- 未改 `known-diffs.md`；KD 编号建议由 A0 审核后并入既有 KD 序列登记。

## 6. 残余风险与 OBS 登记

| 编号 | OBS 内容 | 状态 |
| --- | --- | --- |
| KD-IM-09（候选，O1） | KeepNote 回收站额外接受小写 `trash`（eq_ignore_ascii_case），上游字面量仅 `__TRASH__`/`__NOTEBOOK__` | **按 A 裁决保留**。fixture 回收站为小写 `trash/`，当前实现使该节点被排除；是否回退上游严格口径由 A0 定。 |
| KD-IM-10（候选，O3） | 目录顶层包装根：丢弃纯空目录壳、保留单内容包装，与上游运行时一致；规格 §3.2 文字“保留”为另一口径 | **按 A 裁决接受 KD**，待 A0 登记。 |
| O4 | HTML 容错能力：手写 SAX 未覆盖的畸形/嵌套/自闭合边界以不 panic、转 `InvalidData`/降级文本为准；未做浏览器级 HTML5 容错 | **接受**（v1 headless 边界）。 |
| O5 | 表格/图片/脚注结构化信息丢失（KD-IM-01/03） | **接受**（后续任务重建）。 |
| O6 | 非 UTF-8 文件名：basename 转字符串为 None 时回退默认节点名，不做 OsStr 级命名 | **保留登记**（边缘兼容缺口）。 |
| O7 | 并发/可重入：importer 为无状态纯函数，装配在调用方调用线程；无内部锁 | **接受**（规格 §3.5 由调用方串行化）。 |
| O8 | 故障注入：未覆盖系统级读失败/磁盘错误的完整回滚路径；IO 失败直接上抛 `Io`，无部分装配落盘（产物为内存 Document） | **接受**（无写盘侧，回滚语义由上层负责）。 |
| O9（本轮未修） | Zim `//url//` 内 URL 未单独超链接；单引号等宽可能误杀撇号；`<style>` 开标签才切回 Body；`split_first_h1` 未实体解码；Mempad/RN/Treepad 口径宽松差异 | 留后续任务，见报告 §6.3。 |

## 7. 给 C 独立复审的复核要点

- **API 冻结一致性**：`ImportFormat`/`ImportResult`/`ImportError`/`ImportWarning` 字段、12 个分函数签名、错误变体是否与 `importers.md` §2 逐字一致；有无多余公开类型/字段；错误是否满足 `Debug + Display + Error + Send + Sync + 'static`。
- **安全边界**：输入只读；路径穿越/协议阻断（本地图片 `file://`/绝对路径/`../` 不产生锚点）；大小上界；无 `unsafe`；malformed XML/二进制/切片不 panic；目录 importer 不跟随 symlink（`symlink_skipped` warning）。
- **模型口径**：`NodeContent`/span/style/link/CodeBox 构造符合 T1.1/T1.4；内部链接回填仅命中同文节点；未解析内部链接给 warning；纯文本/富文本语法归类正确；`ts=0`、tags 空、根挂 `NodeId::ROOT`。
- **MAJOR 回归探针**：M1 `<b><p>para</p> after</b>`；M2 `<bold>ab <italic>cd</italic> ef</bold>`；M3 `__Bold__`；M4 合成向量 2/3/4/≥5 等号层级。
- **逐格式规则对照**：以规格 §6.1–6.12 与上游源码行号逐格式核对；fixture 期望树独立构造（不复用实现代码）。
- **不回归**：workspace 全量测试、`check.sh`；既有 ct-format/ct-storage 用例不受影响。
- **写域隔离**：`git diff` 仅含 `ct-import/**` 与允许文档；未触碰其他 crate、fixtures、scripts、status.json、known-diffs.md、Cargo.toml/lock。

## 8. 独立 C 复核结论（A0 回填）

- 首轮 C 审查：FAIL（0 BLOCKER / 4 MAJOR / 11 MINOR / 11 OBS），报告 `/tmp/ct-t35-c-review.md`。
- 本轮：4 项 MAJOR（M1–M4）与裁决清单内 MINOR 已整改，探针与负向向量落库；待 C 独立复审回填通过/遗留结论。

## 9. 合并记录（A0 回填）

- 待合并后回填：合并 commit、合并后 workspace 全量测试结果。
