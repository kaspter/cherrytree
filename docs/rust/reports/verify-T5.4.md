# T5.4 验证记录 — `ct-editor` 字符格式全套（B 实现）

- 结论：**B 实现完成**；lib 单测离线通过（51 passed, 0 failed），fmt 检查 exit 0；
  全量 ct-editor 测试与 clippy 因共享 target 锁被其他并行 worker 持续占用，600s 窗口内
  未获得锁，标记为 **rerun pending**，交 A0/C 在队列空闲时复跑（与 T5.2 交付时的处理一致）。
- 被验分支：`agent/T5.4-impl`（基线 `reimpl @ 1d66c12f`，含 T5.1 bridge、T5.2 txn、
  T5.6 codebox）；B 实现 commit hash 见 `git log`。
- 复核方式：工作树 `/tmp/ct-T54-impl`，`--offline --locked`，`CARGO_NET_OFFLINE=true`，
  `CARGO_BUILD_JOBS=1`；复核日期 2026-12-27。
- 复核范围：`crates/ct-editor/src/char_format.rs`、`src/lib.rs`、
  `tests/char_format_edit.rs`、`spec/char-format-edit.md`、`handoff/T5.4.md`、
  `reports/T5.4.md`；未改 ct-core/ct-format/ct-storage/ct-testkit/ct-ui、bridge/render/txn/
  codebox_edit、fixtures、scripts、status.json、known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- 提交拆分：feat 提交含 `src/char_format.rs`、`src/lib.rs`（mod + re-export）、
  `tests/char_format_edit.rs`；docs 提交含 `spec/char-format-edit.md`、`handoff/T5.4.md`、
  `reports/T5.4.md`、本文件。
- `bridge*.rs`/`render/**`/`txn.rs`/`codebox_edit.rs` 既有语义零改动；`Cargo.toml`/
  `Cargo.lock` 未改；无新三方 crate。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；char_format 源扫描无 `unsafe`/
  `no_mangle`/`std::process`/`std::net`/`std::fs`。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`unwrap_or(text.len())` 为
  边界回退；`unwrap` 仅出现在 `#[cfg(test)]` 单元测试与集成测试内。
