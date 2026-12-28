# T5.7 表格编辑规格（M5 波次，A 阶段冻结稿 v1.0）

> 用途：冻结 T5.7「表格编辑」在 `crates/ct-editor` 的行为口径、数据模型、公开 API 草案与测试矩阵；上游行为以 `out/oracle-src/src/ct/` 源码为准，引用处注明文件与行号。
> 阶段边界：本文件是 **A 阶段规格**；T5.1 文档桥尚未合入，所有跨越 bridge 的接口均为假设（§13），B 阶段落地后回填。本任务不改产品代码、不改 core/storage/format/testkit，不新增三方依赖。
> 上游取证基线：`ec110a8d`（`reimpl` 最新）对应的 oracle 快照；本规格不逐行翻译上游 C++，只冻结行为等价口径。

## 1. 范围与依赖边界

### 1.1 本任务覆盖

- 已有表格的网格模型解析与写回：单元格文本读写、行/列增删与移动、列宽调整、单元格内文本选择与复制/剪切/粘贴（经剪贴板层）、Tab/Shift+Tab 等格内导航。
- 重表（heavy `Gtk::Grid` + 每格 `CtTextView`）与轻表（light `Gtk::TreeView` + `ListStore` + `Entry`）在编辑行为上的差异映射。
- 网格序列化片段的生成与解析（`Table.text` 完整 `<table>` XML 片段，见 §10）。

### 1.2 本任务不覆盖（归属其他任务，禁止夹带）

| 能力 | 归属 | 说明 |
| --- | --- | --- |
| 编辑事务、撤销/重做粒度 | T5.2 | 每次表格结构/单元格修改作为一次 user action 分组；T5.7 只产出变更请求，不实现栈 |
| 剪贴板格式（HTML/RTF/图片/文件）与拖拽 | T5.9 | 行/列与单元格文本的剪贴板交接走 T5.9 接口；T5.7 不实现序列化格式 |
| 文本输入/选区/IME 原语 | T5.3 | 单元格内光标移动、选区、输入法复用 T5.3 文本层 |
| 字符格式套用（粗/斜/链接等）进格内富文本 | T5.4 | 见 §9.3：v1 格内仅纯文本往返 |
| 表格插入对话框（初始行列数/轻重选择） | T5.8 / 首选项接入 | 新增表格的 UI 与默认值取自配置 `table_rows/table_columns/table_col_width/table_cells_go_light`（`ct_config.h:207-210`） |
| 拼写检查 | T5.10 | 与本任务无关 |

### 1.3 上游取证清单

- [S] `ct_table.h`：`CtTableCommon` / `CtTableLight` / `CtTableHeavy` 公共接口（行 31-267）。
- [S] `ct_table.cc`：公共基类、键处理 `on_cell_key_press_event`（行 109-224）、heavy 构造（行 323-371）、heavy 序列化 `_populate_xml_rows_cells`（行 430-447）。
- [S] `ct_table_light.cc`：light 编辑回调（行 135-170、173-181）、序列化（行 200-225）、行增删（行 232-300）、Alt/Ctrl+Enter 插换行（行 340-350）。
- [S] `ct_column_edit.h/.cc`：矩形列选（column mode）状态机 `Off/Selection/PrEdit/Edit`（`ct_column_edit.h:32`），与表格「列宽」无关，见 §8.2。
- [S] `ct_storage_xml.cc:610-665`（网格解析）、`ct_storage_xml.cc:834-867`（`table_to_xml` 写出）。
- [S] `ct_parser.cc:219-225`：新建表格轻重判定；`ct_actions_others.cc:786-930`：行/列增删移动与剪贴板动作。
- [S] `ct_config.h:207-210`、`ct_config.cc:383-386,735-738`：表格相关配置键。
- [T] core 模型：`crates/ct-core/src/anchor.rs:118-132` `Table { char_offset, justification, text, col_min, col_max }`；`AnchoredObject::{TableHeavy, TableLight}` 由变体承载轻重。
- [T] 现有只读渲染：`crates/ct-editor/src/render/table_grid.rs`、`render/model.rs:196-202`；gpui-rich `TableBlock` 能力见 `docs/rust/spikes/gpui-rich-render.md` §4。

