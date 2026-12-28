# T5.4 字符格式全套规格（M5 波次，A 阶段冻结稿 v1.0）

> 用途：冻结 T5.4「字符格式」在 `crates/ct-editor` 的操作口径、选区语义、core `SpanStyle` 映射、事务粒度、gpui-rich 能力边界、公开 API 草案与回放测试矩阵；上游行为以 `out/oracle-src/src/ct/` 源码为准，引用处注明文件与行号。
> 阶段边界：本文件是 **A 阶段规格**；T5.1 文档桥尚未合入，依赖桥面的签名标注 `[T5.1-ALIGN]`（§10），B 阶段落地后回填。本任务不改产品代码、不改 core/storage/format/testkit，不新增三方依赖。
> 关联规格：`core-model.md` §4.2（`SpanStyle` 字段映射）、`richtext-markup.md` §2.2/§5.4（属性 token 与解析口径）、`readonly-render.md` §3.1（只读样式映射对照）、`editor-transactions.md` §5.1（显式格式动作事务分组）、`text-input-ime.md`（选区模型）。

## 1. 范围与边界

### 1.1 本任务覆盖

| # | 操作 | 上游动作 | core 落点 |
| --- | --- | --- | --- |
| F1 | 粗体 | `apply_tag_bold` → `weight="heavy"`（`ct_actions_format.cc:166-170`） | `SpanStyle.weight: Option<Weight>` |
| F2 | 斜体 | `apply_tag_italic` → `style="italic"`（`:173-177`） | `SpanStyle.italic: bool` |
| F3 | 下划线 | `apply_tag_underline` → `underline="single"`（`:180-184`） | `SpanStyle.underline: bool` |
| F4 | 删除线 | `apply_tag_strikethrough` → `strikethrough="true"`（`:187-191`） | `SpanStyle.strikethrough: bool` |
| F5 | 前景色 | `apply_tag_foreground`（`:152-156`） | `SpanStyle.foreground: Option<String>`（原始串） |
| F6 | 背景色 | `apply_tag_background`（`:159-163`） | `SpanStyle.background: Option<String>`（原始串） |
| F7 | 缩放 | `apply_tag_small/superscript/subscript`（`:246-264`）；`h1..h6` 经 `_apply_tag_hN`（`:237-243`） | `SpanStyle.scale: Option<TextScale>`（`h1..h6/small/sup/sub`） |
| F8 | 等宽 | `apply_tag_monospace` → `family="monospace"`（`:267-271`） | `SpanStyle.family: Option<FontFamily>` |
| F9 | 链接格式 | `apply_tag(TAG_LINK, …)`（`:391-406`） | `SpanStyle.link: Option<String>`（原始串） |

### 1.2 本任务不覆盖（归属其他任务，禁止夹带）

| 能力 | 归属 | 说明 |
| --- | --- | --- |
| 事务/撤销重做粒度与栈 | T5.2 | T5.4 只上报显式格式动作；分组/去重/容量归 txn 模块 |
| 选区/光标/IME/选区替换 | T5.3 | 选区范围、affinity、scalar↔byte 换算复用 T5.3 接口 |
| 段落对齐（justify left/center/right/fill） | T5.5 | `apply_tag_justify_*`（`ct_actions_format.cc:301-334`）为段落级操作 |
| 段落缩进/反缩进 | T5.5 | `apply_tag_indent`/`reduce_tag_indent`（`:194-220`） |
| 列表增删/缩进/编号 | T5.5 | `list_bulleted/numbered/todo_handler`（`:274-298`） |
| 剪贴板格式、拖拽 | T5.9 | — |
| 清除全部格式 | T5.4 附带（见 §5.6），但其跨属性清理口径对齐 `_remove_text_formatting` | — |
| 拼写检查 | T5.10 | — |

### 1.3 上游取证清单

