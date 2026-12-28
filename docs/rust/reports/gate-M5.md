# Gate M5 记录（编辑器）— 自动判定 PASS

- 时间/触发：2026-12-28（UTC+8）；T5.1–T5.12 全部完成，独立 C/AV 审查（2 轮修复闭环项已复审）与最终完整 AV 通过，已合入 `reimpl`。
- 自动判定：`bash scripts/gate.sh M5` → `PASS M5: 12 个任务均 done 且检查通过` / `GATE M5: PASS`（exit 0）。
- 放行状态：**M5 Gate 自动判定通过，并已获 AH/北仑人工确认放行**；`gates.M5 = passed / approved_by: AH`。发布动作：`reimpl` 以 `--no-ff` 合并入 `RustCT`，在合并提交创建 annotated tag `m5`；推送 `reimpl`、`RustCT`、`m5` 并以 `git ls-remote` 复核一致。

## 1. 逐任务验收矩阵

| 任务 | 交付摘要 | 独立 C/AV 结论 | 关键提交 | 报告 |
| --- | --- | --- | --- | --- |
| T5.1 文档桥 | core NodeContent ↔ gpui-rich Document 双向桥；7 类持久化对象与可逆旁路（Anchor/EmbFile/自定义 latex/embfile）；KD-BR-01..10 候选登记 | **PASS with minors**，0 BLOCKER/MAJOR，8 MINOR | `3069bcbf`/`847c5ef1`/`8985caf0`；merge `674b0367` | `reports/T5.1.md`；C `/tmp/ct-t51-c-review.md` |
| T5.2 事务/撤销 | 自研 per-node 逆操作差量栈，复用 gpui-rich Transaction/Document::apply；500ms 合并、Atomic、程序槽、break_coalescing、redo 截尾、空变更去重、容量 clamp、savepoint、删除清栈、非富文本门控 | **PASS**，0 BLOCKER/MAJOR，5 MINOR（KD-TXN-01 等登记） | `74660f2f`/`e6a45f58`；merge `1d66c12f` | `reports/T5.2.md`；C `/tmp/ct-t52-c-review.md` |
| T5.3 文本输入/选区/IME | 选区模型 DocPos/Affinity/TextSelection、scalar↔UTF-16↔byte 换算（非 BMP）、TextInputService、preedit 隔离/commit 单步入栈、只读门禁、HeadlessIme 降级占位（沙箱无 CJK IME） | **PASS**，0 BLOCKER/MAJOR，5 MINOR（样式丢失/前向 Delete 等登记） | `2fbdb0f0`/`b22e7d77`；merge `50a5427b` | `reports/T5.3.md`；C `/tmp/ct-t53-c-review.md` |
| T5.4 字符格式 | F1–F9+ClearFormatting 到 SpanStyle 映射、toggle 全有才清/覆盖型先清旧、原色串保留、非法色 None、只读/高亮拒绝、空变异去重、21 集成 + 5 单元 | 静态 **PASS**（0 BLOCKER/MAJOR，M-1..M-6）；C 阶段共享锁未全绿 → 最终 AV 全绿闭环（条件项解除） | `55c279ee`/`3ffaa6ee`；merge `2053b4ed` | `reports/T5.4.md`；C `/tmp/ct-t54-c-review.md` |
| T5.5 列表/段落 | 列表解析/前缀保留多 run/层级与重排、回车续表、空项退出（level0 留段、level>0 降级去标记）、软换行、待办/缩进 | 初轮 **FAIL**（clippy 4 lint + 空项回车行为偏差）→ 修复 `1ced86b1`/`c2f4966b` → 二轮 **PASS**（27 定向全绿、clippy 清零） | `548303c9`/`acda7a05`；返工 `1ced86b1`/`c2f4966b`；merge `8336773c`/`8156e160` | `reports/T5.5.md`；C `/tmp/ct-t55-c-review.md` |
| T5.6 代码框编辑 | 尺寸步进/下限/上限校验、只读全拒复制放行、非高亮 id 原样、行号/括号字段保留、纯等宽 v1 | **PASS**，0 BLOCKER/MAJOR，6 MINOR（文档计数/冗余等） | `36965c8d`/`91eebc33`；merge `cc372031` | `reports/T5.6.md`；C `/tmp/ct-t56-c-review.md` |
| T5.7 表格编辑 | 六字段模型、表头倒置成对往返、row-major 导航、单行单列保护、删表头升表头、列移动联动列宽、实体转义、只读门禁、TableHost 变更上报、23 用例 | 静态 **PASS**（0 BLOCKER/MAJOR，5 MINOR）；C 阶段锁饥饿 test/clippy 未全绿 → 最终 AV 全绿闭环 | `f5e6baa4`/`102546b6`；merge `f6cc3e02` | `reports/T5.7.md`；C `/tmp/ct-t57-c-review.md` |
| T5.8 对象编辑 | PNG 魔数/字节往返/尺寸校验、Anchor trim/三态/chip、EmbFile 清洗/10MB 上限、LaTeX 不编译不 spawn、删除不回插、只读拒复制放行、transient Link 不建模 | **PASS**，0 BLOCKER/MAJOR，6 MINOR | `dc59dbd3`/`d4d0e6a6`；merge `c58381e8` | `reports/T5.8.md`；C `/tmp/ct-t58-c-review.md` |
| T5.9 剪贴板 | 内部富文本/HTML/纯文本/图片/URI 目标优先级、代码框/纯文本强制纯文本、只读拒粘贴剪切而复制放行、解码失败降级、Atomic 边界；arboard 未批准 NullProvider 占位 | 初轮 **FAIL**（BLOCKER 测试导入 `ct_format` 错 + MAJOR 跨块 erase 全局偏移错）→ 修复 `fa0bc412`/`65238140` → 二轮 **PASS**（25 定向全绿、170 全量时点全绿） | `bb9a433e`/`4c6f9536`；返工 `fa0bc412`/`65238140`；merge `a91e2298`/`c7c7241b` | `reports/T5.9.md`；C `/tmp/ct-t59-c-review.md`、`-r2.md` |
| T5.10 拼写检查 spike | 离线 `zspell`/`hunspell-rs` 均不可得；A0 接受 D-10-01 降级（不接引擎、保留配置键与 UI 占位）；D-10-02/03 联网后另提 | A0 决议记录（无 B 代码任务） | `4797d804` | `spikes/spellcheck.md`；`reports/T5.10.md`；`verify-T5.10.md` |
| T5.11 查找替换 | FindSession/Service/Controller 委托 `ct-search` 真实匹配；打开/定位/回绕/替换当前/全部替换/只读与不可替换跳过/失效重算/跨失效保留；ct-ui 命令映射与错误出口 | **CONDITIONAL PASS**（0 BLOCKER/MAJOR；C 实跑 ct-editor test 165 passed/fmt clean；ct-ui 四门由 B 六门全绿 + 最终 AV 全绿兜底） | `7a7401c3`/`3979263c`；merge `a5b3171e`（接受内部 `ct-search` path 依赖） | `reports/T5.11.md`；C `/tmp/ct-t511-c-review.md` |
| T5.12 多节点编辑 | 四概念路由、选择流/去重/代际守卫、常驻+临时节实例、每节点独立栈钩子、25 节分页与受限布局、呈现传播、只读节；ct-ui 23 例 + ct-editor 5 例 | 初轮 **CONDITIONAL PASS**（MAJOR：ct-ui 2 处 collapsible_if）→ 修复 `2bbd6e87` → 二轮 **PASS**（clippy/fmt exit 0） | `1620f09e`/`5c7b09a1`；修复 `2bbd6e87`；merge `2be0e20b` | `reports/T5.12.md`；C `/tmp/ct-t512-c-review.md` |