## 2. 重表 / 轻表选择规则与行为差异

### 2.1 新建时的轻重判定（上游口径）

- 判定公式（`ct_parser.cc:221`）：

  ```text
  is_light = (rows > 0) and (rows * cols > table_cells_go_light)
  ```

  默认 `table_cells_go_light = 25`（`ct_const.h:283` `ADVISED_TABLE_LIGHT_HEAVY`，配置键 `table_cells_go_light`）。
  即：**单元格总数 > 25 → 轻表；≤ 25 → 重表**。该阈值是建议值，用户可在表格属性对话框改轻重（`ct_actions_others.cc:957-968`）。
- 持久化时轻重由 `<table is_light="1">` 属性承载（`ct_storage_xml.cc:648-632`、`848-850`）；core 层由 `AnchoredObject` 变体区分，不写入 `Table` 结构体内（`core-model.md` §5.2）。

### 2.2 行为差异对照

| 维度 | Heavy（重表） | Light（轻表） | 上游证据 |
| --- | --- | --- | --- |
| 底层控件 | `Gtk::Grid`，每格一个独立 `CtTextView`（多行富文本缓冲） | `Gtk::TreeView` + `ListStore`，激活格为临时 `Gtk::Entry`（单行纯文本） | `ct_table.h:207-267`、`:136-205` |
| 单元格文本模型 | 每格独立文本缓冲；`write_strings_matrix` 取 `get_text_content()` | 每格一个 `Glib::ustring`，存于 ListStore 行 | `ct_table.cc:382-392`、`ct_table_light.cc:183-198` |
| 跨格方向键导航 | 生效（行首/末行、偏移 0/末偏移才跨格） | **不生效**（Entry 单行内移动） | `ct_table.cc:156-200` |
| Alt/Ctrl+Enter | 基类透传，由 TextView 正常插入换行 | 在当前 Entry 内于光标处插入换行符 | `ct_table.cc:115`、`ct_table_light.cc:340-350` |
| 退出格编辑 | `exit_cell_edit()` 为空操作（heavy 格常驻编辑态） | `exit_cell_edit()` 提交/销毁临时 Entry | `ct_table.h:246`、`ct_table_light.cc:173-181` |
| 表头样式 | 首行（row 0）加 `ct-table-header-cell` 样式、禁换行 | 首行同为表头，视觉强调弱于 heavy | `ct_table.cc:398-403`、`_apply_remove_header_style` |
| 列宽来源 | `_colWidths`，0 表示用默认宽；构造时按最大列数补 0 | 同左 | `ct_table.cc:334-348`、`ct_table_light.cc` `_reset` |

### 2.3 空表/容错构造

- 构造时按最大列数补齐短行：缺格补空文本单元（heavy 补空 `CtTextCell`，`ct_table.cc:340-342`）。
- `_colWidths` 不足补 0（0 = 默认宽）；`get_col_width(col)` 返回 `_colWidths.at(col) != 0 ? 该值 : _colWidthDefault`（`ct_table.h:49-52`）。
- 上游不允许 0 行表：`row_delete` 在仅 1 行时拒绝（`ct_table_light.cc:263-265`）；删除表头行后，下一行使之成为新表头（`ct_table_light.cc:289-299`）。

## 3. 网格数据模型（editor 层）

### 3.1 core 现状（不得改）

- `Table.text` 原样保存完整 `<table ...>...</table>` XML 片段（含 `col_widths`、`is_light`、`<row><cell>`），保证无损往返；结构化单元格解析不属于 core（`anchor.rs:123-127` 注释）。
- `col_min` / `col_max` 来自 `grid` 表；上游写出时二者都写默认宽（`ct_storage_xml.cc:845-846`，上游留 todo），v1 保持同一口径。

### 3.2 editor 解析层（建议纯函数，无显示环境可单测）

建议在 `crates/ct-editor/src/table_edit*.rs` 内提供：

```text
TableGrid
  rows:        Vec<Vec<String>>   // rows[0] 为表头；行列齐平（短行补 ""）
  col_widths:  Vec<i32>          // 与列数等长；0 = 默认宽
  col_min:     i32
  col_max:     i32
  is_light:    bool              // 由 AnchoredObject 变体传入，不存回片段属性以外
  col_default: i32               // 默认列宽（配置 table_col_width，默认 60）
```