- [S] `ct_actions_format.cc`：`apply_tag` 主流程（`:336-523`）、各格式入口（`:152-271`）、最近标签复用 `apply_tags_latest`（`:74-90`）、清除格式 `_remove_text_formatting`（`:93-149`）。
- [S] `ct_const.h:136-160,238-250`：标签属性前缀与取值；`ct_main_win_buffer.cc:243-321`：属性解析口径。
- [S] `ct_text_view.cc:514-520`：链接命中分发；`ct_actions_others.cc:405-470`：链接四类分发。
- [T] core：`crates/ct-core/src/content.rs:99-135`（`SpanStyle`）；`ct-format/src/link.rs`（`LinkTarget::parse/to_raw`）。
- [T] 只读映射：`readonly-render.md` §3.1（gpui-rich `InlineStyle` 对照与降级项 KD-RO-04/05/10）。

## 2. 上游模型与 core 映射

### 2.1 属性一一对应（core-model §4.2）

上游 GTK tag 名形如 `weight_heavy`/`foreground_<color>`/`style_italic`/…；规范化 IR 落 `SpanStyle` 字段。颜色与链接**保留原始属性串**（12 位色、base64 链接目标不规范化丢弃），解析/规范化归 `ct-format`（T1.4）。

| 上游属性 | 取值 token | IR 字段 | 缺省 |
| --- | --- | --- | --- |
| `weight` | `heavy` | `weight: Some(Heavy)`；其余/缺省 `None` | `None` |
| `style` | `italic` | `italic` | `false` |
| `underline` | `single` | `underline` | `false`（double 不被 IR 承载） |
| `strikethrough` | `true`/`1`（大小写不敏感） | `strikethrough` | `false` |
| `scale` | `h1..h6/small/sup/sub` | `scale: Option<TextScale>`；未知 → `None` | `None` |
| `family` | `monospace` | `family: Some(Monospace)`；其余 → `None` | `None` |
| `foreground` | 自由型原色串 | `foreground: Option<String>`；空/缺省 `None` | `None` |
| `background` | 自由型原色串 | `background: Option<String>` | `None` |
| `link` | `webs …/node N/fold <b64>/file <b64>` | `link: Option<String>` | `None` |
| `invisible` | `true`/`h1..h6` | `invisible: bool`（v1 只读映射，编辑入口见 OBS-04） | `false` |
| `indent` | 非负十进制 u32 | `indent: Option<u32>`（段落缩进，归 T5.5） | `None` |

### 2.2 段落级 vs 字符级

- `h1..h6`、`justification`、`indent` 在上游作用于**整段**：`_apply_tag_hN`/justify/indent 取段落 `CtTextRange` 后再 `apply_tag`（`ct_actions_format.cc:237-243,301-334,194-220`）。
- `small/sup/sub`、粗/斜/下划线/删除线/等宽/颜色/链接作用于**选区**。
- core 模型把 `scale`/`indent` 存于 `SpanStyle`；段落级动作在 B 阶段由桥层把段落范围展开到选区后落 span（`[T5.1-ALIGN]`）。

## 3. 选区与状态判定（冻结口径）

### 3.1 空选区（光标处）

1. 非链接类操作：先尝试 `apply_tag_try_automatic_bounds`（取光标所在词/自动边界）；自动边界为空 → 弹「未选中文本」警告，**不改动文档**（`ct_actions_format.cc:349-355`）。
2. 链接操作：先 `link_check_around_cursor` 查光标周围是否已有链接；无选区且无既有链接时，弹链接名输入框，空名则取消（`:357-368`）。
3. 自动边界展开后恢复光标位置（`restore_cursor_offset`，`:351,516-518`），不保留自动产生的选区。

### 3.2 可切换属性（toggle 判定）

可切换集合（`ct_actions_format.cc:429-434`）：`weight`、`style`、`underline`、`strikethrough`、`family`、`scale`。

- 判定：遍历选区内非换行字符（跳过 `\n`/`\r`，`:442-444`），**若全部字符已带该标签** → `toggle_off = true`（清除该属性）；否则应用目标值（`:435-461`）。
- 混合选区（部分有、部分无）→ 按「应用目标值」处理，不做反选。
- 计数字符为 0（空选区且无自动边界）时不切换。

### 3.3 覆盖型属性（先清旧再落新）

`foreground`/`background`/`indent`/`scale`/`justification`/`link`：先按属性前缀移除选区内同属性旧标签，再落新值（`:468-501`）。
- 颜色选择器返回 `REMOVE_COLOR`（上游记为 `"-"`）→ 清空该颜色属性（`:417-419,504-508`）。
- 同一属性新值覆盖旧值；不同属性互不影响。

