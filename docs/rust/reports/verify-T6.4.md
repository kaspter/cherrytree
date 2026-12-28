# T6.4 验证记录 — 终端面板 VTE 降级占位（B 实现）

- 结论：**B 实现完成；离线门禁结果见 §2**（测试/fmt/clippy 均已实测 exit 0）。
  C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T6.4-impl`（基线 `reimpl @ 5fcbc126`）；B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；共享 target
  `spikes/gpui_linux/target`，`CARGO_BUILD_JOBS=1`，`RUSTFLAGS=-L /tmp/ct-ui-lib`；
  cargo 经 `flock /tmp/ct-cargo.lock timeout 2400s` 串行排队；复核日期 2026-12-28。
- 复核范围：`crates/ct-ui/src/terminal_panel.rs`、`src/lib.rs`、`tests/terminal_panel.rs`；
  本批 spike/handoff/报告；未改 ct-core/ct-format/ct-storage/ct-search/ct-editor/ct-export/
  ct-import/ct-testkit、fixtures、scripts、status.json、known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M` ct-ui `lib.rs`（仅 `pub mod terminal_panel;`）；`??`
  `src/terminal_panel.rs`、`tests/terminal_panel.rs`、handoff、两份报告。
- `Cargo.toml`/`Cargo.lock` 未改；无新三方 crate；未引用 `vt100`/`portable-pty`/终端 emulator/PTY crate。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；新增源文件扫描无 `unsafe`/`no_mangle`/
  `std::process`/`Command::new`/`std::net`/`std::fs`。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`expect` 仅出现在集成测试
  配置构造辅助（`ConfigFile::parse_str(...).expect(...)`）。
- 未改 T4.1/T4.2/T4.3/T4.4 既有模块语义；未新增快捷键；终端动作保持既有桩。

## 2. 必跑验收（offline + locked，共享 target，flock 串行）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui terminal_panel --offline --locked` | 0 | 5 passed; 0 failed（`terminal_panel_defaults_when_empty` / `terminal_panel_reads_persisted_keys` / `terminal_panel_toggle_and_set_visible` / `terminal_panel_title_and_hint` / `terminal_panel_exec_command_not_supported`） |
| 2 | `cargo test -p ct-ui --offline --locked` | 0 | 135 passed; 0 failed（lib 71 + 集成 64；本批 5） |
| 3 | `cargo fmt --check -p ct-ui` | 0 | 干净（`cargo fmt -p ct-ui` 已落盘后复跑） |
| 4 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | 本批无新增告警；既有 manifest `unused dependency ct-export/ct-import` 提示非本批引入 |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前统一执行；
> 本任务仅跑目标 crate ct-ui。降级路径不要求 shell 冒烟；真机面板留 OBS-01/02。

## 3. 规格矩阵核对（spike §3.2/§3.3）

| # | 场景 | 测试 | 结果 |
| --- | --- | --- | --- |
| T6.4-1 | 初始可见性与配置缺省 | `terminal_panel_defaults_when_empty` | ok |
| T6.4-2 | 持久化配置回读、缺失键回退缺省 | `terminal_panel_reads_persisted_keys` | ok |
| T6.4-3 | `toggle` / `set_visible` 可见性切换 | `terminal_panel_toggle_and_set_visible` | ok |
| T6.4-4 | 固定标题 `"Terminal"` 与降级提示 | `terminal_panel_title_and_hint` | ok |
| T6.4-5 | `exec_command` 恒返回 `NotSupported`（含空命令） | `terminal_panel_exec_command_not_supported` | ok |

## 4. 写域清单（`git status` 对照）

- `crates/ct-ui/src/terminal_panel.rs`
- `crates/ct-ui/src/lib.rs`（仅模块注册）
- `crates/ct-ui/tests/terminal_panel.rs`
- `docs/rust/plan/handoff/T6.4.md`、`docs/rust/reports/T6.4.md`、本文件

## 5. 边界与校验核对

- 模块内无 GPUI 类型引用；无 PTY/spawn/后台进程；无配置文件读写。
- 配置键组：`vte_visible`→`[state]`、`codexec_vte`/`vte_shell`→`[editor]`、
  `vte_font`→`[fonts]`、`custom_codexec_term`→`[codexec_term]`，与 config-keys.md 一致。
- 未实现：终端渲染、PTY 生命周期、复制/粘贴/重置、滚动历史、字体接线、上下文菜单、
  T6.3 代码执行状态机对接。
- 环境：`/tmp/ct-ui-lib` 补回 `libxkbcommon.so` 符号链接（环境目录，不入仓库）；未安装系统包。

## 6. 未决 / 待 A0 补跑

- [ ] workspace 全量 `cargo test --workspace` 与 `scripts/check.sh`（A0 合并前）。
- [ ] OBS-01 联网后终端部件/依赖评估与许可证审查；OBS-02 PTY 生命周期；OBS-03 渲染偏好；
      OBS-04 与 T6.3 状态机对接；D-T6.4-01 命令桩/config 接口落地对齐。
- [ ] 真机终端面板单独立任务（A0 批准依赖与许可证后启动）。
