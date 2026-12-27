# 状态栏 / 书签 / 节点链接跳转 / 只读标记规格（statusbar-navigation）v1.0（T4.4 A 阶段冻结）

> 状态：**A 阶段定稿**（2026-12-27，基线 `reimpl @ f675e5f6`）。B 阶段按本规格实现 `crates/ct-ui/**` 相关部件；C 阶段按 §10 清单独立审查。
> 范围：M4「GPUI 外壳与只读浏览」波次的状态栏内容与布局、书签模型/菜单/跳转、节点链接跳转（内部节点/网页/文件/目录/锚点）、只读模式在外壳的显示与切换约束。本规格只冻结行为契约与接口假设；**不含**链接属性编辑对话框（M5）、书签管理对话框完整拖拽排序（见 §9 OBS-3）、编辑器内容编辑（M5）。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4）。上游 C++ 只作规格来源与 oracle，不逐行翻译（D5）。

## 0. 证据等级与复现命令

| 标记 | 含义 | 本规格来源 |
| --- | --- | --- |
| [H] | 计划/仓库内契约 | `docs/rust/REIMPLEMENTATION_PLAN.md` §10.5；`docs/rust/spec/core-model.md` §6；`docs/rust/spec/config-keys.md` §3.1/§3.2/§3.3/§3.9 |
| [S] | 上游源码 | `out/oracle-src/src/ct/ct_main_win.cc`（`CtStatusBar`、`_init_status_bar`、`update_selected_node_statusbar_info`、`window_header_update`、书签菜单）、`ct_main_win.h`（`CtStatusBar`/`CtWinHeader`）、`ct_actions_others.cc`（`link_clicked`、`current_node_scroll_to_anchor`）、`ct_misc_utils.cc/.h`（`CtLinkEntry`/`get_link_entry_from_property`）、`ct_types.h`（`CtLinkType`）、`ct_actions_tree.cc`（书签增删）、`ct_dialogs.cc`（书签管理对话框）、`ct_menu_actions.cc`（书签快捷键）、`ct_const.h`（链接类型常量、锚点/字符上限） |
| [T] | fixture 实测 | `crates/ct-testkit/fixtures/**`（只读真值） |
| [R] | 规格推理/任务约定 | 尚无运行期证据的条目，登记于 §9 风险表 |

复跑取证命令（仓库根目录）：

```bash
sed -n '48,66p'  out/oracle-src/src/ct/ct_main_win.h            # CtStatusBar / CtWinHeader
sed -n '936,960p' out/oracle-src/src/ct/ct_main_win.cc          # 状态栏布局
sed -n '1618,1660p' out/oracle-src/src/ct/ct_main_win.cc        # 状态栏文本组合
sed -n '1027,1060p' out/oracle-src/src/ct/ct_main_win.cc         # 头部图标更新
sed -n '405,470p' out/oracle-src/src/ct/ct_actions_others.cc    # link_clicked 分发
sed -n '470,495p' out/oracle-src/src/ct/ct_actions_others.cc    # scroll_to_anchor
sed -n '367,430p' out/oracle-src/src/ct/ct_misc_utils.cc        # 链接串解析
sed -n '80,108p' out/oracle-src/src/ct/ct_types.h               # CtLinkType / CtLinkEntry
grep -n "bookmark" out/oracle-src/src/ct/ct_actions_tree.cc     # 书签增删
sed -n '301,345p' out/oracle-src/src/ct/ct_dialogs.cc            # 书签管理对话框
grep -n "node_bookmark\|node_unbookmark\|handle_bookmarks" out/oracle-src/src/ct/ct_menu_actions.cc
```

## 1. 与 T4.1 / T4.2 / T4.3 的接口对接点（假设，待 A0 对齐）

> T4.1 的 shell 规格 `docs/rust/spec/ui-shell.md` 在本任务取证时**尚未落盘**；以下为接口假设。A0 合并阶段以 T4.1/T4.2/T4.3 定稿为准对齐，冲突项回填 §9。