### 3.4 既有标签清理前缀对照

| 属性 | 上游前缀（`ct_const.h`） |
| --- | --- |
| weight / style / underline / strikethrough / family | `weight_` / `style_` / `underline_` / `strikethrough_` / `family_` |
| foreground / background / scale / indent / justification / link | `foreground_` / `background_` / `scale_` / `indent_` / `justification_` / `link_` |

### 3.5 只读门禁

- 各入口先经 `_is_curr_node_not_read_only_or_error()`（如 `:154,161,168…`）；只读节点拒绝写入，导航/选择/复制不受影响。
- 语法高亮（非 `custom-colors`）节点拒绝格式动作（`apply_tag` 入口 `:342`）；该口径与 T5.6 代码框边界对齐。

## 4. 逐项操作冻结口径

### 4.1 粗体（F1）

- 选区全粗 → 取消粗体（`weight = None`）；否则 `weight = Some(Heavy)`。
- 仅识别 `heavy`；其他权重值不产生粗体切换。

### 4.2 斜体（F2）

- 选区全斜 → `italic = false`；否则 `true`。

### 4.3 下划线（F3）

- 仅 `single`；选区全有 → 清除；否则 `underline = true`。上游 double 不被 IR 承载（KD-RO-05），v1 不提供双下划线入口。

### 4.4 删除线（F4）

- 选区全有 → `strikethrough = false`；否则 `true`。

### 4.5 前景 / 背景色（F5/F6）

- 弹取色器（`colours_user` 调色板，`config-keys.md` §3.1）；确认后落原始色串；`REMOVE_COLOR` → 清空。
- 非法/空色串不落 `SpanStyle`（对齐 `readonly-render.md` §3.2：解析失败 → `None` 继承，不 panic）。
- 颜色串不规范化截断；12 位色原样保留（`core-model.md:190`）。

### 4.6 缩放（F7）

- `small`/`sup`/`sub`：选区级；`h1..h6`：段落级（§2.2）。
- 切换语义：`scale` 属可切换集合；全段/选区已带该级别 → 清除 `scale = None`，否则落目标级别。
- 互斥：同一段落/选区只保留一个 `scale` 值；落新级别前清除旧 `scale` 标签（`:489-491`）。
- `sup`/`sub` 经 gpui-rich `baseline_shift` 映射；`small` 映射缩小字号；`h1..h6` 映射命名标题样式（`readonly-render.md` §3.1；内置字号为 gpui-rich 默认，上游 Pango 配置字号差异登记 KD-RO-10）。

### 4.7 等宽（F8）

- 选区全等宽 → `family = None`；否则 `Some(Monospace)`。

### 4.8 链接格式（F9）

- 选区有文本：弹链接对话框；经 `LinkTarget::parse` 校验，`to_raw()` 回写 `SpanStyle.link`（`richtext-markup.md` §7）。
- 无选区：光标周围已有链接则进入编辑；无链接则插入链接名文本后对新选区建链（`ct_actions_format.cc:357-368`）。
- 链接类型：`Webs/Node/File/Fold/Unknown`；`Unknown` 保留原始串，可点击但分发按未知处理（`readonly-render.md` §4.5）。
- 清除链接：清除型操作仅移除 `link_` 前缀标签（见 §5.6）。

### 4.9 最近标签复用（`apply_tags_latest`）

- 上游在每次格式动作后保存光标处标签为 `latestTagProp/latestTagVal`（`:31-66`，配置键 `latest_tag_prop/latest_tag_val`，`config-keys.md:262-263`）；「重复上次格式」先清格式再按保存列表逐项应用（`:74-90`）。
- v1 该能力为 OBS-03：复用缓存与配置持久化随 B 阶段评估；基础单项动作不依赖该链路。

## 5. 事务分组与状态联动

### 5.1 事务粒度（对接 T5.2）

- 每次显式格式动作 = 一个 `Atomic` undo 步，动作前 `break_coalescing()`；不与相邻打字合并（`editor-transactions.md` §5.1「显式格式动作」行）。
- 连续触发两次不同格式动作（如先加粗再变色）各占一步（矩阵 T5.2-5 口径）。
- 格式动作完成后置脏 `nbuf`；程序化批量格式（如 HTML 粘贴落树）走非记录槽，归 T5.9/T5.2。