- 解析：`Table.text` XML → `TableGrid`；解析失败返回空网格 + 错误态，不 panic（对齐只读渲染 `table_grid.rs` 容错口径）。
- 序列化：`TableGrid` → 完整 `<table>` 片段（§10）；写回 core 只替换 `Table.text`，`char_offset`/`justification`/`col_min`/`col_max` 由 bridge 层按 T5.1 约定更新。
- 行/列索引换算：`row = index / cols`，`col = index % cols`（上游 `get_row_idx_col_idx`，`ct_table.h:84`）。

### 3.3 不变量

1. 任意时刻 `rows[r]` 长度 == 列数；缺格补 `""`。
2. `col_widths.len() == 列数`；元素 0 表示默认宽，其余为像素宽。
3. `rows[0]` 永远是表头；删除/移动行后维持该约定。
4. 单元格内容为纯文本（UTF-8）；格内不保存富文本样式（§9.3）。

## 4. 单元格进入 / 编辑 / 退出

### 4.1 Light（Entry 模式）

- 激活（双击/回车/点击进入编辑态）触发 `_on_cell_renderer_editing_started`：
  - 按当前节点只读位 `set_editable(not node_read_only)`（`ct_table_light.cc:153-156`）；只读节点格内不可编辑。
  - 记录 `_currentRow/_currentColumn`（`ct_table_light.cc:157-158`）。
- 提交：`_on_cell_renderer_text_edited` —— 旧值 ≠ 新值才写回并置保存需要；旧值 == 新值不产生保存标记（`ct_table_light.cc:135-147`）。
- 失焦：`_on_entry_focus_out_event` 提交当前 Entry 内容（`ct_table_light.cc:173-181`）。
- 退出编辑态：`_pEditingCellEntry = nullptr`；再次离开格时销毁。

### 4.2 Heavy（TextView 常驻）

- 每格 TextView 常驻；`_on_grid_set_focus_child` 跟踪当前行/列；`exit_cell_edit()` 为空操作（`ct_table.h:246`）。
- 只读节点：heavy 格的可编辑性由 T5.3 文本层/bridge 统一门控；上游 `CtTextView` 只读拦截与 light 不同，B 阶段复核 `ct_text_view.cc` 只读位传播。

### 4.3 格内修改与保存标记

- 任何单元格文本变更、行/列结构变更都须经事务层（T5.2）记录一次变更，并置保存需要；T5.7 不直接写 `update_window_save_needed` 等价物，只上报变更事件。

## 5. 键盘导航（`on_cell_key_press_event`，`ct_table.cc:109-224`）

### 5.1 按键映射表

