# verify-T9.4 — Worker 自检记录（W3）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；worktree
  `/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T9.4`；
  分支 `agent/T9.4`，基线 `72d8abd1d79797394e661e75d22cfd6cd237bbab`。
- 性质：本轮为 **worker 自检**（命令、退出码、计数、写域核对）；独立 C/AV 只读复核
  由后续轮次追加，本文件不冒充已通过独立复核。
- 任务卡：`docs/rust/plan/tasks/T9.4.md`；交接：`docs/rust/plan/handoff/T9.4.md`；
  实现报告：`docs/rust/reports/T9.4.md`。

## 1. 自检结论

**PASS（附观察项；无阻断项）。** 新增 `find_bar.rs` 状态机/host trait/视图/定位条与
28 个 headless 测试落地；目标测试 28 passed、fmt 干净、clippy `--all-targets -D
warnings` 干净；写域隔离满足任务卡要求；无新依赖、无 `unsafe`、无 panic 占位。

## 2. 命令与退出码（真实记录）

| # | 命令（`source scripts/m4-env.sh` 后，`flock /tmp/ct-cargo.lock` 排队） | 退出码 | 计数 / 结果 | 日志 |
| --- | --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --test find_bar --offline --locked` | 0 | 28 passed / 0 failed / 0 ignored / 0 measured | `/tmp/t94-accept2.log`（`FIND_BAR_EXIT=0`） |
| 2 | `cargo test -p ct-ui --offline --locked` | 0 | 338 passed / 0 failed / 0 ignored（lib 129 + 集成 209；`find_dialog` 6 无回退） | `/tmp/t94-accept.log`（`FULL_TEST_EXIT=0`） |
| 3 | `cargo fmt --check -p ct-ui` | 0 | 无格式差异 | `/tmp/t94-accept2.log`（`FMT_EXIT=0`） |
| 4 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | 无 warning / error；`Finished dev profile … 3m05s` | `/tmp/t94-accept2.log`（`CLIPPY_EXIT=0`） |

首轮 clippy（`/tmp/t94-accept.log`，`CLIPPY_EXIT=101`）报 4 项，均在本次新增代码内：
`redundant-closure` ×1（`find_bar.rs` 视图按钮闭包）、`field-reassign-with-default` ×3
（测试 mock 字段赋值）；已修复并复跑至 0。修复方式为等价重构，未使用 `#[allow]`
压制、未放宽 `-D warnings`。

## 3. 未复跑 / 未验证项（如实标注）

- post-fix 全量 `cargo test -p ct-ui` 未在共享锁上重跑：排队期间另两个 worker 持锁，
  按 AH 收口指示终止等待。post-fix 改动为等价 clippy 重构（见 report §2.1）；
  post-fix clippy `--all-targets` 已编译全部目标。此项 NOT RE-VERIFIED（全量执行），
  待 T9.5 合并或 A0 clean worktree 复跑确认。
- 真实窗口：渲染、根按键转发、焦点隔离、按钮鼠标点击、1280×800 截图、中文 IME 输入
  未在本轮验证（归 T9.5 Xvfb 流程）；本轮视图仅经编译期签名断言与 headless 状态测试。
- `ShowAllMatches`：未实现，`apply_action` 返回明确 unsupported error，不冒充面板。
- i18n：`Find`、`Replace All` 缺 po key，英文 msgid 回退；未伪称已本地化。
- 正则：UI 开关暴露，引擎 deferred 路径由 host 守卫（KD-S1）。

## 4. 写域核对（`git status --short`）

新增/改动仅限：

```
crates/ct-ui/src/find_bar.rs            # 新建（状态机 + host + 视图 + 定位条）
crates/ct-ui/tests/find_bar.rs          # 新建（28 个 headless 断言）
docs/rust/plan/handoff/T9.4.md          # 新建
docs/rust/reports/T9.4.md                # 新建
docs/rust/reports/verify-T9.4.md         # 新建（本文件）
```

未触碰（任务卡禁改）：`app.rs`、`wiring.rs`、`lib.rs`、`main.rs`、`tree/**`、
`ct-editor/**`、`ct-core/**`、`ct-search/**`、`status.json`、`scripts/**`、
`known-diffs.md`、`Cargo.toml`、`Cargo.lock`、fixtures。`find_dialog.rs` 未改。
`lib.rs` 导出请求（`pub mod find_bar;`）见 handoff §6，由 T9.5/A0 接入。

## 5. 公共 API 核对

- DTO/枚举/状态/trait/自由函数/视图方法清单见 handoff §2；与源码
  `crates/ct-ui/src/find_bar.rs` 逐一对齐。
- 无 gpui-rich 类型引用；host 句柄为单线程 `Rc<RefCell<Box<dyn FindBarHost>>>`；
  模块内 `#![forbid(unsafe_code)]` 继承自 crate，测试文件 `#![forbid(unsafe_code)]`。

## 6. 待后续

- T9.5 接入 host 适配器与视图挂载；Xvfb 端到端取证。
- A0/AV 独立只读复核；候选 known-diffs 汇总至 M9 报告。