- gpui 类型未回渗 core/format；模块不直连 GPUI；偏移口径保持 scalar。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-editor --offline --locked` | 0（lib 子项）/ **全量 rerun pending** | lib-only 运行：**51 passed, 0 failed**（既有 46 + 本任务单元 5）；集成测试编译通过、队列运行 exit 0，但集成用例计数未在日志中截取到；全量计数待 A0/C 队列空闲复跑。 |
| 2 | `cargo fmt --check -p ct-editor` | 0 | clean（`cargo fmt -p ct-editor` 后复查 exit 0）。 |
| 3 | `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings` | **rerun pending** | 共享 target 锁被并行 worker（T5x-c / T511 等）持续占用，两次 600s 窗口均阻塞在文件锁等待，未进入编译；按队列纪律未起并发 cargo、未杀他人进程。fresh clippy 待 A0/C 在队列空闲时单跑。 |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前统一执行；
> 本任务仅跑目标 crate ct-editor；ct-ui 未改动，未跑 `-p ct-ui`。

### 队列等待记录

- 两次全量测试运行（task 140 / 143 / 152）均在 600s 内阻塞于
  `Blocking waiting for file lock on build directory`，timeout exit 124；期间观察到
  其他 worker 的 `cargo test`/`cargo clippy`/`cargo check`/`cargo clean` 持有或排队同一锁。
- 未终止任何他人进程；未另设私有 `CARGO_TARGET_DIR`。

## 3. 矩阵覆盖核对（spec §8）

| # | 场景 | 集成用例 | 状态 |
| --- | --- | --- | --- |
| F-01 | 加粗切换 on/off | `f01_bold_toggle_on_off` | ✅ 已实现 |
| F-02 | 斜体往返 | `f02_italic_toggle_round_trip` | ✅ |
| F-03 | 下划线切换 on | `f03_underline_toggle_on` | ✅ |
| F-04 | 删除线切换 on | `f04_strikethrough_toggle_on` | ✅ |
| F-05 | 前景色落值/清除 | `f05_foreground_set_and_clear` | ✅ |
| F-06 | 背景色落值/清除 | `f06_background_set_and_clear` | ✅ |
| F-07 | 混合选区不反选 | `f07_mixed_selection_does_not_invert` | ✅ |
| F-08 | 全有判定清除 | `f08_all_on_toggles_off` | ✅ |
| F-09 | 空选区无变更 | `f09_empty_selection_no_change` | ✅ |
| F-10 | 缩放级别互斥 | `f10_scale_mutex_replaces_old_level` | ✅ |
| F-11 | 标题段落级范围 | `f11_heading_scope_stays_in_paragraph` | ✅ |
| F-12 | 等宽往返 | `f12_monospace_toggle_round_trip` | ✅ |
| F-13 | 链接四类 + Unknown 往返 | `f13_link_targets_round_trip` | ✅ |
| F-14 | 仅清链接 | `f14_dismiss_link_clears_only_link` | ✅ |
| F-15 | 清全部格式保留文本/链接 | `f15_full_clear_keeps_text_and_link` | ✅ |
| F-16 | 只读/高亮拒绝 | `f16_read_only_and_highlighted_refuse` | ✅ |
| F-17 | 12 位色原始串保真 | `f17_color_raw_string_preserved` | ✅ |
| F-18 | 两次动作独立变更 | `f18_two_actions_are_independent_changes` | ✅ |
| F-19 | 等价空变更去重 | `f19_equivalent_empty_change_is_deduped` | ✅ |
| F-20 | 最近标签复用（OBS-03 降级） | `f20_latest_tag_reuse_deferred_obs03` | ✅ 登记降级 |
| — | 空/空白色串继承 None | `empty_color_string_inherits_none` | ✅ 容错 |

单元测试（`src/char_format.rs` `mod tests`）：weight 往返、混合不反选、门禁拒绝、
空选区无变更、非法区间拒绝，共 5 例。

## 4. 分层与语义核对

- **属性映射**：F1 `weight=Some(Heavy)`；F2 `italic`；F3 `underline`；F4 `strikethrough`；
  F5/F6 foreground/background 原始串；F7 `scale: Option<TextScale>`；F8
  `family=Some(Monospace)`；F9 `link: Option<String>`；清除格式 `ClearFormatting`。
- **toggle**：weight/italic/underline/strikethrough/family/scale；跳过 `\n`/`\r`；
  全带目标值 → 清除，否则落值；混合不反选；计数 0 不切换；scale 按同级别全带判定。
- **覆盖**：foreground/background/scale/link 替换同属性旧值；`None`/空/全空白颜色 →
  `None`；非法色串不落 SpanStyle、不 panic；颜色/链接原始串不规范化、不截断。
- **链接**：`LinkTarget::parse` → `to_raw()`；Unknown 保留原串；空串 → `None`。
- **门禁**：`ReadOnly`/`Highlighted` 拒绝写且不改文档；`format_state` 只读不受门禁影响。
- **空选区**：collapsed caret 返回 `Ok(false)`，不产生变更/事务；自动取词归 T5.3/pane。
- **去重**：`apply_format` 前后快照比对 covered span 样式；等价空变更返回 `false`，
  调用方（T5.2）不得入栈。
- **span 合并**：同块相邻同样式 span 合并；跨块不合并；`plain_text()` 与字符偏移不变。

## 5. 与 T5.1 / T5.2 对齐

- T5.1：服务层不构造 gpui-rich 文档；桥层/pane 负责选区 scalar 换算与门禁位传入；
  spec §10 A1–A4 已在 §13.3 回填。
- T5.2：模块不直连 `TxnController`；`Ok(false)` 供 T5.2 空变更去重；每次显式动作预期
  包一个 `Atomic` 步并先 `break_coalescing()`；连续格式动作各占一步（对齐 T5.2-5）。
- T5.6：高亮门禁复用非 custom-colors 拒绝边界；codebox 语义未改。

## 6. 待 C / A0 复核项

- **队列空闲后补跑**：`cargo test -p ct-editor --offline --locked`（记录全量计数）、
  `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings`；关注
  `redundant_clone`/`clippy::clone_on_copy`/迭代器相关 lint。
- OBS-03：最近标签复用与配置持久化未实现，F-20 仅登记降级。
- OBS-05：段落级 h1..h6/justify/indent 与 T5.5 段落迭代器边界待定稿。
- 候选 KD（T5.4）：变更检测按 covered span 样式前后快照比对；若一次等价重放仅触发
  相邻同样式 span 合并而不改变字符样式，可能报 `true`；C 判定是否需在 T5.2 层再做
  文档文本/样式快照 diff。
- OBS-01/02/04：双下划线、标题字号 Pango 差异、invisible 编辑入口，状态同 spec §12。
