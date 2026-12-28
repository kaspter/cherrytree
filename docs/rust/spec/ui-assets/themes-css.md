# 主题 / CSS / 配色资产索引（上游 CherryTree 1.7.4 冻结）

> 证据等级：[S] 上游源码/资源。上游无独立 GTK 主题包；应用内配色由配置 token + 动态 CSS 构建，语法高亮为 GtkSourceView style scheme，HTML 导出使用独立 CSS。

## 1. 资产总览

| 类别 | 路径 | 用途 | 证据 |
| --- | --- | --- | --- |
| 树浏览器配色 token | 常量 `ct_const.h:118-133`；首选项 > Theme 页 | Tree Explorer 前景/背景/选中色，Light/Dark/2 个用户样式 | `ct_pref_dlg_theme.cc:28-187` |
| 语法高亮方案 | `styles/*.xml`（12 个） | Rich Text / Plain Text / Table / CodeBox 代码框语法配色 | `ct_config.h:116-119`；`ct_app.cc:240-245` |
| 用户样式模板 | `data/user-style.xml` | 新增用户 style scheme 的骨架（复制到配置目录 `styles/user-N.xml`） | `ct_config.cc:38,858-875` |
| 应用内动态 CSS | 源码拼接（无独立 .css 文件） | 视图/表格/树/工具栏部件类字体与配色 | `ct_main_win.cc:867-920` |
| HTML 导出 CSS | `data/styles4.css` | 导出 HTML 页面样式表 | `ct_export2html.cc:61-66` |
| HTML 导出脚本 | `data/script3.js` | 导出 HTML 目录折叠交互 | `ct_export2html.cc:70` |
| 图标主题 | `icons/Breeze_Light_icons`、`icons/Breeze_Dark_icons` | 两套备选图标集（默认上游内置图标） | `ct_pref_dlg_theme.cc:471-522` |

## 2. 树浏览器（Tree Explorer）配色 token

| token | Light（默认） | Dark（默认） | 用户样式 1 | 用户样式 2 | 配置键 |
| --- | --- | --- | --- | --- | --- |
| 文本前景 `TEXT_FG` | `#0b0c0c` | `#ffffff` | `#ffffff` | `#000000` | `ttDefFg` |
| 文本背景 `TEXT_BG` | `#e0e0e0` | `#001b33` | `#000000` | `#ffffff` | `ttDefBg` |
| 选中前景 `SELECTION_FG` | `#e0e0e0` | `#001b33` | `#ffffff` | `#ffffff` | `ttSelFg` |
| 选中背景 `SELECTION_BG` | `#5294e2` | `#5294e2` | `#0088ff` | `#43ace8` | `ttSelBg` |
| 光标颜色 `CURSOR` | — | — | `#ffffff` | `#000000` | — |
| 当前行背景 `CURRENT_LINE_BG` | — | — | `#003b70` | `#eef6ff` | — |
| 行号前景 `LINE_NUMBERS_FG` | — | — | `#777777` | `#000000` | — |
| 行号背景 `LINE_NUMBERS_BG` | — | — | `#000d1a` | `#d6d2d0` | — |

- Light/Dark 分别由 `STYLE_SCHEME_LIGHT="classic"`、`STYLE_SCHEME_DARK="cobalt"` 标识；`NUM_USER_STYLES=2`（`ct_const.h:111-133`）。
- 颜色常量：`COLOR_24_WHITE=#ffffff`、`COLOR_24_BLACK=#000000`、`COLOR_24_LBLACK=#0b0c0c`、`COLOR_24_LGRAY=#e0e0e0`、`COLOR_24_BLUEBG=#001b33`、`COLOR_24_DGRAY=#7f7f7f`（`ct_const.h:94-112`）。

## 3. 语法高亮方案（GtkSourceView style schemes）

| scheme id | 显示名 | 文件 | 行号 | SHA-256(前16) |
| --- | --- | --- | --- | --- |
| `amy` | Amy | `styles/Amy.xml` | 103 | `6643cbba971129f0` |
| `classic` | Classic | `styles/classic.xml` | 136 | `d7763b37e44d1fb2` |
| `cobalt-darkened` | Cobalt Darkened | `styles/cobalt-darkened.xml` | 161 | `7136ec61f5a903b3` |
| `cobalt` | Cobalt | `styles/cobalt.xml` | 162 | `3c8997e4539e56a7` |
| `gruvbox-dark` | Gruvbox-Dark | `styles/gruvbox-dark.xml` | 124 | `162635109f95802e` |
| `gruvbox-light` | Gruvbox-Light | `styles/gruvbox-light.xml` | 126 | `3fc883e24fccba8d` |
| `kate` | Kate | `styles/kate.xml` | 184 | `432d538c50ea4d9f` |
| `oblivion` | Oblivion | `styles/oblivion.xml` | 148 | `d95a3ee6cb3d4d24` |
| `solarized-dark` | Solarized Dark | `styles/solarized-dark.xml` | 139 | `7eaa6c0c2020d06e` |
| `solarized-light` | Solarized Light | `styles/solarized-light.xml` | 140 | `08855c847208cad7` |
| `tango` | Tango | `styles/tango.xml` | 144 | `09a523f59afda396` |
| `xed` | Xed | `styles/xed.xml` | 123 | `7545b808f7edad96` |