| 按键 | 行为 | 上游条件 |
| --- | --- | --- |
| `Tab` | 行优先下一格（`index = row*cols + col + 1`） | 任何表 |
| `Shift+Tab`（`ISO_Left_Tab`） | 行优先上一格（`index = row*cols + col - 1`） | 任何表 |
| `Ctrl+\` | 下移同列一格（`index = (row+1)*cols + col`） | 非末行 |
| `Alt+Ctrl+\` | 上移同列一格（`index = (row-1)*cols + col`） | 非首行 |
| `Alt+Enter` / `Ctrl+Enter` | 触发 `_on_cell_key_press_alt_or_ctrl_enter`；light 在 Entry 插换行，heavy 透传 | 见 §2.2 |
| `↑` | 仅 heavy：位于首行且当前行首行号 → 移上一格 | `curr_line_num == 0 && rowIdx > 0`（`ct_table.cc:156-163`） |
| `↓` | 仅 heavy：位于末行且当前行末行号 → 移下一格 | `max_line_num == curr_line_num && rowIdx < rows-1`（`:165-173`） |
| `←` | 仅 heavy：偏移 0 → 移左一格 | `curr_offset == 0`（`:175-185`） |
| `→` | 仅 heavy：偏移到末 → 移右一格 | `max_offset == curr_offset`（`:187-199`） |
| `Ctrl+Space` | 把光标移到锚点后一格并把焦点交回主 TextView | `ct_table.cc:126-133` |

### 5.2 越界行为

- 目标格索引超出当前行列范围时：先触发 `table_row_add()` 新增一行，再尝试定位到新格（`ct_table.cc:211-219`）。
- `_currentRow/_currentColumn` 越界读时钳制为 0（`ct_table.h:78-79` `current_row()/current_column()`）。

### 5.3 导航口径冻结

- 行优先（row-major）是唯一遍历顺序；不提供列优先遍历。
- 导航只移动焦点/当前格，不改动文本；跨格前若 light 有未提交 Entry 内容，先提交（§4.1）。

## 6. 行 / 列增删与移动

### 6.1 接口（上游公共虚函数，`ct_table.h:86-92`）

| 操作 | 签名口径 | 行为要点 |
| --- | --- | --- |
| 列增 | `column_add(afterColIdx, pNewColumn?)` | 在 `afterColIdx` 之后插入空列（或给定列文本）；新列宽度补 0 |
| 列删 | `column_delete(colIdx)` | 删整列；列数为 1 时的保护口径 B 阶段对照上游复核 |
| 列左移 | `column_move_left(colIdx, from_move_right)` | 交换相邻列；`from_move_right` 用于成对撤销 |
| 列右移 | `column_move_right(colIdx)` | 同上反向 |
| 行增 | `row_add(afterRowIdx, pNewRow?)` | 在 `afterRowIdx` 之后插空行（或给定行）；完成后 `grab_focus()` |
| 行删 | `row_delete(rowIdx)` | 仅 1 行时拒绝；删表头则下一行升为表头（§2.3） |
| 行上移 | `row_move_up(rowIdx, from_move_down)` | 与相邻行交换；`from_move_down` 成对撤销 |

### 6.2 行/列剪贴板（整行粒度，区别于格内文本）

- `table_row_copy`：以当前行为尾截断，保留表头 + 表头后到当前行的行，送剪贴板（`ct_actions_others.cc:886-899`）。
- `table_row_cut` = copy + delete；`table_row_paste`：退出格编辑后按剪贴板行粘贴（`:878-908`）。
- 行/列剪贴板的数据格式归 T5.9；T5.7 只暴露「当前行快照 / 粘贴行入表」的操作入口。

### 6.3 排序

- `row_sort_asc/desc`（`ct_table.h:80-81`）经 `_row_sort` 实现；v1 排序是否开放由 B 阶段对照上游菜单项决定，默认登记 OBS（§15）。

## 7. 列宽编辑

### 7.1 模型口径

- `_colWidths: Vec<i32>`；`0 = 默认宽`；`get_col_width()` 解析见 §2.3。
- `set_col_width_default(colWidthDefault)`：改默认宽；`set_col_width(width, optColIdx?)`：改指定列（缺省当前列）宽度（`ct_table.h:94-95`）。
- 配置 `table_col_width`（默认 60，像素）为新建表默认列宽；`col_min/col_max` 持久化口径见 §3.1（上游均写默认宽，留 todo）。

### 7.2 v1 交互边界

- 列宽拖拽手柄、列宽对话框的具体像素换算归属 gpui-rich 视图层；v1 冻结模型与 setter 口径，拖拽交互在 B 阶段按 gpui-rich `ColumnSpec::{FixedPt, Ratio, Auto}`（`gpui-rich-render.md` §4）映射。
- 表格属性对话框改轻重/默认宽：动作入口归 T5.8/首选项，T5.7 提供 `set_col_width_default` / 轻重切换后重建网格的纯函数。

## 8. 单元格内选择、复制 / 剪切 / 粘贴与矩形列选

### 8.1 格内文本选择（v1）

- 格内光标、选区、方向键选择、复制/剪切/粘贴复用 T5.3 文本层与 T5.9 剪贴板；T5.7 只把单元格文本作为 `&mut String`/只读切片暴露给文本层。
- heavy 格内多段选区；light 为单行选区。

### 8.2 矩形列选（`CtColumnEdit`，注意：不是列宽编辑）

- 上游 `ct_column_edit.cc` 实现的是 **TextView 级矩形（列块）选择模式**，状态机 `CtColEditState::{Off, Selection, PrEdit, Edit}`（`ct_column_edit.h:32`），由 Ctrl/Alt + 鼠标按键拖动进入（`ct_text_view.cc:83-99`）。
- 行为：
  - `copy()`：各标记行选区文本以 `\n` 连接（`ct_column_edit.cc:165-186`）。
  - `cut()`：copy 后进入清写（`_predit_to_edit`，`:188-193`）。
  - `paste()`：按 `\n` 拆分粘贴文本，在光标所在列 x 偏移逐行纵向插入（`:195-219+`）。
- 归属裁定：该能力作用于宿主 TextView（heavy 格内缓冲），不是表格控件本身；**v1 优先级低于格内基础编辑**，是否在 M5 开放由 A0 决策（§15 OBS-03）。若开放，复用 T5.3 选区原语，不另立状态机。

### 8.3 多格选择

- 上游表格控件本身不支持跨格矩形多选；跨格选择只通过上述矩形列选在文本层发生。v1 不实现跨格拖选。

## 9. 空表 / 合并格 / 富文本格 / 只读

### 9.1 空表与空单元格

- 新建表按配置 `table_rows × table_columns`（默认 3×3）；空单元格序列化为空 `<cell></cell>`。
- 全空表允许存在；解析时缺格/缺行按 §3.3 补齐。

### 9.2 合并格（colspan / rowspan）

- 上游 `CtTableMatrix` 为纯矩形矩阵，**不存合并格信息**；gpui-rich `TableCell` 虽支持 `colspan/rowspan`（`gpui-rich-render.md` §4），上游表格产物不产生合并格。
- v1：不解析、不生成合并格；遇到 `colspan/rowspan` 属性按容错忽略并登记 OBS。

### 9.3 格内富文本

- heavy 格缓冲在内存中可带样式，但上游持久化路径 `get_text_content()` 写回的是纯文本（`ct_table.cc:389`）；`grid.txt` 单元格不保存粗/斜/链接等内联样式。
- v1 冻结：格内纯文本往返；格内字符格式套用归 T5.4，且需先确认上游存储口径是否在后续版本保留格内样式（B 阶段复核）。

### 9.4 只读节点

- 节点只读时：light Entry 不可编辑（§4.1）；heavy 格内输入/粘贴/结构编辑被门控；导航与复制仍可用。只读判定位来自 core 节点状态，bridge 层传入。

## 10. XML 网格序列化写回约定

### 10.1 片段结构（`ct_storage_xml.cc:834-867`）

```xml
<table char_offset="0" justification="left" col_min="60" col_max="60" col_widths="0,120,0" [is_light="1"]>
  <row><cell>表头1</cell><cell>表头2</cell><cell>表头3</cell></row>
  <row><cell>...</cell><cell>...</cell><cell>...</cell></row>
