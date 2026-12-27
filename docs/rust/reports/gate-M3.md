# Gate M3 记录（headless 功能波次）— 自动判定 PASS

- 时间/触发：2026-12-27（UTC+8）；T3.1、T3.2、T3.3、T3.4、T3.5、T3.6 全部完成并通过独立 C 审查、已合入 `reimpl`。
- AH/北仑选定 T3.4 P2 `printpdf 0.14.0`（`docs/rust/plan/decisions.md` D7，`MIT AND BSD-3-Clause`，`default-features=false, features=["png"]`）；A0 更新依赖基线并关闭 `blockers.md` T3.4 blocker。
- 自动判定：`bash scripts/gate.sh M3` → `PASS M3: 6 个任务均 done 且检查通过` / `GATE M3: PASS`（exit 0）。
- 放行状态：AH/北仑于 2026-12-27 人工确认通过，接受 KD-CLI-01、KD-CLI-02 与 KD-PDF-01…08；`gates.M3 = passed / approved_by: AH`，合并 `reimpl → RustCT` 并打 annotated tag `m3`。

## 1. 逐任务验收矩阵

| 任务 | 交付摘要 | 独立 C 审查结论 | 关键命令（全部 `--offline --locked`） | exit | 报告 |
| --- | --- | --- | --- | --- | --- |
| T3.1 `ct-search` | 字面量查找/替换库：9 字段、前序/范围/排除/共享 master、span 重建、锚点平移、replace_all、59+3 测试 | 初审 PASS with minors（1 MAJOR 共享节点 + MINOR）→ B 整改 `db57eb38` → 复审 **PASS** | `cargo test -p ct-search`；`cargo test --workspace`；`bash scripts/check.sh` | 0 | `reports/T3.1.md`、`verify-T3.1.md`；C 报告 `/tmp/ct-t31-c-review.md` |
| T3.2 TXT 导出 | `TxtExportOptions`/`export_txt_document`/`export_txt_dir`；单文件/扁平/子目录三形态、命名净化/去重/截断、字节一致矩阵 | 初审 FAIL（M1 多字节截断 panic + 6 MINOR）→ B 整改 `ef74314e` → 复审 **PASS with minors**；5 fixtures BYTE_MATCH、目录 0 diff | `cargo test -p ct-export`；`bash scripts/check.sh` | 0 | `reports/T3.2.md`、`verify-T3.2.md`；C 报告 `/tmp/ct-t32-c-review.md` |
| T3.3 HTML 导出 | 目录+单文件模式、资源清单、静态资源内嵌、链接重写、overwrite/`_HTML002` | 初审 FAIL（MAJOR index 导航树重复展开 + 7 MINOR）→ B 整改 `f7e95c65` → 复审 **PASS with minors**；oracle 14 组清单一致、HTML 归一化 0 差异 | `cargo test -p ct-export`；`bash scripts/check.sh` | 0 | `reports/T3.3.md`、`verify-T3.3.md`；C 报告 `/tmp/ct-t33-c-review.md` |
| T3.4 PDF 导出/打印 | P2 `printpdf 0.14.0`（A0 `4827313f` 预置依赖与 D7/spec v1.1 §7；B `c8a1d5a6` 实现 `crates/ct-export/src/pdf.rs`，`f8b1f27c` 文档；A4 排版/字体/链接/图片/代码框/表格/页脚/确定性） | **单轮聚焦 C/AV：PASS with minors**（无 BLOCKER；1 项潜在 MAJOR：前向内部 Node 链接降级，登记 KD-PDF-07 非阻断跟进；7 项 MINOR 记 KD-PDF-08） | `cargo test -p ct-export`（69 passed，pdf 14 例）；`cargo test --workspace`（511 passed）；fmt/clippy/check.sh；外部抽查 unicode 链接 1 页 4 条 `/URI` 逐串一致、`%%EOF`、双跑 SHA-256 一致 | 0 | `reports/T3.4.md`、`verify-T3.4.md`、`handoff/T3.4.md`、`spec/pdf-export.md`；C 报告 `/tmp/ct-t34-c-review.md` |
| T3.5 12 个导入器 | HTML/纯文本/Markdown/Tomboy/Zim/KeepNote/Mempad/IndentedList/Treepad/Leo/RedNotebook/NoteCase；49 tests | 初审 FAIL（4 MAJOR + MINOR）→ B 整改 `f099186c` → 复审 **PASS** | `cargo test -p ct-import`；`cargo test --workspace`；`bash scripts/check.sh` | 0 | `reports/T3.5.md`、`verify-T3.5.md`；C 报告 `/tmp/ct-t35-c-review.md` |
| T3.6 `ct-cli` 选项 | 选项矩阵对齐 `ct_app.cc`、TXT/HTML 装配、退出码 0/1/2、selftest 八组、25 tests | 初审 PASS with minors（4 MINOR）→ B 整改 `c70dbcf0` → 复审 **PASS** | `cargo test -p ct-cli`；`cargo run -p ct-cli -- selftest`；`bash scripts/check.sh` | 0 | `reports/T3.6.md`、`verify-T3.6.md`；C 报告 `/tmp/ct-t36-c-review.md` |

