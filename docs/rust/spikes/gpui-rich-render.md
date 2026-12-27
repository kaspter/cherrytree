# Spike：gpui-rich 0.1.0-pre.3 只读渲染 API 取证（T4.3）

> 用途：记录 T4.3 规格引用的 gpui-rich 0.1.0-pre.3 公开 API 实测证据（读 registry 源码，未做冷编译；共享 `target=/home/user/Doubao/chats/38461984709403650/cherrytree/spikes/gpui_linux/target`）。配套规格 `docs/rust/spec/readonly-render.md`。
> 版本基线：`gpui-rich 0.1.0-pre.3`（`default-features=false, features=["gpui"]`），`gpui-kit 0.10.0`（传递 `gpui-pre 0.3.12`），见 `gpui-linux.md` §2/§6。
> 取证路径：`/home/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-rich-0.1.0-pre.3/src/`。本文件只记 API 结论与源码位置；截图/二进制不入库。

## 1. 视图装配

| 能力 | API（源码位置） | 备注 |
| --- | --- | --- |
| 文档模型 | `model::Document`；`add_paragraph(content, style) -> BlockId`（`model/block.rs:1192`）、`add_heading`、`add_code_block(language, content)`（`:1226`）、`add_leaf_block::<S>`、`add_text_block::<S>`、`add_container_block::<S>`、`add_grid_block::<S>(data, table)`（`:1301`）、`push_block(BlockNode) -> BlockId`（`:1149`） | 表格无独立便捷方法，见 §4 |
| 视图构造 | `gpui::RichDocumentView::new(document, cx)` / `new_with_config(document, ViewConfig, cx)`（`gpui/view.rs:420,425`） | — |
| 节点切换 | `RichDocumentView::replace_document(document, cx)`（`gpui/view.rs:874`） | 切换节点重建文档后调用 |
| 配置 | `ViewConfig { policy, theme, style_override, chrome_metrics, completion, completion_renderer, emit_hover_events, open_external_links }`（`gpui/view.rs:107-118`）；builder `with_policy/with_theme/with_style_override/with_open_external_links`；运行期 `configure(ViewConfigPatch)`（`:522`） | — |
| 宿主包装 | `RichEditor::new(&Entity<RichDocumentView>)`；`focus_ring(bool)`、`disabled(bool)`（`gpui/view.rs:2086+`，`Disableable`/`FocusableExt`） | 只读视图关焦点环 |
| 主题 | `ThemeSource::FollowApp | Explicit(Box<RichTheme>)`（`gpui/view.rs:96-100`）；`active_theme(cx)` | 跟随 T4.1 应用主题 |
| 资产 | `set_asset_provider`、`invalidate_asset`、`asset_state`、`clear_asset_cache`（`gpui/view.rs:600-630`） | PNG 数据 URI 由资产管线解码 |

## 2. 内联样式（`model/style.rs`）

`InlineStyle` 字段（`:80-92`）：`font_family: Option<SharedStr>`、`font_size_pt: Option<f32>`、`weight: Option<FontWeight>`、`italic: Option<bool>`、`underline: Option<UnderlineKind>`、`strikethrough: Option<bool>`、`baseline_shift: Option<BaselineShift>`、`color/background: Option<RgbaColor>`、`inline_code: Option<bool>`、`link: Option<LinkTarget>`、`comment_ids: Vec<CommentId>`。

- `UnderlineKind`（`:56`）、`BaselineShift`（`:63`，Superscript/Subscript，自动缩放 0.68× 并偏移）。
- `LinkTarget { href: String, title: Option<String> }`（`:77-79`）；`InlineStyle::with_link(href)`（`:167`）。
- 便捷构造：`InlineStyle::bold()` / `italic()`（`:101,108`）；`merge` 语义：`Some` 覆盖 `None`。
- 块样式 `BlockStyle`（`:581+`）：`named_style: Option<StyleId>`、`align: TextAlign`、`direction`、`indent_start_pt/indent_end_pt/first_line_indent_pt`、`line_height`、`space_before_pt/space_after_pt`、`tab_stops`；`BlockStyle::named(StyleId)`（`:642`）；`StyleId::heading(n)`（`:466`）。
- `TextAlign`：`Left/Center/Right/Justify`；`StyleId`：`NORMAL/TITLE/SUBTITLE/HEADING_1..6/CODE_BLOCK`。