### 5.2 光标处状态查询（菜单/工具栏联动）

- 需提供「光标处/选区是否全带某属性」查询，供命令启用态与按钮高亮；混合状态的判定口径与 §3.2 一致（全有/全无/混合）。
- 该查询只读文档，不产生事务、不改文档。

### 5.3 清除格式（`_remove_text_formatting` 口径）

- 清除选区（含自动边界）内除链接外的全部字符格式标签；`dismiss_link=true` 时仅清链接（`ct_actions_format.cc:116-130`）。
- 清除范围覆盖：weight/foreground/background/style/underline/strikethrough/indent/scale/invisible/justification/family；链接单独处理。
- 清除后 `nbuf` 置脏；锚定图片锚点在清除时的处理口径对齐上游 `:135-146`（标题锚点不随格式清除删除）。

## 6. gpui-rich 能力边界与降级

| 能力 | gpui-rich 现状（`gpui-rich-render.md` §2） | v1 口径 |
| --- | --- | --- |
| 粗/斜/删除线/前景/背景/等宽/链接 | `InlineStyle.weight/italic/strikethrough/color/background/font_family/link` | 直接映射 |
| 下划线 | `UnderlineKind`（仅 solid 对应 single） | 双下划线不提供（KD-RO-05） |
| 上标/下标 | `baseline_shift: Sup/Sub`（自动 0.68× 缩放偏移） | 直接映射 |
| 标题层级 | `BlockStyle.named_style = StyleId::heading(n)` | 字号取内置值；上游 Pango 配置字号差异 OBS-02 |
| 小号 | `font_size_pt` 缩小（建议 0.83×，[R] 可调） | 降级可接受，比值 B 阶段走查回填 |
| `invisible` | 无对应标志位 | v1 不提供编辑入口；渲染口径沿用 KD-RO-04 |
| 12 位色 / 原色串 | 解析为 `RgbaColor`；非法 → `None` | 原始串仍存 IR，不丢精度 |

## 7. 公开 API 草案（`crates/ct-editor/src/char_format*.rs`）

> 签名为 A 阶段假设，待 T5.1 桥合入后 B 对齐（`[T5.1-ALIGN]`）；命名/模块可在不改变语义前提下调整。

```text
// 纯函数/适配层：作用于 core NodeContent 的选区（scalar 偏移），不直接依赖 GPUI 类型
pub enum CharFormatOp {
    ToggleWeight,
    ToggleItalic,
    ToggleUnderline,
    ToggleStrikethrough,
    Foreground(Option<String>),   // None = 清空
    Background(Option<String>),
    Scale(Option<TextScale>),    // None = 清除
    ToggleMonospace,
    Link(Option<String>),         // None = 清除链接
    ClearFormatting { dismiss_link: bool },
}

pub enum FormatState { On, Off, Mixed }

pub trait CharFormatEditor {
    /// 对选区 [start, end) 应用格式动作；返回是否产生实际变更（空变更不入栈）。
    fn apply_format(&mut self, range: DocRange, op: CharFormatOp) -> Result<bool, FormatError>;
    /// 查询选区/光标处某属性状态（§3.2 口径），供命令启用态/按钮高亮。
    fn format_state(&self, range: DocRange, prop: FormatProp) -> FormatState;
}

pub enum FormatProp { Weight, Italic, Underline, Strikethrough, Foreground, Background, Scale, Family, Link }
```

- 模块建议：`crates/ct-editor/src/char_format.rs`（纯函数：选区 span 切分、属性合并/清除、canonical 回放辅助）；`char_format_pane.rs`（GPUI 接线：命令分派、取色/链接对话框回调、菜单状态查询）。
- span 切分：跨属性边界处按上游 tag 语义拆 span；相邻同一样式 span 的合并规则归 ct-format 规范化，编辑侧不改变 `plain_text()` 与 `char_offset` 语义。
- 约束：不 `panic!`/`unwrap`/`expect`（单测除外）；`#![forbid(unsafe_code)]`；gpui 类型不回渗 core。