</table>
```

- 属性：`char_offset`、`justification`、`col_min`、`col_max`、`col_widths`（逗号分隔整数，`0` 保留为默认宽占位）、`is_light`（仅 light 输出 `"1"`）。
- 内部：`<row>` 若干，每格 `<cell>`；单元格文本经 XML 转义（`set_child_text`/`add_child_text`，light 侧 `CT_XML_TEXT`，`ct_table_light.cc:218`）。

### 10.2 表头位置（往返关键口径）

- **写出：表头行（row 0）放到最后一个 `<row>` 输出**（heavy `ct_table.cc:440-446`；light `ct_table_light.cc:202-224`；helper `ct_storage_xml.cc:860-866`）。
- **读入：解析后把最后一行插回表头位置**（`ct_storage_xml.cc:660-661` `insert(begin, last); pop_back()`）。
- 实现侧解析/序列化必须成对遵守该倒置约定，否则往返后表头与首数据行错位。

### 10.3 写回规则

- 编辑器只重建 `<table>` 内部网格与 `col_widths`；`char_offset`/`justification` 由 bridge 按文档偏移规则更新（T5.1 对齐项，§13）。
- 不产出 `<?xml ...?>` 声明、不产出根 `<cherrytree>`；片段整体作为 `Table.text` 保存。
- CSV 导入/导出（`populate_table_matrix_from_csv` / `to_csv`，`ct_table.h:64-70`）归导入导出链路（T3.x/T5.9 交接），T5.7 不实现 CSV 解析器。

## 11. 公开 API 草案（`crates/ct-editor/src/table_edit*.rs`）

> B 阶段可调整命名，但语义/签名契约以本节为准；纯函数层不依赖 GPUI 类型，gpui 类型不回渗 core。

```text
// 解析 / 序列化（纯函数）
pub struct TableGrid { ... }
impl TableGrid {
    pub fn parse(text: &str) -> Result<Self, TableGridParseError>;
    pub fn to_xml(&self) -> String;
    pub fn num_rows(&self) -> usize;
    pub fn num_columns(&self) -> usize;
    pub fn cell(&self, row: usize, col: usize) -> Option<&str>;
    pub fn set_cell(&mut self, row: usize, col: usize, text: String) -> Result<(), TableEditError>;
    pub fn row_add(&mut self, after_row: usize, cells: Option<Vec<String>>) -> Result<(), TableEditError>;
    pub fn row_delete(&mut self, row: usize) -> Result<(), TableEditError>;
    pub fn row_move_up(&mut self, row: usize) -> Result<(), TableEditError>;
    pub fn column_add(&mut self, after_col: usize, cells: Option<Vec<String>>) -> Result<(), TableEditError>;
    pub fn column_delete(&mut self, col: usize) -> Result<(), TableEditError>;
    pub fn column_move_left(&mut self, col: usize) -> Result<(), TableEditError>;
    pub fn column_move_right(&mut self, col: usize) -> Result<(), TableEditError>;
    pub fn set_col_width(&mut self, width: i32, col: Option<usize>);
    pub fn set_col_width_default(&mut self, width: i32);
    pub fn navigate(&self, from: CellPos, dir: NavDir) -> Option<CellPos>; // §5
}