### 3.1 默认方案映射（`ct_config.h:116-119`）

| 视图 | 配置键 | 默认 scheme |
| --- | --- | --- |
| Rich Text | `rtStyleScheme` | `user-1` |
| Plain Text | `ptStyleScheme` | `user-1` |
| Table | `taStyleScheme` | `user-2` |
| CodeBox | `coStyleScheme` | `cobalt-darkened` |

- 方案搜索路径：数据目录 `styles/` + 配置目录 `styles/`（`ct_app.cc:240-245`）。
- 用户样式在首选项 > Theme 页以 `user-1` / `user-2` 编辑；`update_user_style` 把模板复制为配置目录 `styles/user-N.xml`（`ct_config.cc:858-875`）。

## 4. 应用内动态 CSS（GTK 部件类）

上游不随包提供应用内 `.css`；`CtMainWin` 在 `ct_main_win.cc:867-920` 按配置字体/颜色拼接 CSS 文本，经 `Gtk::CssProvider` 加载（`GTK_STYLE_PROVIDER_PRIORITY_APPLICATION`）。

### 4.1 使用的部件 CSS 类

| CSS 类 | 部件 |
| --- | --- |
| `.ct-app-win` | 主窗口 |
| `.ct-view-panel` | 文本视图容器（组合 `.ct-view-rich-text` / `.ct-view-plain-text` / `.ct-view-code`） |
| `.ct-view-no-scroll-beyond` | 视图滚动到底部留白关闭 |
| `.ct-tree-panel` | 树浏览器 |
| `.ct-tree-scroll-panel` | 树滚动容器 |
| `.ct-header-panel` | 节点名头部面板 |
| `.ct-table` / `.ct-table-light` / `.ct-table-header-cell` | 表格 |
| `.ct-codebox` | 代码框容器 |
| `.ct-cboxtoolbar` | 代码框工具条 |
| `.ct-toolbar4` / `.ct-toolbar4-btn` / `.ct-toolbar4-btn-group` / `.ct-toolbar4-btn-left` / `.ct-toolbar4-btn-right` / `.ct-toolbar4-menu-btn` / `.ct-toolbar4-separator` | GTK4 工具栏 |
| `.ct-status-bar` | 状态栏 |

### 4.2 动态规则要点

- 字体规则：`.ct-view-panel.ct-view-rich-text`（rtFont）、`.ct-view-panel.ct-view-plain-text`（ptFont）、`.ct-view-panel.ct-view-code`（codeFont）、`.ct-tree-panel`（treeFont）、`.ct-table-light`（rtFont）、`.ct-codebox`（ptFont/codeFont）。
- 配色规则：`.ct-tree-panel` 前景/背景取 `ttDefFg/ttDefBg`；`:selected` 取 `ttSelFg/ttSelBg`；`.ct-tree-scroll-panel`、`.ct-header-panel` 背景取 `ttDefBg`。
- 表格：表头加粗；网格 `background:#cccccc; border:1px solid gray`。
- GTK4 工具栏：按钮 margin/padding/圆角/分隔符（`ct_main_win.cc:905-910`）。
- 视图滚动留白：可配置 `padding-bottom:400px`，关闭滚动到底部时置 0。

## 5. 字体默认值（`ct_const.h:74-79`）

| 用途 | 配置键 | 默认 |
| --- | --- | --- |
| Rich Text | `rtFont` | `Sans 11` |
| Plain Text | `ptFont` | `Sans 11` |
| Tree Explorer | `treeFont` | `Sans 10` |
| CodeBox / 代码 | `codeFont` | `Monospace 11` |
| 终端 VTE | `vteFont` | `Monospace 10` |
| 等宽专用 | `monospaceFont` | `Monospace 11` |

## 6. HTML 导出 CSS / 脚本

### 6.1 `data/styles4.css`（256 行）关键 token

| 选择器 | 规则要点 |
| --- | --- |
| `body` | 字体 `Open Sans` 13px；行高 14pt；浅色背景 |
| `.two-panels` / `.two-panels .panel` | 双面板布局；面板背景 `#EEEEEE` |
| `table` / `table td` | 边框 `1px solid #202A2C`；内边距 3px 4px |
| `table th` | 背景 `#c1c1c1`；左对齐 |
| `.rt-code` / `.ct-code` / `.ct-latex` / `.ct-embeddedfile` / `.ct-special` | 等宽字体；背景 `#EEEEEE`；代码框 `padding:2px 4px` |
| `.rt-bullet` / `.rt-tasklist` / `.rt-ol` | 列表缩进与标记 |
| `.tree` | 目录树链接颜色 `#666666`；缩进 4px |
| `.rt-link` / `.rt-tag` | 链接/标签高亮 |

### 6.2 `data/script3.js`（99 行）

- 导出 HTML 左侧目录折叠/展开交互；节点展开态写入 `localStorage`。

### 6.3 `data/user-style.xml`（11 行）

- 空的 GtkSourceView style scheme 骨架，供新增用户样式复制使用。