## 8. 测试用例矩阵（canonical dump 回放）

> 验收口径：在合成文档上逐项回放操作，IR 经 `ct-testkit` canonical dump 投影后与 oracle 回放向量一致（`canonical-dump.md` §2；`acceptance.md` L3）。

| # | 场景 | 前置 | 步骤 | 期望（canonical dump） |
| --- | --- | --- | --- | --- |
| F-01 | 加粗切换 | 纯文本选区 | 加粗 → 再加粗 | 首步 `weight=Heavy`；二步回 `None`；dump 与 oracle 一致 |
| F-02 | 斜体切换 | 选区 | 斜体 → 撤销一步 | `italic` 往返一致 |
| F-03 | 下划线切换 | 选区 | 下划线 | `underline=true`；无双下划线路径 |
| F-04 | 删除线切换 | 选区 | 删除线 | `strikethrough=true` |
| F-05 | 前景色落值/清除 | 选区 | 取色确认 → REMOVE_COLOR | `foreground` 原色串落值；清除后 `None` |
| F-06 | 背景色落值/清除 | 同上 | 同上 | `background` 同上口径 |
| F-07 | 混合选区不反选 | 选区含已有粗体段与普通段 | 加粗 | 普通段落粗体；已有段保持；不出现全选反选 |
| F-08 | 全有判定 | 选区全粗 | 加粗 | 切换为 `None`（§3.2） |
| F-09 | 空选区无自动边界 | 光标处孤立词失败 | 触发加粗 | 文档不变，无事务入栈 |
| F-10 | 缩放级别互斥 | 选区 `h2` | 落 `sup` | 旧 `scale=h2` 清除，仅留 `sup` |
| F-11 | 标题级别段落级 | 整段 | 落 `h1` | 段落范围全 span `scale=h1`；段落外不受影响 |
| F-12 | 等宽切换 | 选区 | 等宽 → 再切 | `family=Monospace`/`None` 往返 |
| F-13 | 链接落值 | 选区文本 | 链接对话框确认 | `link` 原始串落值；`LinkTarget::parse` 四类 + Unknown 各一 |
| F-14 | 清除链接 | 链接选区 | `ClearFormatting{dismiss_link:true}` | 仅链接清除，其他格式保留 |
| F-15 | 清除全部格式 | 多属性选区 | `ClearFormatting{dismiss_link:false}` | 除链接外属性全清；文本不变 |
| F-16 | 只读节点拒绝 | 只读节点选区 | 任一格式动作 | 返回 `ReadOnly`，文档与栈不变 |
| F-17 | 颜色串保真 | 12 位色样例 | 落前景色 | dump 中原色串保留，不截断/不规范化 |
| F-18 | 动作原子性 | 干净态 | 加粗后继续打字 | 格式单独一步；undo 先撤格式再撤打字（对接 T5.2-4） |
| F-19 | 空变更去重 | 选区已全粗 | 触发加粗 | 产生清除变更；等价空事务不入栈（T5.2-11 口径） |
| F-20 | 最近标签复用（若开放） | 会话内已做一次格式 | `apply_tags_latest` | 先清后按保存列表逐项落值（OBS-03） |

## 9. 与上游/存储的一致性

- 回放基准：oracle 同 fixture 经相同动作后的 buffer XML → canonical dump；文本拼接（`plain_text()`）不变，仅 span 属性变化。
- 属性顺序：IR 序列化按 `TAG_PROPERTIES` 固定顺序（`richtext-markup.md` §6.3）；解析对顺序不敏感。
- 链接真值唯一来源为 `SpanStyle.link`；`AnchoredObject::Link` 仅 transient（`core-model.md` §4.2）。

## 10. 对 T5.1 bridge / T5.2 的假设

1. **假设 A1**：bridge 提供选区（scalar 偏移）到 gpui-rich 模型 span 的读写回写入口；格式动作经桥层落 core 内容快照。`[T5.1-ALIGN]`
2. **假设 A2**：core 当前无字符级写 API（`editor-transactions.md` §4.1）；格式变更先在视图模型完成，桥层回写；T5.4 不直接改 core 结构。
3. **假设 A3**：段落级动作（h1..h6/justify/indent）的段落范围解析复用 T5.5/T5.3 段落迭代器。
4. **假设 A4**：动作事务包裹、`break_coalescing`、脏标记 `nbuf` 由 T5.2 txn 模块执行；T5.4 只提交动作意图与变更结果。
5. **B 对齐项**：bridge 合入后核对 span 切分/合并与 core 规范化规则一致；核对取色/链接对话框回调签名；核对只读/语法高亮门禁位来源。