### 1.1 T4.1 Shell（上游约定）

1. **配置快照**：shell 把 `config.cfg` 类型化快照传给本任务部件；本任务消费的键（键表见 `config-keys.md`）：`statusbar_visible`（§3.1）、`word_cnt`（§3.2）、`timestamp_format`（§3.2）、`enable_spell_check`/`spell_check_lang`（§3.2）、`weblink_custom_on`/`weblink_custom_act`、`filelink_custom_on`/`filelink_custom_act`、`folderlink_custom_on`/`folderlink_custom_act`（§5.2）、`double_click_link`（§5.1）。
2. **面板槽位**：头部（节点名/图标行）与状态栏由 shell 提供挂载槽位；可见性随 `statusbar_visible` 与文档加载态切换。
3. **命令/快捷键注册表**：书签增删、书签菜单跳转、链接点击相关命令在 shell 注册表登记；本任务提供处理器，不自行绑全局快捷键。
4. **外部打开器抽象**：shell 提供 `Opener` 能力（网页/文件/目录 → 系统默认程序或自定义命令模板）；本任务不直接 `spawn` 进程，经 opener  trait 出口（便于单测注入 fake，§8.1）。
5. **主题/字体**：头部标签配色、字体由 shell 主题 token 提供（`tt_def_fg`、`tree_font` 等）。

### 1.2 T4.2 树侧栏（上游约定）

- 本任务经 T4.2 接口：`reveal_and_select(NodeId)`（展开祖先链、滚动进视口、选中）、`cursor_node() -> Option<NodeId>`、`selected_nodes() -> Vec<NodeId>`。
- 书签态与只读态、排除搜索态以 T4.2/`Document` 同源；本任务不在树侧另维护一份书签/只读副本。

### 1.3 T4.3 渲染层（上游约定）

- 渲染层在链接命中（文本链接标签或图片链接）时回调本任务：`on_link_clicked(raw_link: &str, origin_node: NodeId)`；图片链接点击同源（上游 `ct_image.cc:222,229` [S]）。
- 本任务回调节渲染层：`scroll_to_anchor(node_id, anchor_name)`（定位到锚点控件）；查询当前节点可编辑态。
- 链接串解析（§5）由本任务提供纯函数，T4.3 悬停 tooltip 可复用同一解析结果（上游 `sourceview_hovering_link_get_tooltip`，`ct_main_win_buffer.cc:389-405` [S]）。

## 2. 状态栏内容、布局与字段

### 2.1 布局（`ct_main_win.cc:936-959` [S]）

状态栏为水平 `hbox`，从左到右：

| 槽位 | 上游部件 | 弹性 | 说明 |
| --- | --- | --- | --- |
| 左 | `cursorPos` 标签 | 固定 | 光标位置 ` (r,c)`，仅编辑器焦点移动时更新（§2.3） |
| 中 | `statusBar` 标签 | 弹性（true） | 节点信息文本（§2.2） |
| 右 | `frame > progressBar` | 固定 | 后台任务进度条；M4 隐藏（§9 OBS-4） |
| 右 | `stopButton`（`ct_stop` 图标） | 固定 | 停止后台任务；M4 隐藏（§9 OBS-4） |

- 整体可见性：配置 `statusbar_visible`（默认 `true`，`config-keys.md` §3.1）；上游 `show_hide_statusbar` 直接切 `hbox` 可见性。
- M4 口径：进度条与停止按钮在只读浏览波次不接后台任务链路，保持隐藏；布局槽位保留。

### 2.2 节点信息文本（`update_selected_node_statusbar_info`，`ct_main_win.cc:1618-1660` [S]）

- 无选中节点：`No Node is Selected`。
- 有选中节点时，按下列顺序拼接，段间分隔符 `  -  `（两个空格 + 连字符 + 两个空格）：

