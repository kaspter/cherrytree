# T2.2 验证记录（本地 B2 门禁 + 规格对照 + Oracle 互读 + C 复核收口）

- 结论：**本地 PASS；R1/R2 独立 C 复核均 PASS with minors**（无 BLOCKER/MAJOR；R1 MINOR-1/2 在 `e4b9338b` 关闭，R2 MINOR-R2-1 在 `99a3ff3b` 关闭，复跑全绿；oracle 三份 ctd 互读 exit 0、HTML 导出零差异）
- 被验分支：`agent/T2.2`（基线 `reimpl` @ `ac7ad834`；代码提交 `2ba7b9a8`；R1 修复 `e4b9338b`；R2 修复 `99a3ff3b`；docs 提交见本批次收尾）
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；cargo/rustc 1.101.0；复核日期 2026-12-27
- 复核范围：`crates/ct-storage/src/ctd/write.rs`、`write_anchors.rs`、`write_tests.rs`、`ctd/mod.rs`、`crates/ct-storage/Cargo.toml`、`Cargo.lock` 单条 path 边；未改 `read.rs`、ctb/crypt/multifile、ct-core、ct-format、ct-testkit、fixtures、门禁脚本、`status.json`、`known-diffs.md`。

## 0. C 复核结论（R1 `/tmp/ct-t22-c-review.md`；R2 `/tmp/ct-t22-c-review-r2.md`）

- R1 复核对象：`agent/T2.2` @ `417f6363`；隔离 worktree `/tmp/ct-av-t22`、独立 target；16 个对抗探针 + 原版 oracle 互读。R2 复核对象：增量 `417f6363..b3791f24`，隔离 worktree `/tmp/ct-av-t22-r2`、独立 target `/tmp/ct-av-t22-target`；探针 `av_r2_*`。
- 结论：两轮均 **PASS with minors**，无 BLOCKER / MAJOR。MINOR-1（节点 name/tags/prog_lang 未扫 C0）、MINOR-2（保留表格片段未扫 C0）已在 `e4b9338b` 关闭；MINOR-R2-1（`SpanStyle.foreground`/`background` 自由串未扫）已在 `99a3ff3b` 关闭并补负向/hex 放行单测；OBS-1 自闭合形式、OBS-2 core 先拒、OBS-3 故障注入、OBS-4 畸形片段、OBS-5 边界上限、OBS-6 子串检查、OBS-7 书签存在性/`..` 均按既有口径保留为后续硬化项。

## 1. 写域与合规

