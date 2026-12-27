# Gate M3 记录（headless 功能波次）— 待 AH 裁决 T3.4 依赖后完成

- 时间/触发：2026-12-27（UTC+8）；T3.1、T3.2、T3.3、T3.5、T3.6 已完成并通过独立 C 审查并合入 `reimpl`；T3.4 因新增 PDF/字体依赖未获 AH 批准而处于 `blocked`。**M3 Gate 尚未通过，`status.json` 的 `gates.M3` 保持 `pending / approved_by: null`；未合并 `reimpl → RustCT`、未打 tag `m3`。**
- 说明：按计划 §8.4/§16，引入新依赖须 AH 批准；当前阻塞项已登记 `docs/rust/plan/blockers.md`，A0 不自行修改 Cargo。

## 1. 逐任务验收矩阵

| 任务 | 交付摘要 | C 独立审查结论 | 关键命令（全部 `--offline --locked`） | exit | 报告 |
| --- | --- | --- | --- | --- | --- |
| T3.1 `ct-search` | 字面量查找/替换库：9 字段、前序/范围/排除/共享 master、span 重建、锚点平移、replace_all、59+3 测试 | 初审 PASS with minors（1 MAJOR 共享节点 + MINOR-1/3/4/5/6）→ B 整改 `db57eb38` → 复审 **PASS** | `cargo test -p ct-search --offline --locked`；`cargo test --workspace`；`bash scripts/check.sh` | 0 | `reports/T3.1.md`、`verify-T3.1.md`；C 报告 `/tmp/ct-t31-c-review.md` |
| T3.2 TXT 导出 | `TxtExportOptions`/`export_txt_document`/`export_txt_dir`；单文件/扁平/子目录三形态、命名净化/去重/截断、字节一致矩阵 | 初审 FAIL（M1 多字节截断 panic + 6 MINOR）→ B 整改 `ef74314e` → 复审 **PASS with minors**；与 oracle 5 fixtures BYTE_MATCH、目录 0 diff | `cargo test -p ct-export --offline --locked`；`bash scripts/check.sh` | 0 | `reports/T3.2.md`、`verify-T3.2.md`；C 报告 `/tmp/ct-t32-c-review.md` |
| T3.3 HTML 导出 | 目录+单文件模式、资源清单（rel_path/size/SHA-256）、静态资源内嵌、链接重写、overwrite/`_HTML002` | 初审 FAIL（MAJOR index 导航树重复展开 + 7 MINOR）→ B 整改 `f7e95c65` → 复审 **PASS with minors**；oracle 14 组文件清单一致、HTML 归一化 0 差异 | `cargo test -p ct-export --offline --locked`；`bash scripts/check.sh` | 0 | `reports/T3.3.md`、`verify-T3.3.md`；C 报告 `/tmp/ct-t33-c-review.md` |
| T3.4 PDF 导出/打印 | A 阶段 spike + spec + 任务卡；无产品实现 | 未进入 C（B 未启动） | 待依赖批准后执行 | — | `reports/T3.4.md`、`spikes/pdf-typography.md`、`spec/pdf-export.md`；**blocked** |
| T3.5 12 个导入器 | HTML/纯文本/Markdown/Tomboy/Zim/KeepNote/Mempad/IndentedList/Treepad/Leo/RedNotebook/NoteCase；49 tests | 初审 FAIL（4 MAJOR：HTML 帧栈、Tomboy 样式继承、MD `__` Heavy、Zim 标题层级 + MINOR）→ B 整改 `f099186c` → 复审 **PASS** | `cargo test -p ct-import --offline --locked`；`cargo test --workspace`；`bash scripts/check.sh` | 0 | `reports/T3.5.md`、`verify-T3.5.md`；C 报告 `/tmp/ct-t35-c-review.md` |
| T3.6 `ct-cli` 选项 | 选项矩阵对齐 `ct_app.cc`、TXT/HTML 装配、退出码 0/1/2、selftest 八组、25 tests | 初审 PASS with minors（4 MINOR）→ B 整改 `c70dbcf0` → 复审 **PASS** | `cargo test -p ct-cli --offline --locked`；`cargo run -p ct-cli -- selftest`；`bash scripts/check.sh` | 0 | `reports/T3.6.md`、`verify-T3.6.md`；C 报告 `/tmp/ct-t36-c-review.md` |

## 2. 收口基线（A0 在 `reimpl` 最终工作树真实运行，merge `cb7556a6`）