| # | 字段 | 取值规则 | 配置/来源 |
| --- | --- | --- | --- |
| 1 | Node Type | `custom-colors` → `Rich Text`；`plain-text` → `Plain Text`；其余 → 语法 id 原文 | `data.syntax`（上游 `RICH_TEXT_ID/PLAIN_TEXT_ID`） |
| 2 | Tags | 仅当 `data.tags` 非空：`Tags: <tags>` | `data.tags` |
| 3 | Spell Check | 仅当 `enable_spell_check=true` 且节点为文本节点：`Spell Check: <spell_check_lang>` | 配置 §3.3 |
| 4 | Word Count | 仅当 `word_cnt=true`：`Word Count: <n>`；计数口径见 §2.4 | 配置 §3.9 |
| 5 | Date Created | 仅当 `ts_creation > 0`：`Date Created: <格式化时间>` | `data.ts_creation` + `timestamp_format` |
| 6 | Date Modified | 仅当 `ts_last_save > 0`：`Date Modified: <格式化时间>` | `data.ts_last_save` + `timestamp_format` |
| 7 | Subnodes | `Subnodes: <直接子节点数>`；直接子节点数 ≠ 子孙总数时追加 `/<子孙总数>` | `NodeTree` 遍历 |

- 时间格式化：按 `timestamp_format`（strftime，默认 `%Y/%m/%d - %H:%M`，`config-keys.md` §3.3）；B 阶段在 `ct-ui::statusbar` 内用自包含 UTC 日历分解 + 最小 strftime 实现（未引入 chrono，见 OBS-9），core 不读系统时钟（`core-model.md` §3）。
- 文本为只读展示；不做可编辑、不做本地化字符串表的完整移植（M6.5 i18n 口径），M4 先固定英文标签，标签串集中在一处便于后续替换。

### 2.3 光标位置标签（`CtStatusBar::new_cursor_pos`，`ct_main_win.cc:95-108` [S]）

- 格式 ` (<row>,<col>)`；仅在行/列变化时更新文本（避免重绘）。
- M4 只读浏览：光标位置由 T4.3 编辑器回传；无编辑器焦点时标签清空/隐藏。

### 2.4 字数口径（`get_word_count_for_statusbar`，`ct_actions_format.cc:548` [S]）

- 有选中文本时：统计选区字数；无选区：统计整节点文本字数。
- 表格单元格取当前单元格文本；代码框按其文本（上游分 heavy/light table 与 codebox 分支）。
- 分词规则对齐上游 `CtTextIterUtil::get_words_count`（空白分隔口径；M4 先实现空白分隔词数，差异见 §9 OBS-5）。

## 3. 头部标记（窗口 header，与 T4.2 树行图标分工）

> 边界：树行内主/辅助图标归 T4.2（`tree-sidebar.md` §5）；本任务负责**窗口头部**的锁标/书签标/排除搜索标与节点名展示。头部 `nodeIcon` 复用 T4.2 同一套主图标规则。

`window_header_update`（`ct_main_win.cc:1027-1060` [S]）头部从左到右：

| 部件 | 内容 | 可见性规则 |
| --- | --- | --- |
| `nameLabel` | 节点名；`nodeNameHeaderShowFullPath=true` 时显示层级路径（` / ` 分隔），否则单名；加粗、`tree_font`、前景色取节点前景，空则 `tt_def_fg` | 有选中节点时可见 |
| `nodeIcon` | 主图标（T4.2 §5.1 规则，同入参 depth/syntax/custom_icon_id） | 有选中节点时可见 |
| `lockIcon` | `ct_locked` | 仅 `data.is_readonly=true` 可见 |
| `bookmarkIcon` | `ct_pin` | 仅当前节点在书签集合中可见 |
| `ghostIcon` | `ct_ghost` | 仅 `exclude_me_from_search || exclude_children_from_search` 可见 |
| 最近访问按钮组 | 上游 `nodesOnNodeNameHeader` 控制的上一/下一节点按钮 | M4 暂缓（§9 OBS-6） |

