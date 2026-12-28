# ct-ui 内嵌资产索引

> T8.5 增量索引。本目录只存放从上游 `out/oracle-src/` 逐字复制的内嵌资产；
> 索引条目对应 `docs/rust/spec/ui-assets/themes-css.md`、`icons.md`、`actions.json`。
> 未入库的资产在 §3 登记缺口，不复制二进制、不引入未批三方依赖、不凭空造资源。

## 1. 语法高亮方案（`themes/`，12 个 GtkSourceView scheme）

上游 `styles/*.xml` 逐字入库；解析逻辑见 `src/theme.rs`（`ThemeRegistry`）。

| 方案 id | 显示名 | 文件 | 上游默认消费视图 |
| --- | --- | --- | --- |
| `amy` | Amy | `themes/Amy.xml` | — |
| `classic` | Classic | `themes/classic.xml` | Light 默认方案（`STYLE_SCHEME_LIGHT`） |
| `cobalt-darkened` | Cobalt Darkened | `themes/cobalt-darkened.xml` | CodeBox 默认（`coStyleScheme`） |
| `cobalt` | Cobalt | `themes/cobalt.xml` | Dark 默认方案（`STYLE_SCHEME_DARK`） |
| `gruvbox-dark` | Gruvbox-Dark | `themes/gruvbox-dark.xml` | — |
| `gruvbox-light` | Gruvbox-Light | `themes/gruvbox-light.xml` | — |
| `kate` | Kate | `themes/kate.xml` | —（legacy `name` 属性，解析器已兼容） |
| `oblivion` | Oblivion | `themes/oblivion.xml` | — |
| `solarized-dark` | Solarized Dark | `themes/solarized-dark.xml` | — |
| `solarized-light` | Solarized Light | `themes/solarized-light.xml` | — |
| `tango` | Tango | `themes/tango.xml` | — |
| `xed` | Xed | `themes/xed.xml` | — |

默认方案映射（`ct_config.h:116-119`，`src/theme.rs` 常量）：

| 视图 | 配置键 | 默认 scheme |
| --- | --- | --- |
| Rich Text | `rtStyleScheme` | `user-1` |
| Plain Text | `ptStyleScheme` | `user-1` |
| Table | `taStyleScheme` | `user-2` |
| CodeBox | `coStyleScheme` | `cobalt-darkened` |

> `user-1` / `user-2` 为首选项可编辑的用户样式，模板来自上游
> `data/user-style.xml`（未入库，缺口见 §3）；当前壳层以方案 id 解析，
> 用户样式编辑归 M11/M12。

## 2. 图标（`icons/`，372 个根目录 SVG）

- 372 个根目录 SVG 与上游 `out/oracle-src/icons/*.svg` 同名一一对应
  （parity matrix §20.1；`build.rs` 扫描本目录生成 `icons_manifest.rs`）。
- 节点樱桃色图标循环 11 个（`ct_const.h:587-599` `NODE_CHERRY_ICONS`）：
  `cherry_red` / `cherry_blue` / `cherry_orange` / `cherry_cyan` /
  `cherry_orange_dark` / `cherry_sherbert` / `cherry_yellow` / `cherry_green` /
  `cherry_purple` / `cherry_black` / `cherry_grey`。
- 动作 → 图标 stock 名映射表见 `src/style_sheet.rs` `ACTION_ICONS`
  （来源 `actions.json` / `icons.md` §3，135 个被引用 stock 名）；
  解析不到内嵌资产的条目登记在 `MISSING_ACTION_ICONS`，当前为空集。

## 3. 未入库资产缺口（登记，不伪造）

| 资产 | 上游位置 | 数量 | 状态 / 归属 |
| --- | --- | --- | --- |
| Breeze Light 备选图标集 | `icons/Breeze_Light_icons/` | 155 SVG | 未入库；主题联动替换链待 M12（parity §20.3） |
| Breeze Dark 备选图标集 | `icons/Breeze_Dark_icons/` | 155 SVG | 未入库；同上（parity §20.3） |
| 48px 高分辨率快照 | `icons/48px/` | 164 SVG + 1 ICO | 未入库；高 DPI 缩放策略待批（parity §20.2） |
| 窗口图标 | `icons/cherrytree.ico` | 1 ICO | 未入库；打包期窗口/任务栏图标（parity §20.4）；本任务不移植 Windows 资产 |
| HTML 导出样式表 | `data/styles4.css` | 256 行 | 未入库；HTML 导出渲染归 M11/M12（themes-css.md §6.1） |
| HTML 导出脚本 | `data/script3.js` | 99 行 | 未入库；同上（themes-css.md §6.2） |
| 用户样式模板 | `data/user-style.xml` | 11 行 | 未入库；首选项 Theme 页用户样式复制骨架（themes-css.md §6.3） |

## 4. 翻译目录（`po/`）

- `po/zh_CN.po`：内嵌简体中文目录（1037 条 msgid）；加载逻辑见 `src/i18n.rs`，
  英文 identity 回退，缺条目回退 msgid（parity §21.2）。