- `git diff --name-only ac7ad834..HEAD`（代码提交后）：`Cargo.lock`、`crates/ct-storage/Cargo.toml`、`crates/ct-storage/src/ctd/mod.rs`、`write.rs`、`write_anchors.rs`、`write_tests.rs`；`docs/rust/spec/ctd-write.md` 为前序 docs 提交 `d6a5b8e2` 已有内容，非本任务改动。
- 生产依赖：仅新增 workspace 本地 `ct-format = { path = "../ct-format" }`；无 baseline 外三方生产依赖。
- `unsafe`：workspace 与 crate root `#![forbid(unsafe_code)]` 生效；unsafe 守卫通过，无 `unsafe`/`no_mangle`。
- 未读取系统时钟；未做文件名消毒（KD-04 归 T3.x）；未写备份；未改读取器语义。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage ctd_write --offline --locked` | 0 | **22 passed, 0 failed, 0 ignored**（`99a3ff3b` 后复跑） |
| 2 | `cargo test -p ct-storage --offline --locked` | 0 | **76 passed, 0 failed**（读侧既有 54 个测试无回归） |
| 3 | `cargo run -p ct-testkit --offline --locked -- compare` | 0 | `fixture_count=10, exact=true, difference_count=0` |
| 4 | `cargo run -p ct-testkit --offline --locked -- compare --with-timestamps` | 0 | 10 个 fixture 全部 exact，`difference_count=0` |
| 5 | `bash scripts/check.sh` | 0 | `[check] all checks passed`：依赖守卫 OK、unsafe 守卫 OK、fmt OK、clippy `-D warnings` OK、全 workspace 测试绿 |

## 3. 规格 / 实现对照抽查

| 检查项 | 规格（ctd-write.md） | 实现位置 | 实测 |
| --- | --- | --- | --- |
| 公共 API | §1.1：`render_ctd`/`save_ctd` 签名、导出在 `ct_storage::ctd` | `write.rs` 108/128；`ctd/mod.rs` 导出 | 签名与规格一致；22 个单测经公开 API 调用 |
| 错误变体 | §1.3：Io/InvalidPath/InvalidDocument/MissingMaster/SharedMasterCycle/InvalidAnchorOffset/InvalidTable/Unsupported/InvalidControlChar/Core | `write.rs` 23–101 | 变体一一对应；thiserror；`Core` 由 `#[from] ct_core::CoreError` 兼容 |
| XML 外壳 | §3.1：无 BOM 声明、`<cherrytree>` 根、`<bookmarks>` 在节点前、前序递归 | `write.rs` `render_ctd`/`write_node` | 空文档断言无 `<node`；bookmarks 标签先于节点；合成树层级往返相等 |
| 16 项节点属性 | §3.2：顺序、`master_id="0"`、bool `1/0`、十进制 icon、`#rrggbb`、空串恒写 | `write.rs` 324–347 | fixture 严格往返相等；合成文档字段语义比对通过 |
| 共享节点 | §3.3：只写 `unique_id`+`master_id`，子节点递归为其子节点 | `write.rs` 306–317 | 共享标签行无 `name=`/`tags=`；node4 作为 node3 子节点保留；读回共享链指向 master |
| 富文本 | §4.1：复用 `render_node_markup`，剥声明与 `<node>` 包装，不二次重排 | `write_anchors.rs` `render_slots` | 三 fixture 严格往返；样式/链接往返相等 |
| 锚点逆变换 | §4.3：`raw = normalized + k`，k 仅计持久化锚点，同 offset 保序，`normalized <= char_len` | `write_anchors.rs` `render_anchors`/`validate_content` | 两组向量单测固化：node5 `28/38/47/48/57/74/92 → 28/39/49/51/61/79/98`；MULTI `18/27/36 → 18/28/38`；越界 → `InvalidAnchorOffset` |
| CodeBox | §4.4：8 项属性、空语法 `plain-text`、文本转义 | `render_codebox` | 合成 codebox 往返；空语法单测经 escape 路径覆盖 |
| 表格 | §4.5：重建开标签、`col_widths` 回读、`<row>/<cell>` 逐字复制、无 row/cell → `InvalidTable` | `render_table`/`extract_col_widths`/`table_inner`/`validate_table_snippet` |  fixture 表格往返相等；`<table/>` 负向用例 → `InvalidTable` |
| encoded_png | §4.6：anchor 仅 Collapsed 写 `state="coll"`；PNG link 恒写；LaTeX `__ct_special.tex`；embfile 文件名/time/blob | `render_png`/`render_anchor`/`render_latex`/`render_embfile` | 合成文档四类往返；base64 单行；无 `sha256sum` 残留 |
| 转义 | §6.1–6.3：文本 `& < >`；属性 `"` 与换行/回车/tab 数字引用；C0/0x7F 拒绝 | `escape_text`/`escape_attr`/`check_control_char` | 转义单测覆盖 name/tags/syntax/link/foreground/background/text/table cell；U+0001/U+000B/U+007F → `InvalidControlChar` |
| 原子落盘 | §7.2：内存渲染 → 同目录临时文件 → flush/sync_all → rename；失败清理临时文件、原文件不变；无备份 | `save_ctd` | 成功往返字节可读；父目录缺失/父为文件 → `InvalidPath` 且种子文件不变 |
| 校验顺序 | §7.1：id/链 → offset → 表格 → 类别 → 控制字符 | `validate` 顺序实现 | 各负向用例落到对应变体 |

## 4. Oracle 互读证据（[O]）