- 头部标记与树行辅助图标（T4.2 §5.2）同源同态，不允许出现头部显示书签标而树行未标（或反之）的不一致。

## 4. 书签模型、菜单与跳转

### 4.1 数据模型（`core-model.md` §6 [H]）

- 真值：`Document.bookmarks: Vec<Bookmark>`，`Bookmark { node_id: NodeId, sequence: i64 }`；规范顺序用 `Document::sorted_bookmarks()`（按 `(node_id, sequence)` 升序）。
- 上游 treestore 等价接口（`ct_treestore.cc:1564-1623` [S]）：`is_node_bookmarked(id)`、`bookmarks_add(id)`（重复 id 拒绝）、`bookmarks_remove(id)`（不存在拒绝）、`bookmarks_get()`、`bookmarks_set(list)`。
- core 当前仅暴露 `bookmarks` 公开字段与 `sorted_bookmarks()`（`document.rs`）；增删辅助方法是否随 B 阶段补进 `ct-core`，按 §9 OBS-1 拍板；M4 只读波次内书签写路径接线时点同 OBS-1。

### 4.2 菜单与快捷键（`ct_menu_actions.cc:49,56,359-364` [S]）

| 动作 | 命令名 | 快捷键 | 行为 |
| --- | --- | --- | --- |
| 加入书签 | `node_bookmark` | `Ctrl+Shift+K` | 当前游标节点加入书签；已书签则幂等拒绝；更新头部 `bookmarkIcon` 与书签菜单 |
| 移出书签 | `node_unbookmark` | `Shift+Alt+K` | 当前游标节点移出书签；不在书签则幂等拒绝；同步图标/菜单 |
| 管理书签 | `handle_bookmarks` | 无 | 打开书签管理对话框（§4.4） |
| 书签菜单跳转 | 菜单项 | 无 | 选中对应节点：`reveal_and_select(node_id)`（T4.2） |

- 书签入口两处：顶层 Bookmarks 菜单、Tree 菜单下 Bookmarks 子菜单；两处条目同源同序（上游 `menu_set_bookmark_menu_items`，`ct_main_win.cc:1337-1376` [S]）。
- 菜单项标签 = 节点名；节点缺失（被删）时条目跳过或标记缺失，不 panic。

### 4.3 跳转行为

- 点击书签条目 → T4.2 `reveal_and_select(node_id)`：展开祖先链、滚动进视口、选中；焦点是否转编辑器受树点击焦点配置等价口径约束。
- 书签指向的节点属于共享节点时，按 master 解析后的可显示名展示；目标缺失（节点已删）→ 跳过并记 warning，不弹致命错误（M4 口径；上游对话框行为见 §4.4 对照）。

### 4.4 书签管理对话框（上游 `ct_dialogs.cc:301-433` [S]，M4 部分暂缓）

上游对话框能力：列表（图标 + 节点名）、可拖拽重排、上移/下移/删除/升序/降序按钮；OK 提交新顺序与删除项（`bookmarks_set` + 批量 `bookmarks_remove`），Cancel 丢弃。

- M4 范围：书签**菜单跳转**与**加入/移出**为冻结实现项；管理对话框的重排/排序/批量删除界面按 §9 OBS-3 暂缓到 M5/T6.1，本规格记录其语义供后续对齐。

## 5. 节点链接跳转

### 5.1 链接语法（`CtLinkEntry`/`CtLinkType`，`ct_types.h:80-108`、`ct_misc_utils.cc:367-410` [S]）

链接串以空格分段，首段为类型标签（`ct_const.h:42-45`）：

