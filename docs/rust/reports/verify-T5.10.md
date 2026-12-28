# T5.10 验证记录

- 日期：2026-12-27
- 仓库：/home/user/Doubao/chats/38461984709403650/cherrytree（reimpl）

## 证据复核

- `docs/rust/spikes/spellcheck.md` §4.1 离线可得性核查命令与结果：registry 源码无匹配、索引 0 条、cache 无压缩包、`Cargo.lock` 无拼写依赖。
- `Cargo.lock` / `Cargo.toml` 无 zspell/hunspell 依赖；`crates/ct-editor/src` 无 spell*.rs（降级不实现）。
- 系统侧只读证据：`libhunspell-1.7.so.0` 存在、`/usr/share/hunspell` 仅 en_US；未安装/修改系统包。

## 验收判据

| 判据 | 结果 |
| --- | --- |
| spike 报告含可复现命令、离线证据、结论/风险/待联网清单 | PASS |
| 未改 Cargo/源码/系统 | PASS（本轮仅更新 spike 决策栏与新增 T5.10 文档） |
| 验收降级分支「记录降级结论」 | PASS（`spikes/spellcheck.md` + `reports/T5.10.md`） |

## 待办

- 真机/联网后的依赖准入、许可证登记、渲染/交互 spike 归后续波次。