## 2. 收口基线（A0 在合并后的 `reimpl` 最终工作树验证）

环境：Linux，`CARGO_NET_OFFLINE=true`，全部 `--offline --locked`，共享 `CARGO_TARGET_DIR=/tmp/ct-t34/target` 复用构建缓存。

| # | 命令 | exit | 实测结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-export --offline --locked`（B/C 各在一次聚焦验收中执行） | 0 | **69 passed / 0 failed**（含 pdf.rs 14 例） |
| 2 | `cargo test --workspace --offline --locked`（B/C 各一次） | 0 | **511 passed / 0 failed** |
| 3 | `bash scripts/check.sh`（A0 合并后最终一次） | 0 | 依赖守卫、unsafe 守卫、fmt、clippy `-D warnings`、workspace 全量测试全绿；末行 `[check] all checks passed` |
| 4 | `bash scripts/gate.sh M3`（提交后 clean worktree） | 0 | `PASS M3: 6 个任务均 done 且检查通过`；`GATE M3: PASS` |

## 3. 关键缺陷与根因关闭

- **T3.1 MAJOR（共享节点）**：B 抽 `resolve_effective_entry{,_mut}` 统一解析 master 并补 S-51~S-54；复审 PASS。
- **T3.2 M1（panic）**：多字节节点名截断裸字节切 `&str`；B 改 `utf8_truncate` 边界对齐并扣 `.txt` 余量；复审 PASS。
- **T3.3 MAJOR（index 导航树）**：根层误用全量 preorder 导致 `<li>`/href 重复；改为仅根直接子节点递归；复审与 oracle `<li>` 10/46/1 一致、HTML 归一化 0 差异。
- **T3.5 4 MAJOR**：HTML 样式帧栈失衡、Tomboy 嵌套样式不继承、MD `__text__` 误判斜体、Zim 标题层级倒置；B 按上游源码修复并加回归；复审 PASS。
- **T3.6 4 MINOR**：裸二进制 selftest panic、R6 u64 vs i64、basename 兜底 `"document"`、目录判定跟随 symlink；B 全部修复；复审 PASS。
- **T3.4 P2 收口**：A0 `4827313f` 完成 D7/spec v1.1 §7/Cargo 预置与 blocker 关闭；B `c8a1d5a6`/`f8b1f27c` 实现并外部核验（5 fixtures 文本覆盖 1.0000、`test_pdf_unicode_link.ctd` 1 页 4 URI、两次 SHA-256 一致）；C 单轮聚焦审查 PASS with minors；合并 `6e7dddc3`。非阻断跟进项已记 `known-diffs.md` §4.7（KD-PDF-01…08），按北仑提速指令不扩大 T3.4 返工范围。
- **写域/安全/许可**：T3.4 B 仅改 `pdf.rs`、`lib.rs` 与三份文档；无 `unsafe`、生产无 `unwrap/expect/panic`、无 env/HOME/时钟读取；printpdf 传递闭包均为 MIT/Apache/BSD/Zlib/0BSD/Unlicense 宽松许可，无 fontconfig/GTK/Pango/azul 系统绑定。

## 4. 已知差异复核（`docs/rust/spec/known-diffs.md` §4）

- 已登记：KD-S1–S7、KD-TXT-01–05、KD-20/KD-HTML-01–07、KD-IM-01–10、KD-CLI-01–04；T3.4 新增 **KD-PDF-01…08**（空行/换行度量、代码/表格分页、RTL、EmbFile 图标、相对路径 URI、整字体嵌入、前向内部链接降级、C MINOR 汇总）。
- 待 AH 人工确认（不阻断自动 Gate）：KD-CLI-01（导出失败 exit 1 vs 上游 0）、KD-CLI-02（`--version` `0.1.0` vs `CherryTree 1.7.4`）、KD-PDF-06 字体子集化瘦身是否后续评估、KD-PDF-07 前向内部链接后续两趟排版修复排期。
- M3 Gate 人工确认点（计划 §10.4）：PDF 导出语义差异接受（KD-PDF-01…08），HTML/TXT 差异已登记，均不阻断。

## 5. 自动 Gate 结果与结论

- `bash scripts/gate.sh M3`（最终提交后 clean worktree）：**PASS**，6 个任务 state=done、无 blocker、报告文件存在、last_check.exit=0；`blockers.md` 无 open blocker；`known-diffs.md`/`acceptance.md` 存在；无跟踪 `out/`、无 >1MB 入库文件。
- **结论：M3 Gate 自动判定通过，待 AH/北仑人工确认后合并 `reimpl → RustCT`、打 tag `m3`；在此之前未合并 `RustCT`、未打 `m3`。**
## 6. AH/北仑人工确认与发布

- AH/北仑确认：接受 KD-CLI-01、KD-CLI-02 及 KD-PDF-01…08；KD-PDF-07 排入后续 PDF 迭代做两趟排版修复，KD-PDF-06 字体子集化瘦身后续评估。
- `status.json` 的 `gates.M3 = passed / approved_by: AH`；合并 `reimpl → RustCT`，annotated tag `m3`；推送 `RustCT`、`m3`、`reimpl` 并复核远端。