| 类型 | 串格式 | 字段 | 解析口径 |
| --- | --- | --- | --- |
| Webs | `webs <url>` | `webs` | URL 中 `amp;` 清理；控制字符（<0x20）剥离（上游仅保留可打印字符） |
| File | `file <base64>` | `file` | Base64 解码为本地路径 |
| Fold | `fold <base64>` | `fold` | Base64 解码为目录路径 |
| Node | `node <node_id> [anchor]` | `node_id`、`anch` | `node_id` 十进制；第 3 段起为锚点名（含空格时取剩余串） |
| None | 空串/未知首段 | — | 解析为 `None`，点击报错「Tag Name Not Recognized」 |

- 链接真值来自富文本 span 的 `link` 属性（`core-model.md` §4.2）；图片链接取 `ImagePng.link`/嵌入文件链接字段。
- 悬停 tooltip 口径（`sourceview_hovering_link_get_tooltip` [S]）：Webs → 清理后的 URL；File/Fold → 解码路径；Node → 目标节点名 + `#<anchor>`；None → 原始串（清理 `amp;`）。M4 tooltip 可随 T4.3 悬停链路落地。

### 5.2 点击分发（`link_clicked`，`ct_actions_others.cc:405-450` [S]）

| 类型 | 行为 | 失败/降级 |
| --- | --- | --- |
| Webs | `weblink_custom_on=true` → 按 `weblink_custom_act` 模板打开；否则系统默认浏览器打开 | 模板占位符 `%s` 口径对齐上游；opener 失败回退系统默认并记日志 |
| File | 相对路径相对**文档父目录** canonical 解析；鼠标滚轮/右键（`from_wheel`）→ 打开其父目录 | 目标不是常规文件 → 错误对话框「The File Link ... Is Not Valid.」；不静默忽略 |
| Fold | 相对路径相对文档父目录 canonical；`from_wheel` → 取 dirname | 目标不是目录 → 错误对话框「The Folder Link ... Is Not Valid.」 |
| Node | 按 `node_id` 查树；命中 → `reveal_and_select`（T4.2），焦点转编辑器；`anch` 非空 → `scroll_to_anchor` | 目标不存在 → 错误对话框「The Link Refers to a Node that Does Not Exist Anymore (Id = ...)」 |
| 未知 | 错误对话框「Tag Name Not Recognized! (<raw>)」 | — |

- File/Fold 的 `from_wheel`（鼠标中键/右键打开父目录）为上游交互；M4 先实现左键/单击打开目标，滚轮行为按 §9 OBS-7 记录。
- 自定义命令模板：`filelink_custom_on/act`、`folderlink_custom_on/act` 与 webs 同构（`config-keys.md` §3.3）。

### 5.3 锚点定位（`current_node_scroll_to_anchor`，`ct_actions_others.cc:452-475` [S]）

- 在目标节点的锚定控件中按 `anchor_name` 找 `ImageAnchor`（锚点图片）；命中 → 把光标/选区定位到该子锚点位置。
- 未命中：锚点名超 `MAX_TOOLTIP_LINK_CHARS(150)` 截断加 `...`，弹警告对话框「No anchor named '<name>' found」。
- 锚点名规则：header 锚点满足 `^h([1-6])-\d+$`（`ct_misc_utils.cc` 正则，`core-model.md` §5.2）；普通锚点按名字精确匹配。
- 多文件/缺失 blob：目标节点存在但锚点控件未渲染（blob 缺失）→ 按未命中警告口径处理，不 panic。

### 5.4 只读模式下的链接行为

- **导航类点击在只读模式下允许**：节点链接选中跳转、网页/文件/目录经 opener 打开，不属于内容编辑。
- **编辑类操作禁用**：插入/修改链接属性、锚点增删、节点改名等由命令/编辑器层拦截（§6）；链接点击不触发任何文档写操作。
- 只读节点上的文件/目录链接仍可打开；上游未对链接点击做可编辑态拦截（`link_clicked` 无 editable 守卫，[S]），Rust 侧保持等价。

