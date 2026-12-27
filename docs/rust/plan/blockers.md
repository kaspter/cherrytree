# 阻塞与提问（blockers.md）

> 仅 A0 维护。格式见计划 §8.4。
> `[BLOCKER] Tx.y / 一句话问题` + 背景 / 已尝试 / 选项 / 需要谁回答。关闭后保留解决摘要。

## [CLOSED 2026-12-27] [BLOCKER] T3.4 / PDF 导出缺少排版/字体依赖，需 AH 选型批准

- **关闭摘要**：AH/北仑于 2026-12-27 选定 **P2：`printpdf 0.14.0`**（纯 Rust，`MIT AND BSD-3-Clause`，`default-features=false, features=["png"]`），决策记录见 `decisions.md` D7。A0 已更新依赖基线并将 `printpdf` 加入 `ct-export`，T3.4 状态恢复 `in_progress`，B 阶段启动。

- 背景：T3.4 A 阶段（spike + 规格 + 任务卡）已完成并合入 `reimpl`（`docs/rust/spikes/pdf-typography.md`、`docs/rust/spec/pdf-export.md`、`docs/rust/plan/tasks/T3.4.md`，commit `e5420ba9`）。`ct-export` 当前锁定依赖（99 crate）中无 PDF 写入、字体解析或排版度量库；按计划 §3.1/§8.3/§8.4，新增三方依赖必须先经 AH 批准并做许可证登记，B 阶段不得改 `Cargo.toml`/`Cargo.lock`。
- 已尝试：完成上游 `ct_export2pdf.cc`/`ct_print.cc` 行为取证（A4、Sans/Monospace 11、页脚、链接注释、图片 XObject）；用系统 poppler 22.02.0 实测 `pdftotext/pdfinfo/pdffonts/pdftoppm` 可用；系统 Cairo 1.16.0、Pango 1.50.6、Pangocairo 1.50.6、GLib 2.72.4 及 CJK 字体（WQY Zen Hei / Noto Sans CJK / DejaVu）在位；手写 PDF 原语实验（CIDFontType2/Identity-H + ToUnicode CMap）可被 poppler 抽取中文/拉丁/西里尔并支持 Link 注释与图片 XObject；完整手写排版引擎因缺字体度量与文字整形积木不采用；未改任何 Cargo 文件。
- 选项：
  - **P1（推荐，与上游同构）**：`cairo-rs 0.22.11` + `pango 0.22.9` + `pangocairo 0.22.9`，链系统库、不引 GTK；需 AH 批准新增 3 个 crate（许可证待 C2 登记），首次 `cargo fetch` 需联网后锁入 `Cargo.lock`；B 阶段需先验证本机链接。
  - **P2（纯 Rust 备选）**：`printpdf 0.14.0`（`MIT AND BSD-3-Clause`，自带 azul-layout/allsorts/lopdf/flate2）；需 AH 批准依赖集合及 CJK 换行/分页实测。
  - **P3**：将 T3.4 转后续里程碑，M3 暂以 TXT/HTML/导入器/CLI 收口（M3 Gate 人工确认点需记录 PDF 未完成）。
- 需要谁回答：**AH / 北仑**（选择 P1 / P2 / P3，并批准对应新增依赖）。
- 阻塞自：2026-12-27（T3.4 状态 `blocked`；T3.1/T3.2/T3.3/T3.5/T3.6 不受依赖阻塞）。
- 临时绕过：无（不以外部子进程/伪 PDF 绕过验收；不自行改 Cargo）。