## 11. 验收命令（B 阶段，预期 exit 0）

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
cargo test -p ct-editor char_format --offline --locked
cargo test -p ct-editor --offline --locked
cargo test --workspace --offline --locked
bash scripts/check.sh
# 回放对照：ct-testkit replay 向量（L3）
cargo run -p ct-testkit -- replay --all
```

- 判据：F-01..F-20 通过；回放 dump 与 oracle 一致；只读拒绝路径覆盖；无 unsafe、无 panic/unwrap/expect（单测除外）；gpui 类型未回渗 core；未越写域。

## 12. OBS / 待 A0 决策项

| 编号 | 事项 | 现状 |
| --- | --- | --- |
| OBS-01 | 双下划线/其他 `UnderlineKind` 取值 | gpui-rich 仅 solid；上游 double 不被 IR 承载，v1 不开放 |
| OBS-02 | 标题字号与上游 Pango 配置字号差异 | gpui-rich 内置标题样式为准；走查截图比对后回填（KD-RO-10） |
| OBS-03 | 最近标签复用（`latest_tag_prop/val`）与配置持久化 | v1 评估是否纳入 M5；不纳入则登记降级后续波次 |
| OBS-04 | `invisible` 属性编辑入口 | gpui-rich 无标志位；v1 只读保留，编辑入口待能力确认 |
| OBS-05 | 段落级 h1..h6/justify/indent 与 T5.5 接口边界 | 桥层段落迭代器签名待 T5.1/T5.5 定稿后对齐 |

## 13. B 阶段回填（2026-12-27，分支 `agent/T5.4-impl`，基线 `1d66c12f`）

> 本节为 B 实现落地后的对齐记录；§2–§5、§7 冻结语义未改。实现落点：
> `crates/ct-editor/src/char_format.rs`（纯函数服务层）、
> `crates/ct-editor/tests/char_format_edit.rs`（F-01..F-20 + 容错用例）。

### 13.1 落地范围与边界（与 §1.2 一致）

- B 阶段只交付 **core 上的纯函数服务层**：`CharFormatService` 直接变异
  `&mut NodeContent`，不构造 gpui-rich `Document`、不持有事务栈、不接线命令/对话框。
- GPUI 视图接线（命令分派、取色/链接对话框回调、菜单启用态/按钮高亮的视图层绑定、
  空选区自动取词边界展开）随 T5.3 选区层 / pane 层落地；本任务以 trait 边界隔离。
- 段落级 h1..h6 的段落范围展开、justify/indent/列表归 T5.5（OBS-05 不变）。

### 13.2 实际公开 API（§7 草案对齐结果）

```text
pub struct DocRange { pub start: usize, pub end: usize }
pub enum CharFormatOp {
    ToggleWeight, ToggleItalic, ToggleUnderline, ToggleStrikethrough,
    Foreground(Option<String>), Background(Option<String>),
    Scale(Option<TextScale>), ToggleMonospace, Link(Option<String>),
    ClearFormatting { dismiss_link: bool },
}
pub enum FormatState { On, Off, Mixed }
pub enum FormatProp { Weight, Italic, Underline, Strikethrough, Foreground,
    Background, Scale, Family, Link }
pub enum CharFormatError { ReadOnly, Highlighted, InvalidRange }