### 5.5 与 T4.3 渲染层的命中回调

- 文本链接：T4.3 在链接标签命中（单击或双击，受 `double_click_link` 配置）时回调 `on_link_clicked(raw_link, origin_node)`。
- 图片/嵌入文件链接：图片控件点击同源回调（上游 `ct_image.cc:222,229` [S]）。
- 回调只传原始链接串与来源节点；解析（§5.1）、分发（§5.2）、锚点定位（§5.3）全部在本任务。

## 6. 只读模式在 Shell 的显示与切换约束

### 6.1 只读标记显示

- 头部 `lockIcon`（§3）与树行辅助图标 `ct_locked/ct_lockpin/ct_ghostlock/ct_ghostlockpin`（T4.2 §5.2）共同表达只读态；两者同源。
- 状态栏文本本身**不**单列只读字段（上游 `update_selected_node_statusbar_info` 无 readonly 段，[S]）；只读态通过图标 + 编辑器不可编辑体现。

### 6.2 可编辑态绑定（上游口径）

- 节点只读 → 编辑器 `set_editable(false)`（`ct_treestore.cc:1061` [S]）；非只读 → 可编辑。
- 只读节点上的结构/文本/格式/剪贴板动作由命令层置灰或拦截；M4 只读浏览波次不提供写动作入口（见 §7 边界）。

### 6.3 只读翻转规则（多节点，`MULTI_NODE_EDITOR.md` [S]）

- 批量翻转只读态作用于**选中集全部 data holder**；统一取**游标节点当前值的反值**（游标只读 → 全部置可写；游标可写 → 全部置只读）。
- 该翻转属写路径，M4 仅记录语义；接线时点同 §9 OBS-1。

### 6.4 命令/快捷键禁用

- 只读节点对应的编辑类命令（重命名、改语法/标签/图标、增删子树、粘贴、格式刷、插入对象等）在当前节点只读时不可触发；禁用判定在命令层，树侧/状态栏只展示态。
- M4 范围：只读浏览不实现上述编辑命令，故禁用链路随 M5 命令落地时对齐本规格。

## 7. 验收命令与判据（B 阶段执行）

### 7.1 单元测试（纯逻辑，注入 fake opener）