pub struct CellPos { row: usize, col: usize }
pub enum NavDir { Next, Prev, UpSameCol, DownSameCol, Left, Right }
pub enum TableEditError { OutOfRange, ReadOnly, InvalidGrid, ... }
```

- 视图层（GPUI 接线）另置 `table_pane*.rs`：负责焦点格、Entry/TextView 装配、键盘事件分派、手柄拖拽；不把 `TableGrid` 内部结构泄漏到 `ct-ui`。
- 所有变更方法返回 `Result`；不 `panic!`/`unwrap`/`expect`（单测除外）；`#![forbid(unsafe_code)]`。

## 12. 测试用例矩阵（对照上游行为）

| # | 场景 | 上游证据 | 期望（纯函数层可测） |
| --- | --- | --- | --- |
| E1 | 解析 light 片段（含 `is_light="1"`）→ 行列齐平、表头在 row 0 | `ct_storage_xml.cc:625-646` | 行列数、单元格文本、`col_widths` 与片段一致；`is_light=true` |
| E2 | 解析 heavy 片段 → 同上，`is_light=false` | 同上 | 同上 |
| E3 | 解析短行/缺格片段 | `ct_table.cc:340-342` | 短行补 `""`，网格齐平，不报错 |
| E4 | 序列化 → 表头行在最后 | `ct_table.cc:440-446`、`ct_table_light.cc:202-224` | 输出片段末行 = 内存 row 0 |
| E5 | 解析 E4 产物往返 | `ct_storage_xml.cc:660-661` | 往返后表头/数据行不错位，文本全等 |
| E6 | `Tab` 行优先下一格；末格越界 | `ct_table.cc:116-123,201-219` | `Next` 索引正确；越界返回需新增行标记 |
| E7 | `Shift+Tab` 上一格；首格越界 | `:117-119` | 同上反向 |
| E8 | `Ctrl+\` / `Alt+Ctrl+\` 同列上下 | `:135-146` | 列号不变，行号 ±1；边界停住 |
| E9 | 方向键跨格仅 heavy 生效 | `:156-200` | light 下 `Left/Right/Up/Down` 返回 `None`（不跨格） |
| E10 | 行增：在指定行后插空行 | `ct_table_light.cc:232-259` | 行数 +1，新行全 `""`，列宽对齐 |
| E11 | 行删：仅剩 1 行拒绝 | `ct_table_light.cc:263-265` | 返回 `OutOfRange/ReadOnly` 类错误，网格不变 |
| E12 | 行删表头：下行升为表头 | `ct_table_light.cc:289-299` | 新 row 0 = 原 row 1 |
| E13 | 列增/列删：列宽向量同步伸缩 | `ct_table.h:86-87` | `col_widths` 等长；缺省补 0 |
| E14 | 列左移/右移：相邻列交换 | `ct_table.h:88-89` | 单元格与列宽一起交换 |
| E15 | 列宽：0 占位 → 默认宽；显式宽覆盖 | `ct_table.h:49-52` | `get_col_width` 解析正确 |
| E16 | 格内 set_cell：旧值==新值不产生变更标记 | `ct_table_light.cc:141-144` | 变更事件计数为 0 |
| E17 | 单元格文本 XML 转义往返 | `ct_table_light.cc:218` | `& < > "` 等字符往返无损 |
| E18 | 合并格属性容错忽略 | §9.2 | 解析不 panic，属性丢弃并登记 |
| E19 | 损坏/非表格片段解析 | 容错口径对齐 `table_grid.rs` | 返回错误态，空网格，不 panic |
| E20 | 只读节点：编辑/结构变更被拒 | `ct_table_light.cc:153-156` | 变更方法返回 `ReadOnly` |