- Oracle 二进制：`/home/user/Doubao/chats/38461984709403650/cherrytree/out/oracle-src/build/cherrytree`（CherryTree 1.7.4，由 `CT_ORACLE_BIN` 覆盖脚本默认路径；脚本默认路径在本工作树 `out/` 下不存在）。
- 往返样例：三份 ctd fixture 分别 `load_ctd → save_ctd` 写出（R2 样本 `/tmp/ct-t22-oracle/v3/`：`test_документ.ctd` 10,871 字节、`MULTI_NODE_TEST_FIXTURE.ctd` 86,735 字节、`test_pdf_unicode_link.ctd` 817 字节）。
- 命令（原版读往返样例导出 HTML）：
  ```
  CT_ORACLE_BIN=.../cherrytree bash scripts/oracle/cherrytree.sh \
    --export_to_html_dir <html_dir> --export_overwrite <written.ctd>
  ```
  三份均 exit 0；日志含 `file to export: …`、`html export to: …`、`export is done, closing app`；`dvipng: not found` 仅出现在含 LaTeX 的 `test_документ.ctd`，为可选位图依赖缺失，非致命。
- 比对：原版分别导出原 fixture 与往返样例，逐目录 `diff -rq`：

| 写出文件 | 原版导出 exit | 原 fixture 导出 exit | 文件数（原/往返） | `diff -rq` |
| --- | --- | --- | --- | --- |
| `test_документ.ctd` | 0 | 0 | 17 / 17 | 零差异 |
| `MULTI_NODE_TEST_FIXTURE.ctd` | 0 | 0 | 51 / 51 | 零差异 |
| `test_pdf_unicode_link.ctd` | 0 | 0 | 5 / 5 | 零差异 |
- 读回：testkit compare 往返投影 `exact=true, difference_count=0`。

## 5. 已知差异处置复核

- KD-01/02：写侧拒绝重复 id 与空表，未静默改号/补行。
- KD-05/06/07：core bool 归一化序列化（`single`/`true`/`true`），层级与 double 区分仍按既有接受口径转后续。
- KD-08：富文本属性顺序由 ct-format 固定，语义等价。
- KD-04：写侧不消毒文件名，留 T3.x 落盘层。
- 未改 `known-diffs.md`；M1 登记条目无需在本任务更新结论。

## 6. 残余风险（交 C 复核重点）

1. **故障注入未覆盖**：rename/sync 系统级失败未做故障注入；临时文件清理依赖 tempfile crate drop 语义，失败路径仅以两条 InvalidPath 用例与成功往返间接覆盖。
2. **表格片段保真边界**：`<row>/<cell>` 内部逐字复制；片段整体已做 C0 控制字符扫描（MINOR-2 已收口）。残余边界：片段仅做 row/cell 子串存在性检查，不做 XML 良构解析，畸形片段（缺闭合标签）仍会逐字复制（OBS-4/OBS-6，设计如此）。
3. **书签目标存在性**：写侧只校验书签 id 为正，未校验目标节点存在（规格 §3.5 未要求存在性校验）；上游 GUI 正常路径不会产生悬空书签。
4. **严格相等 vs 语义相等**：三 fixture 走 `Document` 严格 `PartialEq` 往返；合成模型走语义比对（读侧会做相邻块合并、共享内容克隆、`storage_kind` 归一化），两者口径差异已在单测 helper 中显式隔离。
5. **富文本块合并**：读侧合并相邻块；写侧按 Block 逐槽输出，往返后块数可能与原合成模型不同，纯文本与样式/链接不丢（canonical 口径下等价）。
6. **Oracle 覆盖范围**：三份 ctd fixture（`test_документ.ctd`、`MULTI_NODE_TEST_FIXTURE.ctd`、`test_pdf_unicode_link.ctd`）均已跑原版 CLI 导出且 HTML 零差异；非 ctd 格式（ctb/ctx/ctz/multifile）不在 T2.2 写侧范围。

## 7. 给 C1/C2 的审查要点