- 状态栏组合：无选中 / Rich / Plain / 代码语法 / 带 Tags / 拼写检查 / 字数 / 两个时间戳 / 直接子数 ≠ 子孙总数；分隔符顺序与缺失段跳过。
- 书签：加入（重复拒绝）、移出（不存在拒绝）、规范顺序、菜单条目与节点名解析、缺失节点跳过。
- 链接解析：`webs/file/fold/node(+anchor)/None` 五类；Base64 解码；锚点剩余串含空格；URL 控制字符剥离。
- 分发决策表：四类目标 × 命中/缺失/相对路径/`from_wheel`；opener 调用参数（模板展开/路径）经 fake opener 断言，不启真实子进程。
- 锚点定位：命中、未命中截断、header 锚点正则、blob 缺失降级。
- 命令（M4 口径，离线锁文件）：

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
cargo test -p ct-ui statusbar --offline --locked
cargo test -p ct-ui navigation --offline --locked
cargo test -p ct-ui --offline --locked
bash scripts/check.sh
```

### 7.2 Xvfb 冒烟与走查

- 冒烟：Xvfb 下加载 fixture，头部/状态栏渲染无空白错位；书签菜单可展开；节点链接点击走到对应分发分支（fake opener 记录调用）。
- 场景走查（L4）：
  1. 无选中 → 状态栏 `No Node is Selected`；
  2. 选中 Rich/Plain/代码节点 → Node Type 正确；Tags/字数/时间/子节点数按规则出现；
  3. 书签加入/移出 → 头部书签标与菜单同步；菜单跳转定位到目标节点；
  4. 节点链接命中现有节点 → 跳转选中；目标缺失 → 错误对话框；锚点缺失 → 警告对话框；
  5. Webs/File/Fold 链接 → 经 fake opener 收到正确目标；
  6. 只读节点 → 头部锁标 + 树行锁标一致；编辑命令不可触发。
- 截图存 `out/`（不入库，D6）；走查结果写入 `docs/rust/reports/T4.4.md`。

### 7.3 判据

- 单测全绿；`check.sh` exit 0；冒烟 exit 0；走查清单全部通过；与上游行为不一致项登记 `known-diffs.md`（含证据等级与处置结论）。

## 8. 接口对接点汇总

| 方向 | 接口 | 提供方 | 消费方 |
| --- | --- | --- | --- |
| 配置快照（§1.1） | `ConfigSnapshot`（状态栏/字数/时间格式/拼写/链接 opener 键） | T4.1 | T4.4 |
| 外部打开器 | `Opener` trait（web/file/folder，可注入 fake） | T4.1（B 定） | T4.4 |
| 树选中/定位 | `reveal_and_select(NodeId)`、`cursor_node()`、`selected_nodes()` | T4.2 | T4.4 |
| 链接命中回调 | `on_link_clicked(raw_link, origin_node)` | T4.3 | T4.4 |
| 锚点定位回调 | `scroll_to_anchor(node_id, anchor_name)` | T4.4 → T4.3 | T4.3 |
| 可编辑态查询 | `is_editable(node_id)` | T4.3/编辑器 | T4.4/命令层 |

### 8.1 B 阶段落地类型（`ct-ui`，2026-12-27）

| 规格接口 | 落地类型 | 位置 |
| --- | --- | --- |
| 配置快照（状态栏/字数/时间/拼写/链接 opener） | `StatusbarConfig::from_file`、`LinkConfig::from_file`（读 `ct-storage::ConfigFile`） | `src/statusbar.rs`、`src/navigation.rs` |
| 外部打开器 | `Opener` trait：`open_web/open_file/open_folder/spawn_custom`；自定义命令 argv 由纯函数 `build_custom_argv` 拆分/占位符替换，argv 数组出口 | `src/navigation.rs` |
| 树选中/定位 | `TreeNav` trait：`reveal_and_select/cursor_node/selected_nodes/is_editable`；组合后端 `ShellNav: TreeNav + AnchorNav` | `src/navigation.rs` |
| 链接命中回调 | `Navigator::on_link_clicked(raw, origin_node)`；解析复用 `ct_format::LinkTarget` | `src/navigation.rs` |
| 锚点定位回调 | `AnchorNav::scroll_to_anchor(node_id, name)`；`find_anchor`、`is_header_anchor`、`truncate_anchor_name` | `src/navigation.rs` |
| 书签模型/菜单/命令 | `is_bookmarked/bookmarked_ids/plan_add/plan_remove/menu_entries/command_for_id`；内存态 `BookmarkSet` | `src/bookmarks.rs` |
| 只读标记/门控 | `HeaderMarkers`、`is_editable`、`batch_flip_target`、`ActionClass`、`allows` | `src/readonly.rs` |
| 状态栏文本/光标/标题 | `node_info_text`、`StatusbarModel`/`CursorPos`、`header_title`、`count_words` | `src/statusbar.rs` |

T4.2/T4.3 落盘后：`TreeNav`/`AnchorNav` 由树侧栏与渲染层实现并注入 `Navigator`；状态栏/头部 GPUI 视图挂到 T4.1 `ViewSlots.statusbar`。

## 9. 已知差异、OBS 与风险登记

| 编号 | 项 | 等级 | 处置 / 待办 |
| --- | --- | --- | --- |
| OBS-1 | 书签增删、只读翻转属写路径：M4 只读波次内是否接 `Document` 写调用，还是仅冻结语义、写路径留 M5；core 是否补 `bookmarks_add/remove` 辅助方法 | [R] | A0 按 M4 Gate 口径拍板；B 阶段回填 core 方法归属与接线时点 |
| OBS-2 | 状态栏/头部标签 i18n：M4 固定英文标签，完整 `po/` 40 语言移植归 T6.5 | [H] | 标签集中一处；后续接 gettext 等价方案 |
| OBS-3 | 书签管理对话框（拖拽重排/上移下移/升降序/批量删除）M4 暂缓；语义已记录 §4.4 | [S] | M5/T6.1 对齐；缺失项登记 known-diffs |
| OBS-4 | 进度条/停止按钮后台任务链路 M4 不接，保持隐藏；搜索/导出进度归后续任务 | [S] | 槽位保留；后续任务接线 |
| OBS-5 | 字数分词口径：上游 `get_words_count` 细分词规则；M4 先空白分隔，差异需对照上游复测 | [S] | B 阶段对照 `CtTextIterUtil` 复核；偏差登记 known-diffs |
| OBS-6 | 头部最近访问（上一/下一节点）按钮组暂缓 | [S] | 后续任务评估 |
| OBS-7 | 链接滚轮/右键打开父目录（`from_wheel`）M4 先不实现；单击打开目标 | [S] | M5 交互补齐；登记 known-diffs |
| OBS-8 | 自定义 opener 命令模板的参数转义/安全口径（`%s` 展开、路径引号）需 B 阶段对照上游 `fs::open_*` 复核 | [S] | B 阶段补安全用例；不得 shell 拼接未转义路径 |
| R-1 | gpui-rich pre 阶段 API 变更风险（计划 R1）；本任务只用 `gpui-kit` 公开安全 API | [H] | 升级单独立任务 |
| R-2 | Wayland 真机渲染未验证；v1 以 X11/Xvfb 为回归后端（D2） | [H] | 真机补验 |
| OBS-9 | 时间格式化：B 阶段未引入 chrono（依赖冻结），用自包含 UTC 日历分解 + 最小 strftime；本地时区转换与 chrono  consolidated 引入留后续任务 | [R] | 后续任务对齐本地时区；补全 strftime 未覆盖编码 |

## 10. 给 C 的独立审查清单

1. 边界：未改 `ct-core/**`（除非 OBS-1 拍板补书签辅助方法）、`ct-storage/**`、`ct-format/**`、fixtures、`scripts/**`、`status.json`、`known-diffs.md`；`ct-ui` 未直连 `gpui`；无 `unsafe`。
2. 状态栏：§2.2 字段顺序/条件/分隔符与上游一致；时间格式化口径；光标位置更新去重。
3. 书签：增删幂等与重复拒绝；规范顺序；菜单两处同源；跳转经 T4.2 定位；缺失节点不 panic。
4. 链接：五类语法解析与 Base64；分发决策表四类目标；相对路径相对文档父目录；锚点命中/截断/缺失降级；未知类型报错。
5. 只读：头部/树行标记同源一致；导航允许、编辑禁用；批量翻转取游标反值（语义层）。
6. 安全：opener 经 trait 出口，无未转义 shell 拼接；单测用 fake opener，不启真实子进程。
7. 测试覆盖 §7.1 全分支；冒烟/走查可复现；OBS 降级已登记 known-diffs。

## 11. 禁止 / 边界

- 不写业务代码（A 阶段）；B 阶段只在 `crates/ct-ui/**` 写域内落地（书签辅助方法若进 core，须走 OBS-1 拍板）。
- 不实现链接/锚点编辑对话框、书签管理对话框完整界面、最近访问按钮、后台进度链路（§9 OBS）。
- 不实现内容编辑、剪贴板、格式命令（M5）；不修改 `out/`、fixtures、门禁脚本、`status.json`；不 push、不 merge；不改动主仓库或其他 worktree。
- 不新增未登记三方依赖；不使用 `unsafe`；不绕过计划 §3 依赖硬规则；opener 不得直接 shell 拼接外部路径。
