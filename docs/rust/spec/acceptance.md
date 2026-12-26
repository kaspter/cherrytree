# 验收协议（acceptance.md）— v1.0（M0 冻结）

> 状态：**已冻结（v1.0，2026-12-26，M0 Gate）**。经 AH 确认；阈值变更须走 `docs/rust/plan/decisions.md`。

| 层级 | 指标 | 阈值或判据 | 判定命令（目标） |
| --- | --- | --- | --- |
| L0 | 构建与门禁 | exit 0；无 clippy 警告；无 unsafe；依赖守卫通过 | `bash scripts/check.sh` |
| L1 | fixtures 读入 dump 与原表/原树 | 0 字段差异；blob sha256 一致 | `cargo run -p ct-testkit -- compare` |
| L1 | 往返属性测试 | 0 失败；随机文档 ≥ 100 例 | `cargo run -p ct-testkit -- roundtrip --all` |
| L1 | 与原版互读 | 原版 CLI 能打开并导出 Rust 写出的文件 | `scripts/oracle/export_check.sh` |
| L2 | 导出 txt、html 与原版差异 | 规范化后 0 差异，资源清单一致 | `cargo run -p ct-testkit -- export-diff` |
| L2 | 12 个导入器 | 与原文语义等价，无 panic | `cargo test -p ct-import` |
| L2 | CLI 选项矩阵 | 每项退出码与输出与原版一致 | `cargo run -p ct-cli -- selftest` |
| L3 | 操作回放 dump | 样例集 100% 一致 | `cargo run -p ct-testkit -- replay --all` |
| L4 | 只读渲染与交互冒烟 | 走查清单全部通过 | 冒烟脚本 + 手工走查表 |
| 性能 | 打开、保存、树滚动、搜索 | 不慢于 M0 原版基线 20%（D2） | `cargo bench`、`perf-report.md` |
| 稳定 | 长跑 | 30 分钟连续操作无崩溃、无 panic、内存不增长 | 冒烟脚本 |

## 冻结记录

- 冻结版本：v1.0
- 冻结人：AH / A0
- 冻结时间：2026-12-26
- 依据：M0 Gate 人工确认点，D1–D6 决策记录已获 AH 批准（D1 按本文件阈值执行）
