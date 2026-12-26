# T1.6 复核记录（本地验收 + 独立 AV 回填）

- 被验分支：`agent/T1.6`
- 复核日期：2026-12-27
- 本地验收（B1，worktree `/tmp/ct-t16`，`--offline --locked`）：

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage multifile_read --offline --locked` | 0 | **21 passed, 0 failed**（30 filtered；另有 1 个解析器单元测试不匹配过滤词） |
| 2 | `cargo test -p ct-storage --offline --locked` | 0 | **51 passed, 0 failed**（ctb 8 + ctd 11 + crypt 10 + multifile 22，无回归） |
| 3 | `bash scripts/check.sh` | 0 | `[check] all checks passed`（依赖守卫 / unsafe 守卫 / fmt / clippy `-D warnings` / 全 workspace 测试） |

- 环境：`export PATH="$HOME/.cargo/bin:$PATH"`；cargo 1.101.0 / rustc 1.101.0；无新依赖、无 `unsafe`。

## C1 复核 delta（2026-12-27）

C1 首轮结论 PASS WITH MINORS（无 Blocker），本轮按 F1/F2/F3/F4/F7 收敛：

- F1：兜底分类——仅 `Xml`/`InvalidRoot`/`InvalidUtf8` 等 XML 解析层失败才 header-only 重解析；`InvalidBase64`/`InvalidAnchorOffset` 等语义投影错误直接上抛。新增垃圾 base64、offset 越界两个“不兜底”测试；`SourCherry` 仍兜底成功。
- F2：新增逃逸节点目录 `UnsafeNodeDir`、非普通文件（目录）blob 候选 `UnsafeBlob` 两个 tempdir 测试。
- F3：`parse_i64_opt` 严格十进制，拒绝尾随非数字/小数/超范围，不部分消费、不 clamp；补单元测试与两个 CSV 用例。
- F4：全树已见 id 集合检出跨目录重复（目录 id / XML unique_id），返回 `DuplicateNodeId`；补跨目录重复测试。
- F7：生产路径 `expect` 改为 `ok_or` 错误返回。

本轮本地验收：上表三项全部 exit 0；clippy `-D warnings` 无告警。

## 独立 AV（C1 最终复核，2026-12-27）

- 结论：**PASS（可合并）**；无 BLOCKER、无 MAJOR。
- 被验提交：`agent/T1.6` @ `d9bb288c`（含 `611176ca` feat、`f27eaacb` C1-fix、`ad5f1849` docs、`88e35cc3`/`d9bb288c` spec 映射）。
- 环境：干净 detached worktree `/tmp/ct-av-t16b` + 全新 `CARGO_TARGET_DIR=/tmp/ct-av-t16-target-b`，`CARGO_NET_OFFLINE=true`，cargo/rustc 1.101.0，全部 `--offline --locked`。

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage multifile_read --offline --locked` | 0 | 21 passed; 0 failed（30 filtered） |
| 2 | `cargo test -p ct-storage --offline --locked` | 0 | 51 passed; 0 failed（ctb 8 / ctd 11 / crypt 10 / multifile 22） |
| 3 | `bash scripts/check.sh` | 0 | `[check] all checks passed`（依赖/unsafe/fmt/clippy -D warnings/全 workspace 测试） |

- 首轮 findings 闭环：F1 仅 XML 解析层失败才 header-only 兜底，语义投影错误直接上抛（新增垃圾 base64/offset 越界测试）；F2 补 `UnsafeNodeDir`、非普通文件 blob 候选测试；F3 `parse_i64_opt` 严格十进制（拒绝尾随非数字/溢出）；F4 跨目录重复 `unique_id` 检出 `DuplicateNodeId`；F5 spec §6.1 错误映射与代码一致；F7 生产路径无 `expect`。
- 独立对抗验证：类型边界、目录 blob→`UnsafeBlob`、64 字符非 hex→`InvalidSha256`、缺 `unique_id`→`NodeXmlParse` 均符合预期；Python 独立核对两 blob（2870 B / 21 B）sha256 与文件名一致。
- 遗留非阻断 Info：F6 canonical 祖先归属建议后续改组件边界比对；R1/R2 错误归类粒度后续细化。
- 详情：`/tmp/ct-t16-av-final.md`、`/tmp/ct-t16-c1-review.md`。