- GPUI 层（B 阶段）补充：Xvfb 走查 heavy/light 各一 fixture，核对焦点格、Tab 流转、Entry 提交/失焦提交；截图只进 `out/` 或 `/tmp`，不入库（D6）。

## 13. 对 T5.1 文档桥的假设与 B 阶段对齐项

> T5.1 文档桥（core ↔ gpui-rich 双向映射）尚在并行实现，以下为本规格假设；bridge 合入后逐条核对，不一致回填本节并登记 KD。

1. **假设 A1**：bridge 提供 `Table` 锚点的只读访问与「替换 `Table.text` 片段」的变更入口；表格编辑不直接改 core 节点结构。
2. **假设 A2**：`char_offset` 由 bridge 在文档重排时统一维护；T5.7 结构增删行/列不改变锚点在节点文本中的偏移语义。
3. **假设 A3**：节点只读位由 bridge 传入视图层；T5.7 不自行查询节点状态。
4. **假设 A4**：格内文本层（光标/选区/IME/剪贴板）接口签名以 T5.3/T5.9 落盘为准；T5.7 暴露单元格文本切片，不持有文本缓冲。
5. **B 对齐项**：
   - bridge 合入后核对 `Table` 变体（heavy/light）到视图装配的映射是否齐全；
   - 核对片段替换后 render model → gpui-rich `TableBlock` 重建路径（`render/model.rs:196-202`）；
   - 核对 `col_min/col_max` 写入口径是否与 storage 层 T2.x 一致。

