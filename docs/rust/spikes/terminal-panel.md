# Spike：T6.4 终端面板 VTE 等价能力（决策记录 + 降级契约）

- 日期：2026-12-28
- 关联任务：T6.4（计划 §10.7：终端面板 VTE 等价能力，有 GPUI 终端组件则接，没有则降级；2 AU，决策记录 + 可选实现）
- 决策编号：D3（范围边界：VTE 面板按决策门可降级，状态 approved，`docs/rust/plan/decisions.md`）
- 边界：本 spike 不修改任何 `Cargo.toml`/`Cargo.lock`，不安装系统包，不触网；只读核查本机离线缓存、GPUI 依赖与系统能力。
- **结论（先说结果）：降级。** 当前离线环境既无 GPUI 终端组件，`vt100 0.18.1` / `portable-pty 0.9.0` 本机 registry 缓存均缺失，且 v1 范围决策 D3 允许 VTE 降级。B 阶段不引新依赖、不启动真实 shell、不接 PTY；只交付一个纯逻辑占位模块 `crates/ct-ui/src/terminal_panel.rs`（面板可见性状态、配置键读取、标题与提示状态），GPUI 终端部件、PTY spawn、shell 冒烟全部登记 OBS，待联网后 A0 批准再评估。

## 1. 上游行为取证（oracle 快照）

### 1.1 上游形态

- 上游终端面板依赖 GTK **libvte**（`HAVE_VTE` 编译开关）：`out/oracle-src/src/ct/ct_main_win_vte.cc:26-28`（`#if defined(HAVE_VTE)` / `#include <vte/vte.h>`）；未编译 VTE 时仅记一条 `noVte` 告警（`:215-217`）。
- 面板结构：垂直按钮盒（复制 / 粘贴 / 重置）+ `VteTerminal` 实例 + 垂直滚动条，挂在主窗口 `_hBoxVte` 容器（`ct_main_win_vte.cc:139-186`）。
- 进程模型：`vte_terminal_spawn_async` 以 `vteShell` 配置的 shell 启动子进程（`ct_main_win_vte.cc:120-137`）；重建时 `kill <pid>`，失败再 `kill -9 <pid>`（`:102-114`）；命令经 `vte_terminal_feed_child` 喂入（`:56`、`:238`）。
- 终端设置：滚动历史无限、鼠标自动隐藏、额外词字符 `-,./?%&#:_`、字体取 `vteFont`（`ct_main_win_vte.cc:220-232`；词字符常量 `:31`）。
- 进入路径：`show_hide_vte_cmd_passed_as_first_in_session` 按可见性创建/显示面板（`:76-85`）；`exec_in_vte` 用于代码执行结果投递到终端（`:234-245`）。

### 1.2 配置键（已登记 `docs/rust/spec/config-keys.md`）

| 键 | 类型 | 上游默认 | 含义 | 证据 |
| --- | --- | --- | --- | --- |
| `vte_visible` | bool | `false` | 终端面板当前可见性 | `ct_config.h:69`；`ct_config.cc:255,547`；`config-keys.md:165` |
| `codexec_vte` | bool | `true` | 代码执行是否投递到终端面板 | `ct_config.h:156` 附近；`ct_config.cc:338,675`；`config-keys.md:243` |
| `vte_shell` | string | `"/bin/bash"`（macOS `/bin/zsh`） | 子进程 shell 路径 | `ct_config.h:156`；`ct_config.cc:348,685`；`ct_const.h:66-69`；`config-keys.md:253` |
| `vte_font` | string | `"Monospace 10"` | 终端字体描述 | `ct_config.h:221`；`ct_config.cc:394,746`；`ct_const.h:78`；`config-keys.md:305` |
| `custom_codexec_term` | string | `""` | 自定义外部终端命令/路径（`[codexec_term]` 组） | `config-keys.md:389,393` |

### 1.3 上游动作归属

- 终端上下文菜单归 `terminal_cat`（`ct_menu_actions.cc` / `ct_menu.h`）；复制/粘贴/重置动作经 `CtActions::terminal_copy/terminal_paste/terminal_reset`（`ct_main_win_vte.cc:157-165`）。
- 代码执行到终端的链路（`codexec_type` 映射、确认位 `codeExecConfirm`）归 T6.3 状态机；本任务只冻结终端面板自身状态与接线口径。

## 2. 本机离线可得性核查（只读探针）

| 候选项 | 计划版本 | 本机状态 | 证据 / 命令 |
| --- | --- | --- | --- |
| `vt100` | 0.18.1 | **离线缓存缺失** | `~/.cargo/registry/src/` 下无 `vt100*`；`Cargo.lock` 无条目；`CARGO_NET_OFFLINE=true`（`scripts/m4-env.sh:14`），联网拉取不可用 |
| `portable-pty` | 0.9.0 | **离线缓存缺失** | `~/.cargo/registry/src/` 下仅有 `portable-atomic-1.15.0` / `portable-atomic-util-0.2.8`，无 `portable-pty`；`Cargo.lock` 无条目 |
| GPUI 终端部件 | — | **不存在** | `gpui-0.3.0` / `gpui-kit-0.10.0` / `gpui-pre-0.3.12` 源码（`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`）中 `terminal` 仅出现在按键 dispatch/keymap 上下文，无终端面板 widget；应用侧只允许依赖 `gpui-kit`，不直接依赖 gpui（D4，`docs/rust/plan/decisions.md`） |
| 系统 PTY | — | 内核 PTY 可用（`/usr/include/pty.h`、`/usr/bin/script`），但缺终端 emulator  crate 后无法形成面板；v1 不暴露 PTY 接口 | `command -v script`、`ls /usr/include/pty.h` |
| 系统 shell | — | `/bin/bash` 存在；v1 不在沙箱内 spawn 子进程 | 上游默认 `/bin/bash`（`ct_const.h:68`） |

