# 决策记录（decisions.md）

> 规则（计划 §14）：未收到 AH 明确修改前，一律按“默认值”执行并记录；修改须由 AH 确认并同步更新 `docs/rust/spec/acceptance.md`（若涉及阈值）。
> 格式：每个决策一个 `## D<n>` 小节，含 `- 状态:` 与 `- 结论:`；`scripts/check_decisions.py` 按此解析。

## D1 — 验收口径
- 状态: approved
- 结论: 接受“非逐字节一致、语义与行为等价”，阈值按 `docs/rust/spec/acceptance.md`（M0 冻结）
- 记录时间: 2026-12-26
- 批准人: AH（2026-12-26 确认，M0 Gate 人工确认点）

## D2 — 目标平台与性能预算
- 状态: approved
- 结论: Linux 为 v1 唯一 GA 平台（X11 首选，Wayland 以 T0.3 spike 结论为准）；core 保持无平台依赖；性能不慢于 M0 基线 20%
- 记录时间: 2026-12-26
- 批准人: AH（2026-12-26 确认，M0 Gate 人工确认点）

## D3 — 范围边界：Windows、macOS、VTE、LaTeX
- 状态: approved
- 结论: Windows 与 macOS 不进本期；VTE 面板与 LaTeX 图片按决策门可降级；Android 只留接口
- 记录时间: 2026-12-26
- 批准人: AH（2026-12-26 确认，M0 Gate 人工确认点）

## D4 — gpui-rich 版本锁定与升级策略
- 状态: approved
- 结论: 锁定 0.1.0-pre.3（或 T0.3 spike 指定的 patch）；升级单独立任务，只改 ct-editor 与转换测试
- 记录时间: 2026-12-26
- 批准人: AH（2026-12-26 确认，M0 Gate 人工确认点）
- 2026-12-26 T0.3 spike 结论补充: gpui-rich 0.1.0-pre.3 与 gpui-kit 0.10.0（传递 gpui-pre 0.3.12）组合可编译渲染；`gpui 0.3.0 + gpui-kit 1.1.0` 无法解析，已从基线移除。应用侧只依赖 gpui-kit，不直接依赖 gpui。证据 `docs/rust/spikes/gpui-linux.md`

## D5 — 许可证与上游代码来源
- 状态: approved
- 结论: 仓库沿用 GPL-3.0；上游 C++ 只作规格与 oracle，不逐行翻译；引用片段注明文件与行号；新增依赖逐个登记许可证
- 记录时间: 2026-12-26
- 批准人: AH（2026-12-26 确认，M0 Gate 人工确认点）

## D6 — 入库与测试数据政策
- 状态: approved
- 结论: `tests/data_данные` fixtures 只读入库（约 400 KB）；`out/`、`target/`、截图、导出物、>1 MB 文件不入库；`manifest.sha256` 记录生成物哈希
- 记录时间: 2026-12-26
- 批准人: AH（2026-12-26 确认，M0 Gate 人工确认点）

## D7 — T3.4 PDF 后端选型（P2 printpdf）
- 状态: approved
- 结论: AH 选定 T3.4 PDF 导出后端为 P2：`printpdf 0.14.0`（纯 Rust，许可证 MIT AND BSD-3-Clause）；禁用默认 `html` 特性，仅启用 `png` 图像解码特性；不引入 cairo/pango 系统绑定，不引入 GTK。字体从系统字体目录按固定候选顺序加载（CJK 优先 WQY Zen Hei / Noto Sans CJK，拉丁/等宽 DejaVu），不读取 `/home` 或 `out/`。
- 记录时间: 2026-12-27
- 批准人: AH（北仑 2026-12-27 选择 P2）
- 影响: T3.4 blocker 关闭；`printpdf = "=0.14.0"` 从 baseline metadata 移入 `[workspace.dependencies]` 并由 `ct-export` 采用；C2 复核许可证/传递依赖。
