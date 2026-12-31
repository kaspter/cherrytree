# verify-T10.2b — A0 独立复核记录（单轮聚焦 C/AV，桥结构回写补丁）

- 日期：2026-12-30（+08:00）；复核人：A0（独立于 W1 实现）。
- 复核对象：分支 `agent/T10.2b` @ `ec27b170e5635952fb35317e32cd2c064c9c5de5`（基线 `a358a238`，单条英文 commit `fix(ct-editor): write back list metadata and keep inserted tables in bridge`）。
- 授权来源：A0 针对 T10.6 现场实测的路径 (a) 决策（写域外桥结构回写补丁）；报告：`docs/rust/reports/T10.2b.md`；交接：`docs/rust/plan/handoff/T10.2b.md`。

## 1. 结论

**PASS WITH NOTES（0 阻断）→ 允许合并 `reimpl` 并通知 T10.6 复跑 e2e。** 修复了 T10.2 列表桥两个真实缺陷（可编辑视图双符号、ToggleList 落盘丢失类型）；表格模型层命令事务往返与行列增删测试通过，但真实 EditablePane entity 事件→快照→持久化链路仍未验证，需 T10.6 复跑 e2e 确认；若仍丢表在 ct-ui 侧再下探针。

## 2. 写域与规范核对

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 写域 | 通过 | 仅 `M bridge_forward.rs`、`M bridge_reverse.rs`、`M tests/bridge_rich.rs`、`A handoff/T10.2b.md`、`A reports/T10.2b.md`；未改 `bridge.rs`、`table_grid.rs`、`editable.rs`、ct-ui、Cargo/lock、fixtures、status、scripts、known-diffs、parity |
| 列表正向 | 通过 | `parse_list_info` 后 `strip_prefix_runs` 按 `level*SPACES_PER_LEVEL + leading_chars_num` 从 span 头部剥离前缀并保留正文样式；`stripped_block_len` 以剥离后正文长度做锚点分区；`ListItemData` 携带 Bullet/Ordered(Decimal)/Checklist + level + checked（☐ false，☑/☒ true） |
| 列表反向 | 通过 | `LIST_ITEM` 读取 `list_item_data()` 重建 canonical 前缀（3 空格/级、`• `、`n. `、`☑ `/`☐ `），有序按层级序号栈递增/回退；无 metadata 防御性回落普通块；前缀 span 与内联锚点游标对齐（跳过前缀长度） |
| 不可逆项 | 通过（登记） | 第三态 ☒ 归 ☑；bullet 字形变体、数字分隔符变体、显式序号/重启、字母/罗马编号、跨非连续分组不可逆，已在报告/handoff 登记，待并入 `known-diffs.md` §4.15 |
| 表格 | 附带条件 | 模型层 `build_insert_table_transaction` → `rich_to_core` 产出 TableHeavy anchor；`build_grid_transaction` InsertRow/InsertColumn/DeleteRows/DeleteColumns 往返结构逐环正确；新表与既有 CodeBox 锚点共存；真实 entity 路径未在本任务验证（gpui-kit test-support 未启用，禁改 Cargo） |
| 无 unsafe/panic | 通过 | 源码 `grep` 无 `unsafe`/`unwrap(`/`expect(`/`panic!`（生产路径） |
| 测试 | 通过（附注） | worker 记录四条验收命令 exit 0：`--test bridge_rich` 28 passed（116s）；`-p ct-editor` 全量 **321 passed / 0 failed**（基线 316 + 5，1325s）；`fmt --check -p ct-editor` exit 0；`clippy --all-targets -D warnings` exit 0（18s） |
| 单条英文 commit | 通过 | `ec27b170`；未 push/merge/tag；未跟踪 scratch 文件 `tests/bridge_scratch.rs` 未入库（A0 已确认不提交并清理） |

## 3. 观察项（非阻断，带入 T10.6/Gate）

1. **表格 entity 链路待 T10.6 实测**：T10.6 需在合并 `reimpl` 后重跑 `m10_e2e.sh`；若 InsertTable/插行/插列仍不进 `.ctd`，按报告结论在 ct-ui 侧（`EditablePane::on_content_changed` 时序/快照读取/pane 重建）定位并修，或再报 A0。
2. **列表复验**：T10.6 需重采截图确认可编辑视图单符号无重影、ToggleList 保存重开保留前缀/层级/勾选态。
3. **有序列表编号口径**：按层级序号栈统一重编号，相邻不同 ListId 的有序列表不重置（沿用上游连续编号近似）；显式序号/重启不可逆已登记。
4. 模型层测试用 `build_grid_transaction` 直接验证，不是真实按键路径；e2e 仍需真实键盘/命令面板驱动 ≥3 类表格动作。
5. 候选 known-diffs 并入 §4.15：第三态 ☒→☑、列表字形/分隔符/显式序号/字母罗马编号/跨组编号。

## 4. 合并

- A0 以 `git merge --no-ff agent/T10.2b` 合入 `reimpl`；随后通知 T10.6 合并 `reimpl` 并复跑 e2e 与全量门禁。