pub trait CharFormatEditor {
    fn apply_format(&mut self, content: &mut NodeContent, range: DocRange,
        op: CharFormatOp) -> Result<bool, CharFormatError>;
    fn format_state(&self, content: &NodeContent, range: DocRange,
        prop: FormatProp) -> FormatState;
}
```

与 §7 草案的差异（不改冻结语义）：

1. `apply_format`/`format_state` 显式传入 `&mut NodeContent` / `&NodeContent`
   （草案省略了 content 形参）；服务层不持有视图模型，偏移口径保持 scalar。
2. 错误类型命名 `CharFormatError`（草案 `FormatError`），语义不变。
3. `char_format_pane.rs` 未在本阶段创建；视图接线归 T5.3/pane。

### 13.3 T5.1 / T5.2 对齐核对（spec §10 假设 A1–A4）

| 假设 | B 阶段核对结果 |
| --- | --- |
| A1 桥层提供选区到 core 内容的回写入口 | **对齐假设保留**：服务层直接吃 scalar `DocRange` + `NodeContent`；桥层/pane 把视图选区换算为 scalar 偏移后调用。T5.1 bridge 未做字符级格式回写（其职责为 core↔rich 模型映射），不构成阻塞。 |
| A2 格式变更先在视图模型完成，桥层回写；T5.4 不直接改 core 结构 | **已落实**：服务层只变异既有 `NodeContent` 的 `Block/TextSpan`，未新增 core 类型/字段；core/format 零改动。 |
| A3 段落级动作复用 T5.5/T5.3 段落迭代器 | **保留**：服务层按 scalar 选区落 span；h1..h6 的整段范围展开待 T5.3/T5.5 提供段落迭代器（OBS-05）。 |
| A4 事务包裹、`break_coalescing`、脏标记由 T5.2 执行 | **已落实对接点**：服务层仅返回 `Ok(true/false)` 表示是否产生实际变更；`Ok(false)` 即等价空变更，调用方（T5.2/action 层）不得入栈。每次显式格式动作一个 `Atomic` 步、动作前 `break_coalescing()` 归 T5.2 `TxnController`，本模块不直连 txn。 |

### 13.4 语义落地核对

- **toggle 集合**（§3.2）：weight/italic/underline/strikethrough/family/scale；
  遍历选区内非 `\n`/`\r` 字符，全带目标值 → 清除，否则落目标值；混合选区不反选；
  计数 0 不切换。scale 的 toggle-off 按「同级别全带」判定，而非「任意 scale 全带」。
- **覆盖型**（§3.3）：foreground/background/scale/link 直接替换同属性旧值；
  颜色 `None` / 空 / 全空白 → `None` 继承；非法色串不落 `SpanStyle`，不 panic。
- **颜色/链接保真**（§2.1）：前景/背景色存原始串，不规范化、不截断；12 位色原样保留。
  链接经 `LinkTarget::parse` → `to_raw()` 回写；`Unknown` 保留原串；空串 → `None`。
- **清除格式**（§5.3）：`dismiss_link=true` 仅清 `link`；`false` 清
  weight/foreground/background/italic/underline/strikethrough/indent/scale/invisible/family，
  保留 link 与块级 justification；文本不变。
- **门禁**（§3.5）：`ReadOnly` / `Highlighted` 拒绝写入并返回对应错误；`format_state`
  查询为只读，不受门禁影响。
- **空选区**（§3.1）：纯函数层 collapsed caret 返回 `Ok(false)`，不产生变更/事务；
  自动取词边界展开归 T5.3/pane。
- **span 合并**（§5.5）：同块内相邻同 `SpanStyle` span 合并；跨块不合并；
  `plain_text()` 与字符偏移语义不变。

### 13.5 OBS 状态（B 阶段复核）

| 编号 | B 阶段状态 |
| --- | --- |
| OBS-01 | 不变：v1 仅 solid 下划线；gpui-rich 无 double 取值，不开放入口（KD-RO-05）。 |
| OBS-02 | 不变：标题字号取 gpui-rich 内置值；与上游 Pango 配置字号差异待截图走查（KD-RO-10）。 |
| OBS-03 | **未实现**：`latest_tag_prop/val` 复用缓存与配置持久化不在 v1；服务层无最近标签 API，F-20 用例仅登记降级状态。 |
| OBS-04 | 不变：`invisible` 无 gpui-rich 标志位，v1 只读保留，无编辑入口（KD-RO-04）。 |
| OBS-05 | 保留：段落级 h1..h6/justify/indent 边界待 T5.3/T5.5 段落迭代器定稿。 |
| D-T5.4-01 | T5.1 bridge 已在基线 `1d66c12f` 落地；§10 A1–A4 核对结果见 13.3，无新增阻塞项。 |
