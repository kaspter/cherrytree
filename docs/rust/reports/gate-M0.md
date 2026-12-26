# Gate M0 记录

- 时间/触发：2026-12-26 22:55（UTC+8）/ A0 在 T0.3 合入 `reimpl@0914f64e` 后
- 任务状态：T0.1 done、T0.2 done、T0.3 done、T0.4 done、T0.5 done（来源 `docs/rust/plan/status.json`）
- 自动检查：`bash scripts/gate.sh M0` → exit 0，`PASS M0: 5 个任务均 done 且检查通过` / `GATE M0: PASS`
- 逐项验收：

| 任务 | 关键命令 | exit | 证据 / 报告 |
| --- | --- | --- | --- |
| T0.1 cargo workspace 骨架 | `cargo build --workspace && cargo test --workspace && cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings` | 0 | `docs/rust/reports/T0.1.md`、`verify-T0.1.md`；11 个成员、`forbid(unsafe_code)`、`ct-dependency-baseline` |
| T0.2 门禁脚本与模板 | `bash scripts/check.sh && bash scripts/test_checks.sh && python3 scripts/check_decisions.py --require D1,D2,D3,D4,D5,D6` | 0 | `docs/rust/reports/T0.2.md`、`verify-T0.2.md`；三项故障注入按预期失败 |
| T0.3 GPUI 栈 spike | 干净 worktree 全新 target：`cargo build --offline --locked --manifest-path spikes/gpui_linux/Cargo.toml`；Xvfb 运行 + `compare -metric AE`；`bash scripts/check.sh` | 0 | `docs/rust/reports/T0.3.md`、`verify-T0.3.md`、`docs/rust/spikes/gpui-linux.md`；全新构建 213 s、0 warning；截图 AE=0（sha256 `a6e1c994…2a0e1`）；基线修正为 `gpui-kit 0.10.0` + `gpui-rich 0.1.0-pre.3` |
| T0.4 Oracle 构建 | `bash scripts/oracle/cherrytree.sh --export_to_html_dir /tmp/ct_out2 crates/ct-testkit/fixtures/test_документ.ctb` | 0 | `docs/rust/reports/T0.4.md`、`verify-T0.4.md`、`docs/rust/oracle.md`；上游 v1.7.4（`1d4923ea`）二进制 sha256 `8210c6fd…1d69eb`，导出 17 文件 49,050 字节 |
| T0.5 ct-testkit 雏形 | `cargo test -p ct-testkit && cargo run -q -p ct-testkit -- list && bash scripts/check.sh` | 0 | `docs/rust/reports/T0.5.md`、`verify-T0.5.md`、`docs/rust/spec/canonical-dump.md`；67 fixtures（399,956 字节），hash 稳定 |

- 交叉检查：`python3 scripts/check_decisions.py --require D1,D2,D3,D4,D5,D6` → PASS（6 项齐备）；`blockers.md` 无 open blocker；`out/`、`target/` 未入库；最大入库新增文件 < 1 MB。
- 未决阻塞：无。
- 已知差异：`docs/rust/spec/known-diffs.md` 已复核，M0 阶段暂无行为差异登记（尚无功能实现）。
- 遗留风险（不阻塞 M0）：R6 Wayland 真机渲染未验证（沙箱无合成器，按 D2 默认以 X11/Xvfb 为回归后端，T4.1 前补验）；`gpui-rich` 处于 pre 阶段，升级单独立任务。
- 人工确认：**待 AH** —— D1–D6 决策记录（含 D4 追加的 GPUI 基线修正）、`docs/rust/spec/acceptance.md` 由 v0.1 草案冻结为 v1.0、依赖基线确认。
- 结论：**自动检查 PASS**（`status.json` 中 `gates.M0.state=passed`，`approved_by=null`）。按计划 §9/§16，AH 人工确认并同意后再合并 `reimpl → RustCT`、打 tag `m0` 并推送 `RustCT`；本轮未触碰 `RustCT`。