## 2. 最终完整 AV 实测（主仓库 `reimpl @ 27614a16`，共享 target、统一 `scripts/m4-env.sh`、离线 locked）

环境：`CARGO_TARGET_DIR=spikes/gpui_linux/target`，`RUSTFLAGS="-L /tmp/ct-ui-lib"`，`CARGO_BUILD_JOBS=1`，`CARGO_NET_OFFLINE=true`。

| # | 命令 | exit | 实测结果 |
| --- | --- | --- | --- |
| 1 | `bash scripts/check.sh`（最终独立 AV 一次完整必跑） | 0 | 依赖守卫 OK、unsafe 守卫 OK、fmt clean、clippy `-D warnings` clean、`cargo test --workspace` **885 passed / 0 failed / 0 ignored（61 test targets）**；日志 `/tmp/ct-m5-check.log` |
| 2 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings`（T5.12 复审） | 0 | 无 warning/error（`choose_resident` let-chain 修复闭环） |
| 3 | `cargo test -p ct-editor --offline --locked`（T5.9 返工时点 + 最终 workspace 覆盖） | 0 | T5.9 返工时点 170 passed；最终由 workspace 885 项覆盖全部 175 项 ct-editor 用例（含 lib/bridge/char_format/clipboard/codebox/find/list/object/render/section/table/text_input/txn） |
| 4 | `bash scripts/gate.sh M5`（提交后 clean worktree） | 0 | `PASS M5: 12 个任务均 done 且检查通过`；`GATE M5: PASS` |

> 说明：M5 的 B/C 阶段并行量较大，共享 target 多 worktree 编译排队使 T5.4/T5.7 C 阶段及 T5.11 ct-ui 门禁未能全部独立复跑；B 已记录六门/定向全绿，最终独立完整 AV 在上述统一环境一次跑完 workspace 全量（885 项）与 fmt/clippy，覆盖并解除这些条件项。未执行 Xvfb GUI 走查（M5 为编辑器纯逻辑/服务层落地，视图装配与走查已登记 KD-ED-10/OBS，随视图波次，不阻断 M5 Gate）。

## 3. 关键缺陷与闭环

- **T5.5（FAIL→PASS）**：`list_edit.rs` 4 项 clippy lint（needless_range_loop/collapsible_if）清零；空项回车按 spec §6.1 与上游 `ct_text_view.cc:649-661` 修正（level0 留空普通段、level>0 降级去标记），补测试。
- **T5.9（FAIL→PASS）**：测试导入 `TextScale`/`Weight` 改从 `ct_core`；`erase_range` 跨 block 全局偏移累加 + cut 复制侧 `slice_range` 快照；`unwrap_win32_html` 纯 HTML 兜底；clipboard/测试/clippy 清零；新增跨块用例 `c13b_cut_cross_block_offsets`。
- **T5.12（MAJOR→PASS）**：`sections.rs choose_resident` 两处 `collapsible_if` let-chain 折叠，零行为变更；ct-ui clippy/fmt exit 0。
- **跨任务 clippy 归一**：T5.3/T5.9 对 `char_format.rs` 的机械 lint 修复（collapsible-if/bool 断言），零语义变化；T5.9 返工清除其 4 项与测试 6 项 clippy，最终全工作区 `clippy -D warnings` clean。
- **依赖边界**：T5.11 经 A0 批准新增首方内部路径依赖 `ct-editor -> ct-search`（无新三方 crate；`Cargo.lock` 仅 ct-editor 依赖清单 +1）；其余任务零 Cargo 改动。
- **写域与安全**：各任务只读审查确认写域隔离、无 `unsafe`、生产路径无 panic/unwrap/expect；英文 commit message。T5.10 未引入 zspell/hunspell-rs/arboard 等未批准依赖。

## 4. 已知差异复核（`docs/rust/spec/known-diffs.md` §4.10）

- 已登记：KD-BR-01..10、KD-TXN-01、KD-CB-01..05、KD-ED-01..10（文本样式/deferred、字符格式、列表/段落、代码框、表格、对象、剪贴板、拼写降级、查找替换、多节点视图装配/minors）、KD-ENV-02（共享 target 排队与最终 AV 兜底）。
- 所有 C/AV 残余 MINOR 与 OBS 均按北仑提速规则登记不返工；无未登记的产品差异阻断 M5 Gate。

## 5. 自动 Gate 结果与结论

- `bash scripts/gate.sh M5`（最终提交后 clean worktree）：**PASS**，12 个任务 state=done、无 blocker、报告文件存在、last_check.exit=0；`blockers.md` 无 open blocker；`known-diffs.md`/`acceptance.md` 存在；无跟踪 `out/`、无 >1MB 入库文件（fixtures 白名单除外）。
- **结论：M5 Gate 自动判定通过；AH/北仑人工确认与发布动作见 §6。**

## 6. AH/北仑人工确认与发布

- AH/北仑确认：接受 `docs/rust/spec/known-diffs.md` §4.10 全部 M5 非阻断差异与残余 MINOR/OBS，批准 M5 Gate 放行与发布存档。
- `status.json`：`gates.M5 = passed / approved_by: AH`。
- 发布动作：`reimpl` 以 `--no-ff` 合并入 `RustCT`；在合并提交创建 annotated tag `m5`；推送 `reimpl`、`RustCT`、`m5` 并 `git ls-remote` 复核一致；工作树干净、无遗留 `ct-ui`/`Xvfb`/cargo 进程。
- 飞书在线计划文档同步最新 revision（链接见发布汇报）。