环境：Linux，`CARGO_NET_OFFLINE=true`，命令全部 `--offline --locked`。

| # | 命令 | exit | 实测结果 |
| --- | --- | --- | --- |
| 1 | `cargo test --workspace --offline --locked` | 0 | **497 passed / 0 failed**（含 ct-core/format/storage/search/export/import/testkit/cli 等全部 workspace crate） |
| 2 | `bash scripts/check.sh` | 0 | 依赖守卫、unsafe 守卫、fmt、clippy `-D warnings`、workspace 全量测试全绿；末行 `[check] all checks passed` |
| 3 | `bash scripts/gate.sh M3` | 1 | 因 T3.4 `blocked`（state/报告/历史 last_check）未全 done，**GATE M3: FAIL**（其余 5 项均满足；工作树提交后 clean） |

## 3. 关键缺陷与根因关闭

- **T3.1 MAJOR-1（共享节点）**：排除位域/只读判定/替换写回未解析 master，可能误匹配/误替换/静默 no-op；B 抽 `resolve_effective_entry{,_mut}` 统一解析 master（悬空回退自身），补 S-51~S-54；复审 PASS。
- **T3.2 M1（panic）**：层级名截断裸字节切 `&str`，47 个「中」节点名 panic；B 改用 `utf8_truncate` 边界对齐并扣 `.txt` 余量，补多字节超长名测试；复审 PASS。另修 m1–m6（上标保留名、LaTeX 边界、目录/文件区分、缺失路径分类、children_of 错误上抛、O6–O9）。
- **T3.3 MAJOR-1（index 导航树）**：根层误用全量 preorder 导致重复 `<li>`/href（test_документ 18 vs 11、MULTI 89 vs 47）；B 改为仅根直接子节点递归，补回归断言；复审对照 oracle `<li>` 10/46/1 均一致、index difflib 0。另修 UTF-16 截断计数、3 处生产 expect、单文件 node_pages 口径、同名内嵌覆盖、落盘前缀白名单等。
- **T3.5 4 MAJOR**：HTML 样式帧栈失衡（非法闭标签误弹祖先样式）、Tomboy 嵌套样式不继承、Markdown `__text__` 误判斜体、Zim 标题层级倒置；B 均按上游源码修复并加回归探针（`<b><p>para</p> after</b>`、嵌套 `bold>italic`、`__Bold__`、`count=5−n_eq`）；复审 PASS。
- **T3.6 4 MINOR**：裸二进制 selftest 在无 `CARGO_MANIFEST_DIR` 时 `.expect` panic、R6 用 u64 偏离 spec i64、basename 兜底 `"document"` 掩盖错误、目录判定跟随 symlink；B 全部修复并加回归，复审 PASS。
- **基线格式**：`crates/ct-export/src/lib.rs` 末尾缺换行由 A0 合并时引入，`0b78d2ec` 已恢复；`check.sh` 全绿。

## 4. 已知差异复核（`docs/rust/spec/known-diffs.md` §4）

- 已登记 M3 新差异：KD-S1–KD-S7（search）、KD-TXT-01–05、KD-20/KD-HTML-01–07、KD-IM-01–10、KD-CLI-01–04；均经 C 复核/A0 确认，不阻断已完成的五项任务。
- T3.6 待 A0/AH 最终确认项：`D-1` 导出失败退出码收紧为 1（上游恒 0）、`D-3` `--version` 版本串 `CherryTree 1.7.4` vs `0.1.0`（当前按 workspace 版本，记录待 M3 Gate 人工确认）。
- M3 Gate 人工确认点（计划 §10.4）：导出格式差异确认（TXT/HTML 已与 oracle 对齐；HTML 高亮 span、LaTeX 占位、PNG 重编码差异已登记；T3.4 PDF 未完成）。

## 5. 自动 Gate 结果与结论

- `bash scripts/gate.sh M3`（提交后执行）：**FAIL**，唯一原因为 T3.4 `blocked`（依赖审批）；T3.1/T3.2/T3.3/T3.5/T3.6 均 done 且检查通过；无其他 open blocker（`blockers.md` 中 T3.4 条目按任务状态跟踪）。
- **结论：M3 Gate 未通过，待 AH/北仑对 T3.4 依赖选型（P1/P2/P3）批准后，启动 T3.4 B→C→合并，再复核 `gate.sh M3`；在此之前不合入 `RustCT`、不打 tag `m3`。**