## 3. 内联内容与对象（`model/inline.rs`）

- `InlineContent::empty()/plain(text)`（`:284,295`）；`push_text(&str, InlineStyle)`（`:309`）；`push_object(InlineObject, InlineStyle) -> InlineObjectId`（`:334`）。
- `InlineObject::Image { asset_id: ImageAssetId, alt, width_pt, height_pt, valign: InlineVAlign }`；`ImageAssetId::new(&str) -> Result<...>`（`:57`）：`data:` 前缀走内嵌 data URI，否则走 Linked 路径。
- 自定义内联对象：`InlineObject::custom::<S>(data)`（`:190`）+ `InlineSpec { KIND, Data }`（`:132`）+ 视图 `register_inline_renderer`（`gpui/view.rs:1127`）。

## 4. 表格（`model/block.rs`）

- `TableBlock { columns: Vec<ColumnSpec>, column_kinds, rows: Vec<TableRow>, border_style: TableBorderStyle }`（`:395`）；`ColumnSpec::FixedPt(f32)/Ratio(f32)/Auto`；`TableBorderStyle { width_pt, color }`（默认 0.75pt / `#d0d7de`）。
- `TableRow { is_header, cells: Vec<TableCell> }`；`TableCell { id, colspan, rowspan, background, padding_pt, valign: CellVAlign, blocks: Vec<BlockNode> }`。
- 内置表构造：`BlockKind::table(TableBlock)`（`:715`，`kind = block_kinds::TABLE`）→ `BlockNode::new(id, BlockKind::table(table), BlockStyle::default())` → `Document::push_block` 入树；无 `BlockNode::table` 便捷构造器。`is_builtin_table()`（`:977`）。
- 内置表格渲染在 `gpui/element.rs` + `gpui/element/paint.rs`：画边框、单元格背景、表头背景；border 取 `TableBorderStyle`。

## 5. 代码块（`model/block.rs` / `layout/block.rs`）

- `CodeBlockData { language: Option<String> }`（`:276`）；`Document::add_code_block(language, content)`（`:1226`）。
- 行号槽：`code_line_number_gutter_pt` chrome metric > 0 时，布局为每个换行生成 `line_numbers`（`layout/block.rs:680-696`），绘制见 `gpui/element/paint.rs:624-670`；即 `show_line_numbers` 映射为槽宽开关。
- 语言标签/复制按钮：视图按策略 `can_format_blocks()`/`can_copy_code()` 渲染（`gpui/element.rs:392-395`）。

## 6. 交互策略（`model/command.rs`）

- `InteractionPolicy::viewer() / editable() / static_preview()`；`ReadingFeatures { enabled, selection, links, heading_collapse, selection_copy, code_copy, smart_chips, read_only_caret }`；`EditingFeatures { enabled, ... }`（`enabled=false` 遮蔽下属所有开关）。
- viewer() 口径：选择/链接/标题折叠/选择复制/代码复制开，`read_only_caret=false`（无插入光标），编辑入口全闭。

## 7. 事件（`gpui/view.rs`）

`RichDocumentEvent` 覆盖：链接激活、选择变化、悬停变化、上下文菜单请求、视口变化、命令执行等；链接事件携带 `href`，由 host 层重新解析为 `LinkTarget` 分发。`open_external_links` 控制视图是否直接打开外部链接（v1 置 false，host 统一分发）。

## 8. 未在 0.1.0-pre.3 验证 / 缺口

- 自定义 leaf/grid 渲染器注册链路（`BlockRenderer`/`register_block_renderer`）签名已见（`gpui/view.rs:1113`），B 阶段未使用：v1 占位全部走内置 `SmartChip`（锚点/破损图片）或普通段落（LaTeX/嵌文件标签），未注册自定义块/内联渲染器。
- 资产管线返回图片原生尺寸的路径未确认；v1 经 `png` crate 读 IHDR 取值（规格 §4.4.1）。
- B 阶段已在共享 `target` 冷编译通过（`cargo test -p ct-editor`）；API 结论与 registry 源码一致，未见签名漂移。
