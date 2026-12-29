# verify-T9.2 — 验收记录（worker 自验 + 独立复核占位）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；worktree
  `/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T9.2`，
  分支 `agent/T9.2`，基线 `72d8abd1`。
- 任务卡：`docs/rust/plan/tasks/T9.2.md`；交接：`docs/rust/plan/handoff/T9.2.md`；
  实现报告：`docs/rust/reports/T9.2.md`。
- 口径：本文件 §1 为 worker 本机实跑记录（命令、退出码、计数取自日志）；§2 为写域/静态
  核对；§3 留给 C/AV 独立只读复核（本轮尚未执行，记 NOT RE-VERIFIED，不冒充已复核）。

## 1.  worker 自验命令与结果（实跑）

所有命令经 `flock /tmp/ct-cargo.lock timeout 2400s` 串行，`--offline --locked`，
环境变量 `CARGO_TARGET_DIR=…/spikes/gpui_linux/target`、`RUSTFLAGS=-L /tmp/ct-ui-lib`。

| # | 命令 | Exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --test tree_interactions --offline --locked` | 0 | 31 passed; 0 failed; 0 ignored; 0.01s |
| 2 | `cargo test -p ct-ui --offline --locked` | 0 | 341 passed; 0 failed; 0 ignored（lib 129 + 17 集成目标 + 2 空目标；明细见报告 §4.1） |
| 3 | `cargo fmt --check -p ct-ui` | 0 | 格式通过（先 `cargo fmt -p ct-ui` 落盘后复检） |
| 4 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | 0 warning / 0 error |

回归目标：既有 `tree_model.rs` 8 passed、`tree_perf.rs` 1 passed，无回退。

日志：`/tmp/T9.2-tree-interactions.log`（命令 1）、`/tmp/T9.2-final-test.log`（命令 2
最终快照复测）、`/tmp/T9.2-accept.log`（命令 2 首跑 + 首轮 fmt/clippy 记录）、
`/tmp/T9.2-fmt-clippy.log`（fmt 落盘复检、clippy、命令 1 复测）。

### 1.1 首轮问题与闭环

- `outdent_moves_below_parent`：断言口径错误（孙节点随子树跟随 outdent，不留在父节点下），
  已改断言，复测 31/0。
- fmt：测试文件 2 处长行；`cargo fmt -p ct-ui` 落盘后 `--check` 退出 0。
- clippy 首轮 4 项：`push_row`/`walk_filtered` 多参数（补 `#[allow(clippy::too_many_arguments)]`）、
  两处可折叠嵌套 if（改为扁平化 `and_then`/`then` 写法）；复检退出 0。

## 2. 写域与静态核对（worker 自查）

| 维度 | 判定 | 说明 |
| --- | --- | --- |
| 写域隔离 | PASS | `git status --short` 仅 `tree/{mod,model,view}.rs` 修改、`tree/ops.rs` 与
  `tests/tree_interactions.rs` 新建；未触碰 `app.rs`/`wiring.rs`/`lib.rs`/`main.rs`/
  `commands.rs`/`keys.rs`/`statusbar.rs`/`find_*.rs`/`ct-editor/**`/`ct-core/**`/
  `status.json`/`scripts/**`/`known-diffs.md`/`Cargo.toml`/`Cargo.lock`/fixtures。 |
| 安全/依赖 | PASS | 生产路径与测试均无 `unsafe`（测试 `#![forbid(unsafe_code)]`）；未新增三方依赖。 |
| 视图不写文档 | PASS | `TreeView` 无 `&mut Document`；写意图仅经 `on_action` 发 `TreeAction`；
  文档变异全部收敛在 `apply_tree_op`。 |
| 错误处理 | PASS | ops 层错误均为结构化 `TreeOpError`；无 `unwrap`/`expect`/panic 路径。 |
| 既有 API 兼容 | PASS | `TreeView::new/set_on_select/cursor_node/selected_nodes/selected_roots/`
  `reveal_and_select/toggle_expand` 签名保持；`visible_rows` 既有签名未变。 |

## 3. 独立复核（C/AV）— 待执行 NOT RE-VERIFIED

- [ ] 写域 diff 逐文件复核（`git diff 72d8abd1 -- crates/ct-ui`）。
- [ ] ops 语义与上游 `ct_actions_tree.cc` / `core-model.md` §2.3/§2.4 对照（增删/重命名/
  排序/缩进/反缩进/落点/书签/只读/共享 master 规则）。
- [ ] `TreeAction` 集合与 `m9-tree-edit.md` §4.1 契约逐项核对；`Drop.keep_focus` 扩展
  字段登记备注。
- [ ] 选择模型交互（Single/Toggle/Range、Shift 范围、锚点）与 `tree-sidebar.md` §7.2 对照。
- [ ] 过滤匹配规则（名称/标签逗号分词、大小写不敏感、祖先链保留、匹配路径强制展开）对照。
- [ ] 覆盖缺口与候选 known-diffs 复核（KD-ENV-04、右键菜单、IME/富文本光标、命令快捷键）。

> 复核结论由 C/AV 在本节回填；worker 侧不代为签署 PASS。