- 错误集合是否与 §1.3 冻结一致，有无多余 public 变体/字段；`CtdWriteError` 是否满足 Send+Sync+'static。
- 逆变换 k 计数是否在所有持久化分支上正确（Link 不计入 k，且提前拒绝）；offset 上界是否按标量长度而非字节长度。
- 表格 `col_widths` 回读与内部片段逐字复制是否存在字符串切片越界/属性误匹配；`table_inner` 对无 `</table>` 的防御是否充分。
- 原子落盘：临时文件目录、权限、rename 语义；失败路径是否保证原文件不变；有无残留临时文件。
- 是否有任何对 `read.rs` 读取语义、ct-core/ct-format 模型或 fixtures 的隐式依赖/修改；锁文件 diff 是否仅一条 path 边。
- 转义与控制字符边界是否与 §6.3 区间完全对齐；空串属性是否全部恒写。
- 单测独立性：临时目录清理、无环境依赖、不依赖系统时钟；负向用例断言的变体字段是否正确。
- **复核收口**：MINOR-1（节点 `name`/`tags`/`prog_lang` 漏扫 C0）、MINOR-2（保留表格片段 `Table.text` 漏扫 C0）已在 `e4b9338b` 修复；MINOR-R2-1（span `foreground`/`background` 漏扫 C0）已在 `99a3ff3b` 修复。全量字段穷举自查清单见 `reports/T2.2.md` §5：span 文本/link/foreground/background、codebox 文本/语法、PNG link、anchor 名、LaTeX 源码、embfile 文件名均已扫；书签 id、枚举、justification、Rgb24 hex、base64 blob、固定 token/常量由 XML 构造安全，不在扫描范围。

## 8. 独立 C 复核结论（A0 回填）

- **最终结论：PASS，可合并，无 BLOCKER/MAJOR/未关闭 MINOR**（R3 复核 commit `10da2615`，隔离 worktree `/tmp/ct-av-t22-r3`，报告 `/tmp/ct-t22-c-review-r3.md`；R1/R2 报告 `/tmp/ct-t22-c-review.md`、`/tmp/ct-t22-c-review-r2.md`）。
- 独立复跑（全部 exit 0）：`ctd_write` **22 passed**；`ct-storage` **76 passed**（读侧 54 无回归）；`compare`/`--with-timestamps` 10 fixtures exact、0 diff；`check.sh` 全绿；oracle 1.7.4 三份 ctd（`test_документ.ctd`/`MULTI_NODE_TEST_FIXTURE.ctd`/`test_pdf_unicode_link.ctd`）导出 17/51/5 文件与原 fixture 零差异（仅 `<title>` 随输入文件名）。
- 独立核对：写域干净、仅 `ct-format` path 边、无 unsafe/新三方依赖；`CtdWriteError` 为 `Send+Sync+'static`；node5 `28/39/49/51/61/79/98 → 28/38/47/48/57/74/92` 与 MULTI `18/28/38 → 18/27/36` 逆变换向量独立复算一致；16 个 C 自研探针覆盖同 offset 多锚点、空表、瞬态 Link、空 blob、悬空书签、畸形表格、KD-04 越界文件名、属性/文本转义、原子失败保文件无残留；R2/R3 探针确认节点属性、表格片段、span foreground/background 的 C0 拒绝与合法 TAB/LF/CR/hex 放行，字段穷举审计无遗漏。
- 修复链：`e4b9338b`（MINOR-1/2）→ `b3791f24`（docs）→ `99a3ff3b`（MINOR-R2-1）→ `10da2615`（docs/字段清单）。
- 剩余仅 OBS（不阻断）：共享空节点开/闭标签形式、重复/零 id 由 core 先拒、rename/sync 故障注入未覆盖、畸形保留片段逐字复制（§4.5 设计）、递归深度与 `offset+k` 无界、表格片段仅子串检查、书签目标存在性/`..` 未校验；OBS-3/4/5/6 纳入 T2.4 属性测试与后续硬化清单。
- 合并记录：`710a9b73 merge: T2.2 ctd writer`（reimpl）；合并后集成复跑 `ct-storage` 92 passed、10 fixtures compare `difference_count=0`、`scripts/check.sh` 全绿。
