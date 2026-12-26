# AV 复核 T0.3

- 审查对象：`agent/T0.3` @ `9d2e2b1b`
- 方式：干净 worktree `/tmp/ct-av-t03`（detached `9d2e2b1b`）+ 全新 target `/tmp/ct-av-t03-target`，`cargo build --offline --locked` 从零构建，Xvfb `:97` 独立运行
- 结果：PASS

| 检查 | 结果 |
| --- | --- |
| `CARGO_TARGET_DIR=/tmp/ct-av-t03-target cargo build --offline --locked --manifest-path spikes/gpui_linux/Cargo.toml` | exit 0，全新 target 耗时 213 s（3m33s），0 warning；`git status --porcelain` 为空（lock 未漂移） |
| Xvfb `:97` 启动 `/tmp/ct-av-t03-target/debug/gpui-linux-spike` | 存活 ≥ 6 s，stderr 0 字节 |
| `compare -metric AE docs/rust/spikes/gpui-linux-xvfb.png /tmp/gpui_evidence/av-shot.png null:` | `0`（逐像素一致），截图 sha256 均为 `a6e1c994c12bcd9933bca03c7960ef40d3f7d3fed2e05f91361971ece852a0e1` |
| `env -u DISPLAY WAYLAND_DISPLAY=wayland-0 XDG_RUNTIME_DIR=/tmp/xdg-rt <bin>` | exit 101，panic 于 `gpui-pre-linux-0.3.12/src/linux/platform.rs:381:45`（与报告一致） |
| `env -u DISPLAY -u WAYLAND_DISPLAY timeout 6 <bin>` | exit 124（存活到超时），stderr 0 字节（headless 回落，与报告一致） |
| `bash scripts/check.sh`（干净 worktree） | exit 0（依赖守卫、unsafe 守卫、fmt、clippy、test 全通过） |
| `python3 scripts/check_decisions.py --require D1,D2,D3,D4,D5,D6` | exit 0，PASS |
| `grep -rn unsafe spikes/gpui_linux/src spikes/gpui_linux/run_xvfb.sh` | 0 处 |
| 写域外改动 | `.gitignore`、`Cargo.toml`（仅 metadata 基线）、`REIMPLEMENTATION_PLAN.md`（首页/§3.1）、`decisions.md`（D4 追加补充，不改旧记录）；与报告一致，基线修正待 AH 确认，不阻塞 AV |
| 证据等级 | [O] 干净检出实测（清理后重建 + 截图比对 + 三种显示环境）；[H] `Cargo.lock`/gpui-pre-linux 源码；[S] gpui-rich 示例 |
| 入库大小 | 最大新增文件 `spikes/gpui_linux/Cargo.lock` 179,664 字节、`docs/rust/spikes/gpui-linux-xvfb.png` 43,815 字节，均 < 1 MB；`spikes/**/target/` 已忽略 |

## 结论

T0.3 验收通过，可标记 done。无整改项。遗留：Wayland 真机渲染待补验（R6，归 T4.1）、基线修正与 D1–D6/验收协议冻结待 AH 人工确认（M0 Gate 人工确认点）。