> 核查口径：本阶段未执行 cargo 编译；未联网；registry index / cache 与 `Cargo.lock` 均无 `vt100`、`portable-pty`、`criterion` 条目。

## 3. 决策

### 3.1 v1 决策：降级为纯逻辑占位（D3 允许）

- **不引入** `vt100` / `portable-pty` / 任何终端 emulator crate；**不 spawn** 真实 shell、不打开 PTY、不残留后台进程；**不新增** GPUI 终端 widget 依赖。
- B 阶段只冻结一个无 GPUI 类型、无进程、无文件/网络访问的纯状态模块（见 §4），把上游配置键与面板状态口径在 Rust 侧登记，为后续联网落地留出明确接口。
- 真机终端面板（渲染、PTY、复制/粘贴/重置、滚动、字体、菜单）属后续波次，A0 拍板后单独立任务；不在 v1 夹带。

### 3.2 冻结的占位契约（`crates/ct-ui/src/terminal_panel.rs`）

> 纯逻辑层；不持有 `gpui` 实体句柄，不 spawn 子进程，不读写配置文件（配置读写复用 T6.1/既有 config 层）。

1. **可见性状态**：`TerminalPanelState { visible: bool, detached: bool }`；`toggle()` 在可见/隐藏间切换；`set_visible(bool)`；初始值来自配置 `vte_visible`（默认 `false`）。
2. **配置快照读取**：`TerminalPanelConfig { shell: String, font: String, codexec_vte: bool, custom_term: String }`，构造自既有 config 读取结果；缺省壳 `"bash"`、缺省字体 `"Monospace 10"`；不直接解析 `config.cfg`。
3. **标题与提示**：`title() -> &str`（固定面板标题，对齐上游 "Terminal" 口径）；`status_hint() -> String`：降级态返回 "Terminal panel unavailable in this build" 类提示；未实现真实输出流。
4. **执行投递口径（占位）**：`exec_command(cmd: &str) -> TerminalDispatch` 返回枚举 `NotSupported`（降级态）；不在 v1 喂入 PTY；真实 `feed_child` 语义待 OBS-01 落地。
5. **命令/动作映射**：不新增快捷键；`terminal_cat` 动作在 T4.1 命令表中保持既有 `MenuCategory::Other` 桩；复制/粘贴/重置动作 v1 不接线。

### 3.3 验收（降级路径）

- 决策记录完整（本 spike §1–§4 证据闭环）；
- 纯逻辑单测覆盖：初始可见性、toggle/set_visible、配置缺省与回读、标题/降级提示、`exec_command` 返回 `NotSupported`；
- 测试与产品代码无 `unsafe`、无 `panic!`/`unwrap`/`expect`（测试构造除外）、无子进程/网络/文件访问；
- 不残留 shell 进程；A 阶段不做 GUI 冒烟。

## 4. 证据等级与未决

- 证据：[S] `out/oracle-src/src/ct/ct_main_win_vte.cc`（行号见 §1.1）、`ct_config.h/.cc`、`ct_const.h`；[H] `docs/rust/spec/config-keys.md`、`docs/rust/REIMPLEMENTATION_PLAN.md:145,502`、D3；[T] 本机 registry 缓存 / `Cargo.lock` / GPUI 源码只读探针。
- OBS-01：联网后评估 `vt100 + portable-pty` 组合或 GPUI 官方终端部件；许可证、API 成熟度与离线复用策略在 spike 更新后由 A0 批准。
- OBS-02：真实 PTY 生命周期（spawn/回收/退出码/信号）与沙箱进程组清理口径，随终端落地任务冻结。
- OBS-03：终端字体/字号/滚动历史/词字符等渲染偏好，随 gpui-rich 渲染能力核对。
- OBS-04：代码执行投递（`codexec_vte` / `custom_codexec_term`）与 T6.3 状态机对接点。

## 5. B 阶段复核（2026-12-28，`agent/T6.4-impl`）

- 离线结论不变：registry 仍无 `vt100*`/`portable-pty`/`criterion`，`Cargo.lock` 无条目；
  未引入任何终端/PTY 依赖。
- 占位模块已落地：`crates/ct-ui/src/terminal_panel.rs`（状态/配置快照/标题/提示/
  `TerminalDispatch::NotSupported`），5 条 headless 用例通过；详见
  `docs/rust/reports/T6.4.md`、`docs/rust/plan/handoff/T6.4.md`。
- 降级验收：无 shell/PTY 冒烟；真机面板与 PTY 生命周期仍按 OBS-01/02 留后续任务。
