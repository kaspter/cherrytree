# verify-T10.4 — A0 独立复核记录（单轮聚焦 C/AV）

- 日期：2026-12-30（+08:00）；复核人：A0（独立于 W3 实现）。
- 复核对象：分支 `agent/T10.4` @ `db2fb793b2ed79af674abb0202293aeed3daf065`（基线 `1fba7f32`，单条英文 commit `feat(ct-editor): complete read-only rich-content rendering pipeline for M10`）。
- 任务卡：`docs/rust/plan/tasks/T10.4.md`；报告：`docs/rust/reports/T10.4.md`；交接：`docs/rust/plan/handoff/T10.4.md`。

## 1. 结论

**PASS WITH NOTES（0 阻断）→ 允许合并 `reimpl`。** 只读渲染管线补齐至真实 gpui-rich 块/对象/样式映射：重/轻表格（表头背景+加粗、边框、固定列宽、格内文本）、代码框（等宽+语言标签+对齐）、列表/待办三态（剥离前缀防重复字形）、PNG 内禀尺寸/链接、破损图片占位、锚点三态 chip、嵌入文件 chip、LaTeX 降级占位、链接样式；`build_document` 签名与 `ReadonlyPane` 行为保持；写域严格、无新依赖、无 `unsafe`、生产代码无 panic/unwrap/expect。

## 2. 写域与规范核对

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 写域 | 通过 | `git diff --name-status reimpl...agent/T10.4`：`M crates/ct-editor/src/render/builder.rs`、`M crates/ct-editor/src/render/style_map.rs`、`A crates/ct-editor/tests/render_rich.rs`、`A handoff/T10.4.md`、`A reports/T10.4.md`；未改 `model.rs`（审计确认投影完备）、`table_grid.rs`（T10.2 写域，按约定不改）、`editable.rs`、`pane.rs`、`bridge*.rs`、ct-ui、ct-core、M5 引擎、Cargo/lock、status、scripts、known-diffs、parity、fixtures |
| 契约保持 | 通过 | `build_document(&CoreDocument, NodeId) -> Option<RichDocument>` 签名未变；`ReadonlyPane` 消费路径未改 |
| 表格 | 通过 | 重表首行 `is_header=true` + 表头加粗/浅灰背景 + 默认边框；轻表 0.5pt 边框无表头；`col_widths` → `FixedPt`（下限 1.0pt），缺省 `Auto`；格内文本保留（富文本样式登记 KD-RO-07/KD-BR-08） |
| 代码框 | 通过 | `add_code_block` + 语言规范化（`""`/`plain-text`/`custom-colors` → None）+ monospace/inline_code + 对齐；语法高亮/行号/括号高亮 blocked 登记 |
| 列表/待办 | 通过（附注 1） | `parse_list_info` 识别 Bullet/Number/Todo（☐ false、☑/☒ true），`indent_level` 投影，`push_spans` 剥离前缀字符；单一 `READONLY_LIST_ID` |
| PNG/锚点/嵌入文件/LaTeX/链接 | 通过 | PNG IHDR 内禀尺寸 + VAlign::Middle + `object_link_style`；解码失败 `[broken image]` 保留链接；锚点三态（⚣/▼/▶ + 名称，200 字符截断）；嵌入文件 `[file] 名称`；LaTeX `[LaTeX]` + 等宽源码占位；四类链接着色与 href |
| 边界防御 | 通过 | 空节点单空段、畸形表格不 panic、超长标签截断带 `…` |
| 无 unsafe/panic | 通过 | 生产代码 `grep` 无 `unsafe`/`unwrap(`/`expect(`/`panic!`（`expect` 仅在 `builder.rs` `#[cfg(test)]` 模块内） |
| 测试 | 通过（附注 2） | worker 记录四条验收命令 exit 0：`--test render_rich` 24 passed（1m46s）；`-p ct-editor` 277 passed / 0 failed（lib 81 + 集成 196，1137s）；`fmt --check -p ct-editor` exit 0；`clippy --all-targets -D warnings` exit 0（105s） |
| 单条英文 commit | 通过 | `db2fb793`；未 push/merge/tag |

## 3. 观察项（非阻断，带入 T10.6/后续）

1. **只读 vs 可编辑列表差异**：T10.4 只读渲染剥离了行首前缀并由列表块自绘符号（避免双符号）；T10.2 正向桥在可编辑路径保留块文本前缀以满足 core 纯文本往返。因此**可编辑视图**中 `list_item` 文本仍带前缀，可能在 gpui-rich 自绘列表符号之外再显示原前缀（双符号）。T10.6 端到端必须实测并修正（如可编辑路径渲染前剥离、或 T10.2 桥正向前缀与文本分离方案需回炉），未解决前不得把 parity 10.1/10.2 直接标 implemented 而不留证据；若保留差异须登记 known-diffs。
2. **测试计数口径（已由 A0 实测定案）**：T10.2 报 276（+23）、T10.4 报 277（+24）与 M9 基线 253 自洽；T10.3 的 350 为共享 target 串扰（KD-ENV-06）。A0 在四分支全部合并后的主仓库 clean 状态重跑 `cargo test -p ct-editor --offline --locked`：exit 0，**316 passed / 0 failed**（253 + 23 + 16 + 24），主仓库 clean 合并态无回退。
3. 候选 known-diffs 带入 `known-diffs.md` §4.15：格内富文本未投影（KD-RO-07/KD-BR-08）、代码框语法高亮/行号/括号/固定宽高（KD-RO-01/11、KD-BR-04、B4 blocked）、LaTeX 仅占位（KD-RO-02、B6 blocked）、嵌入文件仅 chip 不打开/另存（KD-RO-03）、`col_min/col_max` 未落列规格（KD-BR-05/KD-RO-12）、PNG 尺寸/alt 元数据缺载体（KD-BR-06）、只读单一 ListId、锚点 chip 无折叠跳转（KD-RO-08）、表格 justification 未投影（KD-BR-09）、外链图片未验证（KD-HTML-02）。
4. T10.4 报告 §2 出现 `0xec eff2` 排版笔误（应为 `0xeceff2`），不影响代码；在 Gate 汇总时不再重复。

## 4. 合并

- A0 以 `git merge --no-ff agent/T10.4` 合入 `reimpl`；与 T10.2/T10.3 写域无重叠（T10.2 写 `table_grid.rs`，T10.4 未改）。