## 14. 验收命令（B 阶段，预期 exit 0）

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
cargo test -p ct-editor --offline --locked
cargo test --workspace --offline --locked
bash scripts/check.sh
# Xvfb 冒烟（有显示环境；产物不入库）
cargo run -p ct-editor -- table-edit-walkthrough --fixtures crates/ct-testkit/fixtures
```

- 判据：E1–E20 纯函数用例全通过；fixtures 打开/切换无 panic；heavy/light 导航与提交行为与 §5/§4 一致；只读节点不可编辑；不改 core/format/storage/testkit/fixtures/scripts/status/known-diffs。

## 15. OBS / 待 A0 决策项

| 编号 | 事项 | 现状 | 待决策 |
| --- | --- | --- | --- |
| OBS-01 | 行/列排序（`row_sort_asc/desc`）是否在 M5 开放 | 上游有 `_row_sort` 实现；v1 未排期 | A0 决定纳入 T5.7 或转后续波次 |
| OBS-02 | 列宽拖拽手柄与 `ColumnSpec` 映射（FixedPt/Ratio/Auto） | 依赖 gpui-rich 视图层能力复核 | B 阶段 Xvfb 走查后回填规格 |
| OBS-03 | 矩形列选（`CtColumnEdit`）是否在 M5 开放 | 状态机属 TextView 层；与 T5.3 选区原语重叠 | A0 决定：复用 T5.3 实现 / 登记降级后续波次 |
| OBS-04 | heavy 格内富文本样式持久化口径 | 上游当前路径写纯文本；样式是否在新版保留待复核 | B 阶段复核 `ct_text_cell`/导出链后回填 |
| OBS-05 | 表格插入对话框（初始行列/轻重/默认宽） | 归 T5.8 与首选项接入；默认值取配置 `table_rows/table_columns/table_col_width/table_cells_go_light` | 不在本任务实现 |

## 16. B 阶段实现回填（2026-12-27，基线 `674b0367` 含 T5.1 bridge）

> 本节为 B 实现落地后的落点与对齐记录；A 阶段冻结口径（§2–§11、E1–E20）未改。

### 16.1 模块落点

| 层 | 文件 | 职责 |
| --- | --- | --- |
| 纯函数模型 | `crates/ct-editor/src/table_edit.rs` | `TableGrid` 解析/序列化、导航、行列与列宽变更；无 GPUI 依赖、无 `unsafe` |
| 服务层 | `crates/ct-editor/src/table_service.rs` | 只读门禁、脏标记、`TableChange` 上报、`TableHost` bridge 边界 trait |
| 导出 | `crates/ct-editor/src/lib.rs` | 仅追加 `pub mod table_edit/table_service` 与公开 re-export |
| 测试 | `crates/ct-editor/tests/table_edit.rs` | E1–E20 + host 提交往返 + 轻重阈值规则 |

### 16.2 T5.1 bridge 对齐（`[T5.1-ALIGN]`）

- **A1（锚点只读访问与片段替换）**：以 `TableHost` trait 边界隔离——`current_table() -> Option<TableHostView>`、`commit_table_snippet(&mut self, &str)`；service 不直接改 core 节点结构。T5.1 落地的 `core_to_rich/rich_to_core` 只做内容投影，片段替换适配器由后续视图接线实现（OBS，见 §16.5）。
- **A2（`char_offset`/`justification`）**：v1 序列化写占位值 `char_offset="0" justification="left"`；结构增删不改偏移语义，最终偏移/对齐由 bridge 写回时维护。`col_min/col_max` 按上游口径均写默认宽（§3.1）。
- **A3（只读位来源）**：只读位由调用方经 `TableEditService::from_snippet(_, readonly, _)` 传入；service 不自行查询节点状态。
- **A4（格内文本缓冲）**：单元格以 `String`/`&str` 暴露；service 不持有光标/选区/IME 缓冲，后者归 T5.3，剪贴板格式归 T5.9。

### 16.3 T5.2 事务对齐（`[T5.2-ALIGN]`）

- 每个显式用户动作（格内编辑、行/列增删移动、列宽变更）经 service 上报一个 `TableChange` 变体；service 自身不存 undo 历史、不做快照合并。
- 一次 `commit(host)` 对应一次 bridge 片段替换；T5.2 事务层将其包为单个 `Atomic` 合并组，保存需要标记由上层传播。
- 旧值 == 新值时 `set_cell` 返回 `Ok(false)`，service 不置脏、不上报变更（E16）。

### 16.4 与 A 阶段 API 草案的命名/签名偏差

- 错误类型：草案 `TableGridParseError` 并入 `TableEditError { OutOfRange, ReadOnly, InvalidGrid(String) }`；手写 `Display + std::error::Error`（ct-editor 未声明 `thiserror`，且本任务禁止改 `Cargo.toml`）。
- `NavDir`：草案 `{ Next, Prev, UpSameCol, DownSameCol, Left, Right }` 补充 heavy-only `Up`/`Down` 两个方向变体，与 §5.1 方向键口径一一对应。
- `set_cell`：返回 `Result<bool, TableEditError>`（bool = 实际是否变更），而非草案 `Result<()>`；变更标记口径见 §16.3。
- `TableGrid::parse` 失败返回 `Err(InvalidGrid)`；v1 不构造空网格兜底（容错表现在短行补格、未知属性忽略、损坏片段返回错误态不 panic，E19）。

### 16.5 未随 B 落地的接线项

- GPUI 视图接线（焦点格、Entry/TextView 装配、键盘分派、列宽拖拽手柄、Xvfb 走查）不在本 B 交付；`TableHost` 适配器与 T5.3 文本层/T5.9 剪贴板的对接在后续视图波次完成。
- 现有只读渲染 `render/table_grid.rs` 的解析口径未改动（其不做表头倒置）；编辑层自行实现 §10.2 的成对倒置，未复用也未修改该文件。
