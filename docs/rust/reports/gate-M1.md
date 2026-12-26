# Gate M1 记录

- 时间/触发：2026-12-27（UTC+8）/ AH 回复「继续」放行 M1 Gate 并进入 M2；A0 生成 Gate 记录并执行自动判定
- 任务状态：T1.1 done、T1.2 done、T1.3 done、T1.4 done、T1.5 done、T1.6 done、T1.7 done（来源 `docs/rust/plan/status.json`）
- 自动检查：`bash scripts/gate.sh M1` → exit 0，`PASS M1: 7 个任务均 done 且检查通过` / `GATE M1: PASS`
- 逐项验收：

| 任务 | 关键命令（全部 `--offline --locked`） | exit | 证据 / 报告 |
| --- | --- | --- | --- |
| T1.1 `ct-core` 模型与契约 | `cargo test -p ct-core --offline --locked && bash scripts/check.sh` | 0 | `docs/rust/reports/T1.1.md`、`verify-T1.1.md`；35 passed / 0 failed；`ct-core` 依赖守卫无 IO/GUI/time |
| T1.2 `.ctb` 只读加载 | `cargo test -p ct-storage ctb_read --offline --locked && cargo run -q -p ct-testkit --offline --locked -- compare --fixture test_документ.ctb && bash scripts/check.sh` | 0 | `docs/rust/reports/T1.2.md`、`verify-T1.2.md`；`ctb_read` 8 passed；两份 `.ctb` fixture exact diff 0；旧 3 列 `children` 兼容 |
| T1.3 `.ctd` 只读加载 | `cargo test -p ct-storage ctd_read --offline --locked && cargo test -p ct-testkit --offline --locked && cargo run -q -p ct-testkit --offline --locked -- compare --fixture test_документ.ctd && bash scripts/check.sh` | 0 | `docs/rust/reports/T1.3.md`、`verify-T1.3.md`；`ctd_read` 11 passed；3 份 `.ctd` fixture exact diff 0；共享节点/树序/offset 归一化覆盖 |
| T1.4 富文本标记解析 | `cargo test -p ct-format --offline --locked && cargo test -p ct-storage ctd_read --offline --locked && cargo run -q -p ct-testkit --offline --locked -- compare --fixture test_документ.ctd && bash scripts/check.sh` | 0 | `docs/rust/reports/T1.4.md`、`verify-T1.4.md`；两轮独立 AV PASS；57 子树 0 差异、54 条对抗断言全 PASS |
| T1.5 加密容器读取 | `cargo test -p ct-storage crypt_read --offline --locked && cargo test -p ct-storage --offline --locked && bash scripts/check.sh` | 0 | `docs/rust/reports/T1.5.md`、`verify-T1.5.md`；`crypt_read` 10 passed；`.ctx`/`.ctz`/`7zr.ctz` 解包与文档核对；错误密码/空密码/篡改边界覆盖 |
| T1.6 目录型多文件读取 | `cargo test -p ct-storage multifile_read --offline --locked && cargo test -p ct-storage --offline --locked && bash scripts/check.sh` | 0 | `docs/rust/reports/T1.6.md`、`verify-T1.6.md`；multifile 21 passed、`ct-storage` 51 passed；C1 首轮 F1–F7 修复后终审 PASS |
| T1.7 全量 fixtures compare harness | `cargo test -p ct-testkit --offline --locked && cargo run -p ct-testkit --offline --locked -- compare && bash scripts/check.sh` | 0 | `docs/rust/reports/T1.7.md`、`verify-T1.7.md`；17 passed / 0 failed；10 fixtures `fixture_count=10, exact=true, difference_count=0`；`--with-timestamps` 全量 0 diff；独立 C2/AV PASS with minors |

- 交叉检查：
  - `python3 scripts/check_decisions.py --require D1,D2,D3,D4,D5,D6` → exit 0，`PASS: 6 项决策记录齐备`。
  - `bash scripts/gate.sh M1`（提交 `329deae7` 后干净工作树）→ exit 0，`GATE M1: PASS`。
  - `docs/rust/plan/blockers.md` 无 open blocker；`docs/rust/spec/acceptance.md` v1.0 存在且已冻结；`out/`、`target/` 未入库；无新增 >1 MB 非白名单入库文件。
  - 全量 compare 基线（2026-12-27，`reimpl` @ `21e4cb52`）：`schema_version=1, fixture_count=10, exact=true, difference_count=0`，覆盖 2 ctb + 3 ctd + 1 ctx + 2 ctz + 2 多文件目录。
- 未决阻塞：无。
- 已知差异：已复核并更新 `docs/rust/spec/known-diffs.md`（2026-12-27）：
  - 产品读路径已知差异 **19 项**（KD-01–KD-19），逐项登记证据等级、影响与处置；其中 KD-01/02/05/06/14/16/19 明确移交 M2（T2.2/T2.3/T2.4/T2.5）处理，KD-04 移交提取/导出/UI 落盘层，其余为只读安全收紧或兼容宽松项，均已接受。
  - 验证工具/规格未决项 **8 项**（H-01–H-08，来自 T1.7 C2 minors 与 canonical §12），均非产品读路径行为差异，不阻塞 M1 Gate；建议在 M2 的 T2.4/测试加固任务优先关闭 H-02、H-03、H-01。
  - 结论：无阻断 M1 Gate 的已知差异。
- 遗留风险（不阻塞 M1）：T1.7 目录列表哈希/`CanonicalDump` 信封尚未接入 compare（spec §8.2/§12 已标未决）；`ct-core` v1.0 `bool` 字段导致 double underline 与 `invisible h1..h6` 往返信息损失（KD-05/KD-06，移交 M2 决策）；`gpui-rich` 仍为 pre 阶段，升级单独立任务。
- 人工确认：**AH 已确认（2026-12-27）** —— 回复「继续」放行 M1 Gate 并进入 M2。
- 结论：**PASS**（自动检查 exit 0 + AH 人工确认）。按计划 §9/§16 合并 `reimpl → RustCT`、打 tag `m1` 并推送 `RustCT`、`m1` 与 `reimpl`；随后启动 M2 波次（T2.1/T2.2/T2.6 并行，T2.3/T2.4/T2.5 按依赖推进）。