# `config.cfg` / `print.cfg` 键表与 GKeyFile 读写契约（T2.6，v1.0，A 阶段冻结）

> 目的：冻结 CherryTree 两份用户配置文件（`config.cfg`、`print.cfg`）的 GKeyFile 物理格式、全量键表（名称/类型/默认值/合法值/历史别名/证据位置）、Rust 读写 API、错误矩阵、原版互读验证方案与测试矩阵；B 阶段按本规格实现 `crates/ct-storage/src/config*.rs`，C 阶段按本规格独立审查。
>
> 基线：上游 `master @ 1d4923ea`（v1.7.4，2026-12-24）；Rust 侧基线工作树 `/tmp/ct-t26`，分支 `agent/T2.6`，`reimpl @ ac7ad834`。本规格不逐行翻译上游代码（D5），只冻结行为等价契约。

## 0. 范围、证据与边界

**范围（本规格覆盖）**

- `config.cfg`：应用级用户偏好（窗口/树/编辑器/代码框/表格/字体/颜色/杂项/代理/快捷键/代码执行器）。
- `print.cfg`：GTK 打印页面设置与打印设置（`GtkPageSetup` + `GtkPrintSettings`），T2.6 只做 GKeyFile 容器级解析/保留/写出，不做 GTK 打印参数的类型化解释（归 T5.x）。
- GKeyFile 物理格式、转义/反转义、未知键与注释保留、原子保存、错误类型、互读验证与测试矩阵。

**不覆盖（边界）**

- 不实现 UI 首选项对话框（T6.1）、打印导出排版（T3.4/T5.x）；不在 `ct-storage` 内做配置目录定位（定位属调用方/CLI/T4.1，见 §6）。
- 不引入 GLib/GTK/GTKMM 绑定，不引入 `rust-ini` 等新三方依赖；`ct-storage` 现有依赖仅 `base64 / ct-core / quick-xml / rusqlite / sevenz-rust2 / tempfile / thiserror`（见 `crates/ct-storage/Cargo.toml`）。
- 不改 fixtures、门禁脚本、`status.json`、`known-diffs.md`、其他 crate；本任务只新增本规格与后续 B 阶段实现文件。

**证据等级**

| 标记 | 含义 | 来源 |
| --- | --- | --- |
| `[S]` | 上游源码 | `git show master:src/ct/ct_config.cc`（写 `_populate_keyfile_from_data` L201–475；读 `_populate_data_from_keyfile` L478–841；加载/保存 L82–136；布尔兼容 L138–159）、`ct_config.h`（成员默认值/字段清单）、`ct_const.h`（常量默认值）、`ct_types.h`（`CtScalableTag`/`CtStringSplittable`/`CtRecentDocsRestore`/`CtMaxSizedList`）、`ct_filesystem.cc`（配置目录 L543–547、L582–585；便携模式 L157–168）、`ct_export2pdf.cc`（`print.cfg` L527–575） |
| `[G]` | GLib 行为实测/源码 | 系统 GLib 2.72.4 `glib/gkeyfile.c`（`2.72.4` tag）；本规格附录 A 给出实测探针与原始输出 |
| `[K]` | GTK 源码 | GTK 3.24 `gtk/gtkprintsettings.c`（组 `Print Settings`）、`gtkpagesetup.c`（组 `Page Setup`）、`gtkpapersize.c`（纸张键） |
| `[R]` | 规格推理/任务约定 | 尚未有运行期证据的条目，已在 §11 风险登记 |

**复现命令（仓库根目录）**

```bash
git show master:src/ct/ct_config.cc  | sed -n '201,475p'   # 写出侧键表
git show master:src/ct/ct_config.cc  | sed -n '478,841p'   # 读入侧键表
git show master:src/ct/ct_config.h                          # 成员默认值
git show master:src/ct/ct_const.h | grep -n "DEFAULT\|LINK_TYPE\|NODE_ICON"
git show master:src/ct/ct_types.h | sed -n '153,290p'
git show master:src/ct/ct_filesystem.cc | sed -n '140,170p;543,605p'
git show master:src/ct/ct_export2pdf.cc | sed -n '520,580p'
```

---

## 1. 文件清单与定位约定

| 文件 | 常量 | 定位（Linux） | 证据 |
| --- | --- | --- | --- |
| `config.cfg` | `CtConfig::ConfigFilename` | `$XDG_CONFIG_HOME/cherrytree/config.cfg`；未设 `XDG_CONFIG_HOME` 时 `$HOME/.config/cherrytree/config.cfg`（`Glib::get_user_config_dir()`） | `ct_config.cc:31,42`；`ct_filesystem.cc:543-547,582-585` |
| `print.cfg` | `CtConfig::PrintPageSetupFilename` | 同目录 `print.cfg` | `ct_config.cc:32`；`ct_filesystem.cc:567-569`；`ct_export2pdf.cc:527` |

便携模式（Linux）：可执行文件同级 `config/` 目录下若存在 `config.cfg`，则该目录覆盖默认配置目录（`ct_filesystem.cc:157-168`）。Windows/macOS 分支按 D3/D2 不在本期范围。

> 配置目录定位是调用方（CLI/T4.1）职责；`ct-storage` 只接收显式路径做读写，不读取环境变量、不拼接 `~/.config` 路径。

---

## 2. GKeyFile 物理格式契约（对齐 GLib 2.72.4）

> 以下规则以 GLib `gkeyfile.c` 源码与本机探针实测为准（附录 A）。Rust 手写解析/序列化必须在语义上等价；不要求逐字节复刻上游产出（D1 语义等价），但未知键、注释、顺序、转义不得丢失。

### 2.1 编码与行类型

- **编码**：文件必须为 UTF-8；非 UTF-8 字节在读入时按非法编码处理（`[G]` `gkeyfile.c` 注释 “Key files are always encoded in UTF-8”，解析路径用 `g_utf8_make_valid` 兜底但不承诺还原）。
- **行尾**：写出统一使用 `\n`；读入容忍 `\r\n`（解析时丢弃行尾单个 `\r`，`gkeyfile.c:1497-1504`）。
- **行类型**（`gkeyfile.c:1260-1292`）：
  1. 分组头：`[group]`，整行只含组名与 `[` `]`（组名前后空白、`]` 后空白容忍）；
  2. 键值对：`key=value`，`=` 两侧空白忽略；
  3. 注释行：跳过行首空白后以 `#` 开头；
  4. 空行/纯空白行：忽略。
- **不允许未分组键**：第一个分组之前只允许注释；出现在分组外的键值对报 `GroupNotFound`/`Parse`（`gkeyfile.c:1347-1355`）。
- **注释保留**：GLib 默认 flags 不保留注释；上游 `CtConfig` 加载后每次保存都由模型重建键值，因此用户既有 `config.cfg` 里的注释在上游重写时会被丢弃。**本实现口径更严格**：内存中保留注释行并在写出时回写（见 §2.7）；这是相对上游的增强，不构成兼容问题。

### 2.2 组名与键名合法字符

- **组名**：非空；不含 `[`、`]`、控制字符（`gkeyfile.c:4155-4168`）。
- **键名**：非空；不含 `=`、`[`、`]`；不允许前导/尾随空格（中间空格容忍）；可带本地化后缀 `key[lang_COUNTRY@modifier]`（`gkeyfile.c:4171-4224`）。Rust 侧按同规则校验，非法名报 `InvalidGroupName`/`InvalidKeyName`。
- **重复键**：同一组内重复键名时，映射以最后一次为准（`g_key_file_add_key_value_pair` 用 `g_hash_table_replace`，`gkeyfile.c:568-574`）；序列化不重复输出。上游自产文件不出现重复键。

### 2.3 值的解析与空白

- 读入时：键名尾随空白、值前导空白被剥离（`gkeyfile.c:1383,1402`）；值尾随空白**保留**（探针实测：`ws=[  padded value  ]`，附录 A.2）。
- 内联注释**不支持**：`key=/home/user/doc # inline` 的值整体保留为 `/home/user/doc # inline`（探针实测，附录 A.2）。`#` 只有在行首（跳过前导空白后）才是注释。
- 键值对中 `=` 必须至少有一个；键名不能为空（`gkeyfile.c:1267-1277`）。

### 2.4 类型与解析规则

| 类型 | GLib 读取 API | 接受值 | 非法值行为（上游） |
| --- | --- | --- | --- |
| bool | `get_boolean` | `true`/`1` → 真；`false`/`0` → 假（`gkeyfile.c:4566-4576`） | 其余值抛 `KeyFileError::INVALID_VALUE`；上游 `_populate_bool_from_keyfile` 捕获后做 pygtk2 兼容：取原始字符串与 `"True"` 比较（`ct_config.cc:146-155`） |
| int | `get_integer` | `strtol` 十进制，允许前导符号；尾随空白容忍；越界/非数字报错（`gkeyfile.c:4473-4519`） | 抛 `INVALID_VALUE`；上游记录错误并保留成员默认值（`ct_config.cc:192-199`） |
| double | `get_double` | `g_ascii_strtod`；空值/尾随非法字符报错（`gkeyfile.c:4524-4544`） | 同上 |
| string | `get_string` | 原始值（解码转义后），任意 UTF-8 | 不报错 |
| string list | `get_string_list` | 分隔符默认 `;`（`gkeyfile.c:640,716-721`）；分隔符可被转义后留在值内 | 同 string |

> `config.cfg` 中没有使用 GKeyFile string-list 的键；`colours_user` 用 `:` 分隔（见 §3.1），`special_chars`/`chars_*` 等是单字符串（见 §3.3）。Rust 侧仍提供 string-list 访问器，分隔符 `;`，供后续使用。

### 2.5 转义（序列化写出）

序列化字符串值时，按 GLib `g_key_file_parse_string_as_value`（`gkeyfile.c:4384-4464`）规则转义：

| 字符 | 写出形态 | 说明 |
| --- | --- | --- |
| 反斜杠 `\` | `\\` | 始终转义 |
| 换行 `\n` | `\n` | 始终转义 |
| 回车 `\r` | `\r` | 始终转义 |
| 制表符 `\t` | 行首 `\t`；非行首原样写出 | 同前导空白规则 |
| 前导空格 | `\s` | 仅行首空格转义；非行首空格原样 |
| 列表分隔符（默认 `;`，或被 `set_list_separator` 改写） | `\;` / `\<sep>` | 仅 list 写出路径转义；普通 `set_string` 不转义 `;`、`,`（探针实测 `semi=a;b;c`、`comma=a,b,c` 原样，附录 A.1） |

- 普通字符串写出**不转义** `;`、`,`、`#`；只有 string-list 写出路径才转义分隔符。
- 写出器不引入 GLib 规则之外的转义序列；未知字符原样保留为 UTF-8。

### 2.6 反转义（读入解析）

解析值时识别的转义序列（`gkeyfile.c:4270-4330`）：

| 序列 | 还原为 |
| --- | --- |
| `\s` | 空格 |
| `\n` | 换行 |
| `\t` | 制表符 |
| `\r` | 回车 |
| `\\` | 反斜杠 |
| `\<sep>`（当前列表分隔符） | 分隔符字符 |
| 行尾裸反斜杠 `\` 后无字符 | `INVALID_VALUE`（行尾转义） |
| 其他未知转义（如 `\x`） | `INVALID_VALUE`；若紧随分隔符字符则保留分隔符（`gkeyfile.c:4310-4326`） |

Rust 解析器必须识别上表全部序列；遇到未知转义按 `ConfigError::InvalidValue` 上抛（与 GLib 一致），不得静默吞掉。

### 2.7 注释、空行与顺序保留

- **未知键/未知组**：解析时全部保留，写出时不丢；类型化访问器未覆盖的键不被删除。
- **注释行**：随所属分组/键保留；上游默认丢弃，本实现保留为增强。注释回写位置：分组头之前的注释跟随该分组；键值对上方的注释跟随该键。无法归属的注释保留在文件末尾。
- **顺序**：分组顺序与组内键顺序按输入顺序保留；新写入的键追加到对应组末尾。序列化时组顺序、键顺序与内存模型一致。
- **空行**：写出时分组之间允许空行；不要求复刻上游空行位置。

### 2.8 合法值/枚举的加载口径

上游读入侧对字符串枚举键（`link_type`、`nodes_icons`、`syntax_highlighting` 等）**不做合法性校验**：非法值原样保留在内存，直到 UI/消费层使用。Rust 类型化访问器同样不拒绝未知枚举串；本表 §3 标注的“允许值”仅为上游 UI/常量定义的合法集合，用于测试与后续 UI 校验，不作为读入硬错误。

---

## 3. `config.cfg` 全量键表

> 统计：写出侧固定键 **172** 个（字面量键）+ 用户样式循环生成键 **16** 个（`style_1..2_*`，§3.7）= **188** 个固定类型化键；另含 **8** 个动态索引键模式（§3.13）与 **3** 个自由映射组（§3.12）。
>
> 列说明：类型 `bool/int/double/string/string-list`；“默认值”取自 `ct_config.h` 成员初始化与 `ct_const.h` 常量；“证据”给写出/读入行号（`ct_config.cc`）。行号对应当前基线，重构后以符号名为准。

### 3.1 `[state]` 组（31 个固定键）

| 键 | 类型 | 默认值 | 允许值/范围 | 写出证据 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| `store_latest_searches` | bool | `true` | true/false | 227 | 535 | 关闭时不写 `search_N`/`replace_N` |
| `toolbar_visible` | bool | `true` | true/false | 244 | 536 | |
| `statusbar_visible` | bool | `true` | true/false | 245 | 537 | |
| `tree_lines_visible` | bool | `false` | true/false | 246 | 538 | |
| `win_is_maximized` | bool | `false` | true/false | 247 | 539 | |
| `win_position_x` | int | `10` | 整数 | 248 | 540 | `winRect[0]` |
| `win_position_y` | int | `10` | 整数 | 249 | 541 | `winRect[1]` |
| `win_size_w` | int | `963` | 整数 | 250 | 542 | `winRect[2]` |
| `win_size_h` | int | `630` | 整数 | 251 | 543 | `winRect[3]` |
| `hpaned_pos` | int | `170` | 整数 | 252 | 544 | |
| `vpaned_pos` | int | `450` | 整数 | 253 | 545 | |
| `tree_visible` | bool | `true` | true/false | 254 | 546 | |
| `vte_visible` | bool | `false` | true/false | 255 | 547 | |
| `menubar_visible` | bool | `true` | true/false | 256 | 548 | |
| `pick_dir_import` | string | `""` | 目录路径 | 257 | 557-558 | 读入做 `canonicalize_filename` |
| `pick_dir_export` | string | `""` | 目录路径 | 258 | 559-560 | 同上 |
| `pick_dir_file` | string | `""` | 目录路径 | 259 | 561-562 | 同上 |
| `pick_dir_img` | string | `""` | 目录路径 | 260 | 563-564 | 同上 |
| `pick_dir_csv` | string | `""` | 目录路径 | 261 | 565-566 | 同上 |
| `pick_dir_cbox` | string | `""` | 目录路径 | 262 | 567-568 | 同上 |
| `link_type` | string | `"webs"` | `webs`/`file`/`fold`/`node` | 263 | 569 | 常量 `LINK_TYPE_*`（`ct_const.h:42-45`） |
| `menubar_in_titlebar` | bool | `true`（Linux；Windows/macOS `false`） | true/false | 264 | 570 | 平台分支，见 `ct_config.h` |
| `show_node_name_header` | bool | `true` | true/false | 265 | 571 | |
| `nodes_on_node_name_header` | int | `3` | 整数 | 266 | 572 | |
| `max_matches_in_page` | int | `500` | 整数 | 267 | 573 | |
| `toolbar_icon_size` | int | `1` | 整数 | 268 | 574 | |
| `search_multi_words` | int | `0` | 0 精确 / 1 无序 AND / 2 任一 OR | 269 | 575 | 注释见 `ct_config.h` `multipleWordsSearchType` |
| `fg` | string | `""` | 颜色串 | 270 | 576 | 仅非空时写出；当前前景色 |
| `bg` | string | `""` | 颜色串 | 271 | 577 | 当前背景色 |
| `nn` | string | `""` | 颜色串 | 272 | 578 | 当前中性色 |
| `colours_user` | string（`:` 分隔列表） | `""` | `#rrggbb`，最多 18 个 | 281 | 579-585 | 调色板；读入按 `:` 拆分，空段跳过；写回用 `:` 拼接（`ct_config.cc:273-281,581-585`） |

动态索引键（`[state]`，模式 `doc_N`/`visit_N`/`expcol_N`/`nodep_N`/`curs_N`/`vscr_N`/`search_N`/`replace_N`，`N` 从 0 起）见 §3.13。

### 3.2 `[tree]` 组（12 个固定键）

| 键 | 类型 | 默认值 | 允许值/范围 | 写出证据 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| `rest_exp_coll` | int | `0` | 0 `FROM_STR` / 1 `ALL_EXP` / 2 `ALL_COLL` | 286 | 589-592 | 枚举 `CtRestoreExpColl`（`ct_types.h:69`） |
| `nodes_bookm_exp` | bool | `false` | true/false | 287 | 622 | |
| `nodes_icons` | string | `"c"` | `c` 樱桃 / `b` 自定义 / `n` 无；及樱桃配色名 | 288 | 623 | 常量 `NODE_ICON_TYPE_*`（`ct_const.h:46-50`） |
| `aux_icon_hide` | bool | `false` | true/false | 289 | 624 | |
| `default_icon_text` | int | `25` | 图标 id | 290 | 625 | `NODE_ICON_BULLET_ID`（`ct_const.h:279`） |
| `last_icon_sel` | int | `132` | 图标 id | 291 | 626 | `NODE_ICON_SEL_DEFAULT`（`ct_const.h:281`） |
| `tree_right_side` | bool | `false` | true/false | 292 | 627 | |
| `cherry_wrap_ena` | bool | `false` | true/false | 293 | 628 | |
| `cherry_wrap_width` | int | `130` | 像素 | 294 | 629 | |
| `tree_click_focus_text` | bool | `true` | true/false | 295 | 630 | |
| `tree_click_expand` | bool | `false` | true/false | 296 | 631 | |
| `multi_node_show_titles` | bool | `true` | true/false | 297 | 632 | |

### 3.3 `[editor]` 组（65 个固定键；含 1 个条件编译键）

| 键 | 类型 | 默认值 | 允许值/范围 | 写出证据 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| `syntax_highlighting` | string | `"custom-colors"` | `custom-colors`/`plain-text`/语言规格 id | 301 | 636 | `RICH_TEXT_ID`/`PLAIN_TEXT_ID` |
| `auto_syn_highl` | string | `"sh"` | 语言规格 id | 302 | 637 | `SYN_HIGHL_SHELL` |
| `rt_style_scheme` | string | `"user-1"` | 方案 id | 303 | 638 | |
| `pt_style_scheme` | string | `"user-1"` | 方案 id | 304 | 639 | |
| `ta_style_scheme` | string | `"user-2"` | 方案 id | 305 | 640 | |
| `co_style_scheme` | string | `"cobalt-darkened"` | 方案 id | 306 | 641 | |
| `enable_spell_check` | bool | `false` | true/false | 307 | 642 | 为真时才读 `spell_check_lang` |
| `spell_check_lang` | string | `""` | 语言码 | 308 | 644 | 仅拼写检查开启时读入 |
| `show_line_numbers` | bool | `false` | true/false | 309 | 646 | |
| `scroll_beyond_last_line` | bool | `true` | true/false | 310 | 647 | |
| `spaces_instead_tabs` | bool | `false` | true/false | 311 | 648 | |
| `cursor_blink` | int | `2` | 0 关 / 1 开 / 2 系统主题 | 312 | 649 | |
| `overlay_scroll` | int | `2` | 0 关 / 1 开 / 2 系统主题 | 313 | 650 | |
| `scroll_slider_min` | int | `14` | 0 系统主题 / >0 像素 | 314 | 651 | |
| `txt_margin_left` | int | `7` | 像素 | 315 | 652 | |
| `txt_margin_right` | int | `7` | 像素 | 316 | 653 | |
| `tabs_width` | int | `4` | 空格数 | 317 | 654 | |
| `anchor_size` | int | `20` | 像素 | 318 | 655 | |
| `latex_size_dpi` | int | `140` | DPI | 319 | 656 | |
| `embfile_icon_size` | int | `48` | 像素 | 320 | 657 | |
| `embfile_show_filename` | bool | `true` | true/false | 321 | 658 | |
| `object_click_no_sel` | int | `-1`（Linux；Windows `0`） | -1 运行时解析 / 0/1 | 322 | 659 | Linux 下启动时按 `XDG_CURRENT_DESKTOP==KDE` 解析（`ct_config.cc:64-68`） |
| `embfile_mfname_ondisk` | bool | `false` | true/false | 323 | 660 | |
| `embfile_max_size` | int | `10` | 整数 | 324 | 661 | |
| `line_wrapping` | bool | `true` | true/false | 325 | 662 | |
| `auto_smart_quotes` | bool | `true` | true/false | 326 | 663 | |
| `camelcase_autolink` | bool | `true` | true/false | 327 | 664 | |
| `url_autolink` | bool | `true` | true/false | 328 | 665 | |
| `triple_click_paragraph` | bool | `false` | true/false | 329 | 666 | |
| `double_click_link` | bool | `false` | true/false | 330 | 667 | |
| `enable_symbol_autoreplace` | bool | `true` | true/false | 331 | 668 | |
| `enable_md_formatting` | bool | `false` | true/false | 333 | 670 | **条件编译**：仅 `MD_AUTO_REPLACEMENT` 定义时存在；上游构建开关，Rust 侧默认不读写该键，见 §11 R-2 |
| `wrapping_indent` | int | `-14` | 整数 | 335 | 672 | |
| `auto_indent` | bool | `true` | true/false | 336 | 673 | |
| `codexec_confirm` | bool | `true` | true/false | 337 | 674 | |
| `codexec_vte` | bool | `true` | true/false | 338 | 675 | |
| `rt_show_white_spaces` | bool | `false` | true/false | 339 | 676 | |
| `pt_show_white_spaces` | bool | `true` | true/false | 340 | 677 | |
| `rt_highl_curr_line` | bool | `true` | true/false | 341 | 678 | |
| `pt_highl_curr_line` | bool | `true` | true/false | 342 | 679 | |
| `rt_highl_match_bra` | bool | `false` | true/false | 343 | 680 | |
| `pt_highl_match_bra` | bool | `true` | true/false | 344 | 681 | |
| `space_around_lines` | int | `0` | 整数 | 345 | 682 | |
| `relative_wrapped_space` | int | `50` | 整数 | 346 | 683 | |
| `h_rule` | string | `"~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~"` | 水平规则串 | 347 | 684 | `HORIZONTAL_RULE_DEFAULT` |
| `vte_shell` | string | `"/bin/bash"`（macOS `/bin/zsh`） | shell 路径 | 348 | 685 | `VTE_SHELL_DEFAULT`（`ct_const.h:66-69`） |
| `special_chars` | string | `SPECIAL_CHARS_DEFAULT`（一整串 Unicode 字符） | 字符集合 | 349 | 686 | `CtStringSplittable`；读入后按字符使用 |
| `last_special_char` | string | `""` | 单字符 | 350 | 687 | |
| `selword_chars` | string | `"_.-@"` | 字符集合 | 351 | 688 | `SELWORD_CHARS_DEFAULT` |
| `chars_listbul` | string | `"•◇▪-→⇒"` | 字符集合 | 352 | 689-692 | 长度小于默认值时回退默认（`ct_config.cc:690-692`） |
| `chars_toc` | string | `"▸•◇▪"` | 字符集合 | 353 | 693-696 | 长度小于默认值时回退默认 |
| `chars_todo` | string | `"☐☑☒"` | 字符集合 | 354 | 697-700 | 长度不等默认值时回退默认 |
| `chars_smart_dquote` | string | `"“”"` | 字符集合 | 355 | 701-704 | 长度不等默认值时回退默认 |
| `chars_smart_squote` | string | `"‘’"` | 字符集合 | 356 | 705-708 | 长度不等默认值时回退默认 |
| `latest_tag_prop` | string | `""` | 标签属性名 | 357 | 709 | |
| `latest_tag_val` | string | `""` | 标签值 | 358 | 710 | |
| `timestamp_format` | string | `"%Y/%m/%d - %H:%M"` | strftime 格式 | 359 | 711 | `TIMESTAMP_FORMAT_DEFAULT` |
| `links_underline` | bool | `true` | true/false | 360 | 712 | |
| `links_relative` | bool | `false` | true/false | 361 | 713 | |
| `weblink_custom_on` | bool | `false` | true/false | 362 | 714 | |
| `filelink_custom_on` | bool | `false` | true/false | 363 | 715 | |
| `folderlink_custom_on` | bool | `false` | true/false | 364 | 716 | |
| `weblink_custom_act` | string | `"firefox %s"`（Linux） | 命令行模板，`%s` 占位 | 365 | 717 | 平台分支，见 `ct_config.h` |
| `filelink_custom_act` | string | `"xdg-open %s"`（Linux） | 命令行模板 | 366 | 718 | 同上 |
| `folderlink_custom_act` | string | `"xdg-open %s"`（Linux） | 命令行模板 | 367 | 719 | 同上 |

### 3.4 `[codebox]` 组（9 个固定键）

| 键 | 类型 | 默认值 | 允许值/范围 | 写出证据 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| `codebox_width` | double | `500` | 数值 | 371 | 723 | |
| `codebox_height` | double | `100` | 数值 | 372 | 724 | |
| `codebox_width_pixels` | bool | `true` | true/false | 373 | 725 | 宽是否像素单位 |
| `codebox_line_num` | bool | `false` | true/false | 374 | 726 | |
| `codebox_match_bra` | bool | `true` | true/false | 375 | 727 | |
| `codebox_syn_highl` | string | `"plain-text"` | `plain-text`/语言规格 id | 376 | 728 | |
| `codebox_auto_resize_w` | bool | `false` | true/false | 377 | 729 | |
| `codebox_auto_resize_h` | bool | `true` | true/false | 378 | 730 | |
| `codebox_with_toolbar` | bool | `true` | true/false | 379 | 731 | |

### 3.5 `[table]` 组（4 个固定键）

| 键 | 类型 | 默认值 | 允许值/范围 | 写出证据 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| `table_rows` | int | `3` | 正整数 | 383 | 735 | |
| `table_columns` | int | `3` | 正整数 | 384 | 736 | |
| `table_col_width` | int | `60` | 像素 | 385 | 737 | |
| `table_cells_go_light` | int | `25` | 轻重阈值 | 386 | 738 | `ADVISED_TABLE_LIGHT_HEAVY` |

### 3.6 `[fonts]` 组（5 个固定键）

| 键 | 类型 | 默认值 | 允许值/范围 | 写出证据 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| `rt_font` | string | `"Sans 11"` | Pango 字体描述 | 390 | 742 | `FONT_RT_DEFAULT` |
| `pt_font` | string | `"Sans 11"` | 字体描述 | 391 | 743 | `FONT_PT_DEFAULT` |
| `tree_font` | string | `"Sans 10"` | 字体描述 | 392 | 744 | `FONT_TREE_DEFAULT` |
| `code_font` | string | `"Monospace 11"` | 字体描述 | 393 | 745 | `FONT_CODE_DEFAULT` |
| `vte_font` | string | `"Monospace 10"` | 字体描述 | 394 | 746 | `FONT_VTE_DEFAULT` |

> 未持久化的字体相关内存成员（`rtResetFontSize`/`ptResetFontSize`/`treeResetFontSize`/`codeResetFontSize`/`msResetFontSize`/`fallbackFontFamily`）上游不写入 `config.cfg`，Rust 侧不得新增对应键（§3.15）。

### 3.7 `[colors]` 组（19 个字面量键 + 16 个用户样式循环键）

| 键 | 类型 | 默认值 | 允许值/范围 | 写出证据 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| `tt_def_fg` | string | `#0b0c0c` | 颜色 hex | 398 | 750 | `TREE_TEXT_LIGHT_FG` |
| `tt_def_bg` | string | `#e0e0e0` | 颜色 hex | 399 | 751 | `TREE_TEXT_LIGHT_BG` |
| `tt_sel_fg` | string | `#e0e0e0` | 颜色 hex | 400 | 752 | |
| `tt_sel_bg` | string | `#5294e2` | 颜色 hex | 401 | 753 | `TREE_TEXT_SEL_BG` |
| `scalable_h1` | string | `1728;;;0;0;0` | 可缩放标签序列化串 | 402 | 755-756 | 格式见 §3.8 |
| `scalable_h2` | string | `1440;;;0;0;0` | 同上 | 403 | 757-758 | |
| `scalable_h3` | string | `1200;;;0;0;0` | 同上 | 404 | 759-760 | |
| `scalable_h4` | string | `1150;;;0;0;0` | 同上 | 405 | 761-762 | |
| `scalable_h5` | string | `1100;;;0;0;0` | 同上 | 406 | 763-764 | |
| `scalable_h6` | string | `1050;;;0;0;0` | 同上 | 407 | 765-766 | |
| `scalable_small` | string | `833;;;0;0;0` | 同上 | 408 | 767-768 | |
| `monospace_fg` | string | `#e0e0e0` | 颜色 hex | 409 | 769 | `DEFAULT_MONOSPACE_FG` |
| `monospace_bg` | string | `""` | 颜色 hex | 410 | 770 | 默认 `DEFAULT_MONOSPACE_BG=#7f7f7f` 未持久化 |
| `ms_dedic_font` | bool | `false` | true/false | 411 | 771 | |
| `monospace_font` | string | `"Monospace 11"` | 字体描述 | 412 | 772 | `FONT_MS_DEFAULT` |
| `col_link_webs` | string | `#00008989ffff` | 颜色 hex | 413 | 773 | `COLOR_48_LINK_WEBS` |
| `col_link_node` | string | `#071c838e071c` | 颜色 hex | 414 | 774 | `COLOR_48_LINK_NODE` |
| `col_link_file` | string | `#8b8b69691414` | 颜色 hex | 415 | 775 | `COLOR_48_LINK_FILE` |
| `col_link_fold` | string | `#7f7f7f7f7f7f` | 颜色 hex | 416 | 776 | `COLOR_48_LINK_FOLD` |

**用户样式循环键（`style_<n>_*`，`n=1..2`，`NUM_USER_STYLES=2`，`TAG_STYLE_PREFIX="style_"`，`ct_const.h:143`；写出 `ct_config.cc:417-427`，读入 `777-787`）**：每个样式 8 个字符串键，共 16 个：

| 键后缀 | 含义 | 默认值（样式 1 / 样式 2） |
| --- | --- | --- |
| `_text_fg` | 正文前景 | `#ffffff` / `#000000` |
| `_text_bg` | 正文背景 | `#000000` / `#ffffff` |
| `_sel_fg` | 选区前景 | `#ffffff` / `#ffffff` |
| `_sel_bg` | 选区背景 | `#0088ff` / `#43ace8` |
| `_cusor` | 光标色（**注意上游拼写即 `cusor`，键名不可改正**） | `#ffffff` / `#000000` |
| `_curr_line_bg` | 当前行背景 | `#003b70` / `#eef6ff` |
| `_linenum_fg` | 行号前景 | `#777777` / `#000000` |
| `_linenum_bg` | 行号背景 | `#000d1a` / `#d6d2d0` |

### 3.8 可缩放标签（`scalable_h1..h6`/`scalable_small`）序列化格式

- 结构：`scale;foreground;background;bold;italic;underline`，分号 `;` 拼接（`CtScalableTag::serialise`，`ct_types.h:217-222`）。
- `scale` 为千分比整数（`round(scale*1000)`）；`bold/italic/underline` 为 `0/1`。
- 读入：若旧值含 `.` 或 `,`（历史 double 缩放，locale 不安全），回退默认值（`ct_types.h:187-189`）；其余按 `;` 拆分，缺省字段留空/默认。
- 示例默认 `1728;;;0;0;0`：scale=1.728，前景/背景空，粗/斜/下划线=0。

### 3.9 `[misc]` 组（23 个固定键）

| 键 | 类型 | 默认值 | 允许值/范围 | 写出证据 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| `toolbar_ui_list` | string | `TOOLBAR_VEC_DEFAULT`（逗号分隔工具项序列） | 工具项 id 列表 | 431 | 791 | 默认串见 `ct_const.h:261-276` |
| `systray` | bool | `false` | true/false | 432 | 792 | pygtk2 兼容：旧会话读入后被强制 false（`ct_config.cc:794-798`） |
| `start_on_systray` | bool | `false` | true/false | 433 | 793 | 同上 |
| `autosave_on` | bool | `true` | true/false | 434 | 799 | |
| `autosave_val` | int | `1` | 分钟数 | 435 | 800 | |
| `bookm_top_menu` | bool | `true` | true/false | 436 | 801 | |
| `tree_tooltips` | bool | `true` | true/false | 437 | 802 | |
| `menus_tooltips` | bool | `true` | true/false | 438 | 803 | |
| `toolbar_tooltips` | bool | `true` | true/false | 439 | 804 | |
| `check_version` | bool | `false` | true/false | 440 | 805 | |
| `word_cnt` | bool | `true` | true/false | 441 | 806 | |
| `reload_doc_last` | bool | `true` | true/false | 442 | 807 | |
| `recent_docs` | bool | `true` | true/false | 443 | 808 | |
| `show_start_dialog` | bool | `true` | true/false | 444 | 809 | |
| `win_title_doc_dir` | bool | `true` | true/false | 445 | 810 | |
| `nn_header_full_path` | bool | `true` | true/false | 446 | 811 | |
| `mod_time_sentinel` | bool | `false` | true/false | 447 | 812 | |
| `backup_copy` | bool | `true` | true/false | 448 | 813 | |
| `backup_num` | int | `3` | 非负整数 | 449 | 814 | |
| `autosave_on_quit` | bool | `false` | true/false | 450 | 815 | |
| `enable_custom_backup_dir` | bool | `false` | true/false | 451 | 816 | |
| `custom_backup_dir` | string | `""` | 目录路径 | 452 | 817 | |
| `limit_undoable_steps` | int | `10` | 非负整数 | 453 | 818 | |

### 3.10 `[proxy]` 组（3 个固定键）

| 键 | 类型 | 默认值 | 允许值/范围 | 写出证据 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| `proxy_urlcolonport` | string | `""` | `host:port` | 457 | 822 | |
| `proxy_username` | string | `""` | 用户名 | 458 | 823 | |
| `proxy_password` | string | `""` | 密码 | 459 | 824 | |

### 3.11 `[codexec_term]` 组（1 个固定键）

| 键 | 类型 | 默认值 | 允许值/范围 | 写出证据 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- | --- | --- |
| `custom_codexec_term` | string | `""` | 终端命令/路径 | 467 | 832 | |

### 3.12 自由映射组（键名任意的字符串→字符串映射）

下列三个组上游用 `_populate_map_from_current_group` 读入、`_populate_current_group_from_map` 写出（`ct_config.cc:176-190,462-475,826-840`）：组内键名是用户/动作自定义的，不在固定键表内；解析/序列化必须原样保留任意键值对。

| 组 | 上游内存成员 | 写出证据 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- |
| `keyboard` | `customKbShortcuts` | 463 | 828 | 快捷键映射；键名=动作名，值=快捷键串 |
| `codexec_type` | `customCodexecType` | 471 | 836 | 按类型代码执行器映射 |
| `codexec_ext` | `customCodexecExt` | 475 | 840 | 按扩展名代码执行器映射 |

### 3.13 动态索引键模式（`[state]`）

最近文档与最近搜索/替换按索引写入，索引从 0 起，缺失即停止读入（`ct_config.cc:205-243,495-534`）：

| 键模式 | 类型 | 含义 | 上限 | 写出证据 | 读入证据 |
| --- | --- | --- | --- | --- | --- |
| `doc_<N>` | string | 最近文档路径（已规范化） | 10 | 208-209 | 496-502 |
| `visit_<N>` | string | 已访问节点串 | 跟随 `doc_N` | 212-213 | 507-508 |
| `expcol_<N>` | string | 展开/折叠串 | 跟随 `doc_N` | 214-215 | 509-510 |
| `nodep_<N>` | string | 节点路径 | 跟随 `doc_N` | 216-217 | 505-506 |
| `curs_<N>` | int | 光标位置 | 跟随 `doc_N` | 218-219 | 511-512 |
| `vscr_<N>` | int | 垂直滚动位置 | 跟随 `doc_N` | 220-221 | 513-514 |
| `search_<N>` | string | 最近搜索串 | 10 | 231-232 | 519-526 |
| `replace_<N>` | string | 最近替换串 | 10 | 239-240 | 527-534 |

### 3.14 历史 / pygtk2 兼容别名键（只读，不写出）

以下键仅在上游读入侧出现，用于兼容旧 pygtk2 配置；当前写出侧不再生成。Rust 解析器必须能识别并不丢失这些键，但类型化模型不要求回填到新成员；未知键保留策略兜底即可。

| 组 | 别名键 | 原承载成员 | 读入证据 | 备注 |
| --- | --- | --- | --- | --- |
| `state` | `file_name` | 最近文档文件名（与 `file_dir` 拼路径） | 485 | pygtk2 旧格式 |
| `state` | `file_dir` | 最近文档目录 | 486 | 同上 |
| `state` | `node_path` | 最近文档节点路径（空格→冒号替换） | 551-552 | pygtk2 旧格式 |
| `state` | `cursor_position` | 最近文档光标位置 | 553 | pygtk2 旧格式 |
| `tree` | `expanded_collapsed_string` | 最近文档展开/折叠串 | 595-596 | pygtk2 旧格式 |
| `tree` | `expcollnam1..3` | 文档名（匹配最近文档） | 599-601 | pygtk2 旧格式 |
| `tree` | `expcollstr1..3` | 展开/折叠串 | 605-606 | 同上 |
| `tree` | `expcollsel1..3` | 节点路径 | 607-609 | 同上 |
| `tree` | `expcollcur1..3` | 光标位置 | 610-611 | 同上 |

### 3.15 上游未持久化的内存成员（禁止新增配置键）

`ct_config.h` 中下列成员不进入 `config.cfg`，Rust 侧不得为其新增键：`rtResetFontSize`、`ptResetFontSize`、`treeResetFontSize`、`codeResetFontSize`、`msResetFontSize`、`fallbackFontFamily`、`recentDocsRestore`（映射，键为路径，随 `doc_N` 系列落盘）、`coloursUserPalette`（随 `colours_user` 落盘）。

---

## 4. `print.cfg` 键表（GTK Page Setup + Print Settings）

### 4.1 上游读写行为

- 加载：`CtPrint` 构造时若 `print.cfg` 存在，分别用 `GtkPageSetup::load_from_key_file`、`GtkPrintSettings::load_from_key_file` 读取，各自包 `try/catch KeyFileError`；页面设置加载失败回退默认 A4（`ct_export2pdf.cc:527-555`）。
- 写出：页面设置对话框关闭后，`GtkPageSetup::save_to_key_file` + `GtkPrintSettings::save_to_key_file` 写入 `print.cfg`（`ct_export2pdf.cc:561-575`）。
- CherryTree 源码本身**不解释** `print.cfg` 内任何具体键；键名/语义由 GTK 定义。T2.6 只保证 GKeyFile 容器级往返：未知键、注释、顺序保留，写出后 GTK/原版能重读。

### 4.2 已知分组与代表键（`[K]` GTK 3.24 源码）

| 组名 | 来源 | 代表键（类型） |
| --- | --- | --- |
| `Page Setup` | `gtkpagesetup.c:77` `KEYFILE_GROUP_NAME` | `MarginTop`/`MarginBottom`/`MarginLeft`/`MarginRight`（double，mm）；`Width`/`Height`（double，自定义纸张）；`Name`/`PPDName`/`DisplayName`（纸张标识）；`Orientation`（字符串） |
| `Print Settings` | `gtkprintsettings.c:69` `KEYFILE_GROUP_NAME` | 打印设置键值对，常见：`printer`、`orientation`、`paper-format`、`paper-width`、`paper-height`、`default-source`、`print-quality`、`resolution`、`use-color`、`duplex`、`number-of-copies`、`collate`、`reverse`、`page-set`、`scale`、`n-up`、`n-up-layout`、`output-bin`、`media-type`、`dithering` 等；键名集合以 GTK `GTK_PRINT_SETTINGS_*` 常量为准 |

> 纸张键 `Width/Height/Name/PPDName/DisplayName` 见 `gtkpapersize.c:991-1010`；`Orientation` 见 `gtkpagesetup.c:686-691`。
> Rust 侧**不**对上述键做类型化解释；T5.x 打印功能若需要，再另立规格扩展 `PrintConfigFile` 访问器。

### 4.3 缺失/非法值行为

- 文件缺失：页面设置回退 `iso_a4`；打印设置用空默认（`ct_export2pdf.cc:552-555`）。
- 组/键解析失败：各自独立 try/catch，不连带失败；Rust 容器层不把 GTK 语义错误上抛为硬错误，保留原始键值即可。

---

## 5. 缺失 / 非法值行为总览（对齐上游 getter 语义）

| 场景 | 上游行为 | Rust 实现口径 |
| --- | --- | --- |
| 键缺失 | 成员保留 `ct_config.h` 默认值；读入侧 `_populate_*` 返回 `false` 不覆盖 | 类型化 getter 缺键返回调用方传入的默认值；不抛错 |
| 键存在但类型非法（bool/int/double） | 捕获 `KeyFileError`，记录错误日志，成员保留默认值（`ct_config.cc:192-199`） | 类型化访问器抛 `InvalidValue`；原始 `get_raw` 仍可读到原始串；不静默改写 |
| bool 为 pygtk2 串 `True/False` | GLib 判非法后，上游按原始串 `== "True"` 判定（`ct_config.cc:146-155`） | `get_bool_or` 复刻：GLib 口径 `true/1/false/0`；非法时再按原始串（去空白）== `"True"` → 真，否则默认 |
| 未知键/未知组 | 保留在 `GKeyFile` 中；模型不读 | 全部保留，写出不丢 |
| 注释 | 上游默认丢弃（`load_from_file` 无 KEEP_COMMENTS） | 本实现保留（§2.7 增强） |
| 文件缺失 | warning，`_initLoadFromFileOk=false`，全默认 | `load` 返回空配置（`Ok(empty)`）；调用方需感知缺失可自行判文件存在性 |
| 文件不可读/权限不足 | `load_from_file` 抛错，记录日志，返回 false | 抛 `Io` |
| 非 UTF-8 | GLib 用 `g_utf8_make_valid` 兜底 | 报 `Parse`（非法 UTF-8），不静默修复 |
| 组外键值对 | GLib 报 `GROUP_NOT_FOUND` | 报 `GroupNotFound`/`Parse` |
| 重复键 | 映射后值为准 | 同 GLib：后者覆盖，序列化不重复 |

---

## 6. 冻结 Rust API（B 阶段实现契约）

### 6.1 模块与导出

- 文件：`crates/ct-storage/src/config.rs`（可拆 `config/` 子模块）；`crates/ct-storage/src/lib.rs` 仅新增 `pub mod config;`。
- 公开类型位于 `ct_storage::config`；不向 `ct-core` 反向依赖。
- 不引入新依赖；不使用 `unsafe`（`#![forbid(unsafe_code)]` 守卫保持）。

### 6.2 错误类型 `ConfigError`

```rust
//! crates/ct-storage/src/config.rs（接口冻结，实现细节可调整）

use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;

/// 配置文件读写错误。满足 `Display + Error + Send + Sync + 'static`；
/// 不通过 panic 暴露输入问题。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    /// 文件 IO 失败（读/写/重命名/同步）。
    #[error("config io error: {source}")]
    Io {
        /// 原始 IO 错误（`Arc` 以满足 Clone/Send/Sync）。
        #[source]
        source: Arc<std::io::Error>,
    },

    /// 物理格式解析错误（组外键、非法组名/键名、非法转义、行尾裸反斜杠等）。
    #[error("config parse error at line {line:?}: {message}")]
    Parse {
        /// 1-based 行号；无法定位时为 `None`。
        line: Option<u32>,
        message: String,
    },

    /// 类型化读取时原始值无法解析为目标类型。
    #[error("invalid value for [{group}]{key}: {raw:?} expected {expected}")]
    InvalidValue {
        group: String,
        key: String,
        raw: String,
        expected: ValueKind,
    },

    /// 引用的组不存在。
    #[error("config group not found: {0:?}")]
    GroupNotFound(String),

    /// 引用的键不存在。
    #[error("config key not found: [{group}]{key}")]
    KeyNotFound { group: String, key: String },

    /// 组名非法。
    #[error("invalid config group name: {0:?}")]
    InvalidGroupName(String),

    /// 键名非法。
    #[error("invalid config key name: {0:?}")]
    InvalidKeyName(String),

    /// 路径父目录不存在等保存前置条件不满足。
    #[error("config save path invalid: {path}: {message}")]
    InvalidSavePath { path: PathBuf, message: String },
}

/// 类型化访问目标类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Bool,
    Int,
    Double,
    String,
    StringList,
}
```

> 错误构造：`Io` 用 `Arc::new(io_err)` 包装；`Parse`/`InvalidValue` 携带定位信息。所有变体 `Clone + Eq`；错误消息面向调用方可诊断，不泄漏内部路径以外的敏感信息。

### 6.3 通用容器 `KeyValueConfig`

容器承载 GKeyFile 原始模型（值已反转义为内存串；组/键顺序保留；未知键与注释保留）。`ConfigFile`/`PrintConfigFile` 均包装它。

```rust
pub struct KeyValueConfig {
    // 内部用 Vec 保序（不引入 BTreeMap/IndexMap 新依赖）：
    // groups: Vec<GroupEntry>，GroupEntry { name, keys: Vec<KeyValueEntry>, leading_comments, ... }
}

impl KeyValueConfig {
    // ---- 解析 / 序列化 ----
    pub fn parse_str(s: &str) -> Result<Self, ConfigError>;
    pub fn parse_bytes(b: &[u8]) -> Result<Self, ConfigError>;
    pub fn to_string(&self) -> String;

    // ---- 文件加载 / 原子保存 ----
    pub fn load(path: &std::path::Path) -> Result<Self, ConfigError>;
    pub fn save_atomic(&self, path: &std::path::Path) -> Result<(), ConfigError>;

    // ---- 原始键值访问（未知键保留） ----
    pub fn groups(&self) -> impl Iterator<Item = &str>;
    pub fn keys(&self, group: &str) -> Result<impl Iterator<Item = &str>, ConfigError>;
    pub fn get_raw(&self, group: &str, key: &str) -> Option<&str>;
    pub fn set_raw(&mut self, group: &str, key: &str, value: &str);
    pub fn remove_raw(&mut self, group: &str, key: &str) -> Result<bool, ConfigError>;

    // ---- 类型化访问（缺键返回默认；非法值抛 InvalidValue） ----
    pub fn get_bool_or(&self, group: &str, key: &str, default: bool) -> bool;
    pub fn set_bool(&mut self, group: &str, key: &str, value: bool);
    pub fn get_int_or(&self, group: &str, key: &str, default: i64) -> i64;
    pub fn set_int(&mut self, group: &str, key: &str, value: i64);
    pub fn get_double_or(&self, group: &str, key: &str, default: f64) -> f64;
    pub fn set_double(&mut self, group: &str, key: &str, value: f64);
    pub fn get_string(&self, group: &str, key: &str) -> Option<&str>;
    pub fn set_string(&mut self, group: &str, key: &str, value: &str);
    pub fn get_string_list(&self, group: &str, key: &str) -> Result<Vec<String>, ConfigError>;
    pub fn set_string_list(&mut self, group: &str, key: &str, values: &[String]);
}
```

行为约束：

- `get_bool_or` 布尔口径：`true/1` → 真，`false/0` → 假；非法值按 pygtk2 兼容：去空白后 `== "True"` → 真，否则回退默认（§5）。
- `get_int_or`：十进制 `strtol` 口径，允许前导符号、尾随空白；越界/非数字抛 `InvalidValue`。
- `get_double_or`：`g_ascii_strtod` 口径；空值/尾随非法字符抛 `InvalidValue`。
- `get_string_list`：分隔符 `;`，分隔符在值内须转义；`set_string_list` 写出时转义分隔符。
- `set_raw`/`set_*`：键不存在则追加到组末尾；组不存在则新建组追加。
- 所有访问器不修改未引用的未知键；`remove_raw` 仅删除指定键。

### 6.4 类型化外壳 `ConfigFile` / `PrintConfigFile`

```rust
/// `config.cfg` 类型化外壳。
pub struct ConfigFile(KeyValueConfig);

impl ConfigFile {
    pub fn parse_str(s: &str) -> Result<Self, ConfigError>;
    pub fn parse_bytes(b: &[u8]) -> Result<Self, ConfigError>;
    pub fn to_string(&self) -> String;
    pub fn load(path: &std::path::Path) -> Result<Self, ConfigError>;
    pub fn save_atomic(&self, path: &std::path::Path) -> Result<(), ConfigError>;

    // 透传原始/类型化访问（委托内部 KeyValueConfig）：
    pub fn raw(&self) -> &KeyValueConfig;
    pub fn raw_mut(&mut self) -> &mut KeyValueConfig;

    // 按 §3 键表提供的便捷访问器（B 阶段按需补全；命名对齐上游成员语义）：
    // 例：`toolbar_visible()` / `set_toolbar_visible(bool)`、`pick_dir_import()` / ...
    // 具体方法清单以 §3 注册表为准；新增 inherent 方法不破坏既有 API。
}

/// `print.cfg` 外壳。T2.6 仅容器级往返；GTK 参数类型化访问推迟到 T5.x。
pub struct PrintConfigFile(KeyValueConfig);

impl PrintConfigFile {
    pub fn parse_str(s: &str) -> Result<Self, ConfigError>;
    pub fn parse_bytes(b: &[u8]) -> Result<Self, ConfigError>;
    pub fn to_string(&self) -> String;
    pub fn load(path: &std::path::Path) -> Result<Self, ConfigError>;
    pub fn save_atomic(&self, path: &std::path::Path) -> Result<(), ConfigError>;
    pub fn raw(&self) -> &KeyValueConfig;
    pub fn raw_mut(&mut self) -> &mut KeyValueConfig;
}
```

> 类型化便捷访问器冻结口径：§3 注册表（组/键/类型/默认值/合法值）是 B 生成或补全访问器的唯一依据；键名必须与上游一致（含 `style_*_cusor` 拼写，§3.7）。T4.1/T6.1 需要的成员访问器随使用点补齐，不在本规格预生成 172 个方法。

### 6.5 原子保存契约

`save_atomic` 必须满足（对齐上游 `write_to_file` + `move_from_tmp` 的意图，`ct_config.cc:121-136,73-80`）：

1. 临时文件与目标同目录，命名 `<target>.tmp`（上游即 `config.cfg.tmp`，`ct_config.cc:43`）；
2. 写入全部字节后 `flush` + `fsync`；
3. `rename` 覆盖目标文件；成功后清理临时文件；
4. 任一步失败：删除临时文件，**原文件保持不变**，返回对应 `Io`/`InvalidSavePath`；
5. 不要求 fsync 目录（与上游一致；如 B 实现目录 fsync，属增强，需在报告注明）；
6. 父目录不存在时返回 `InvalidSavePath`；不在保存路径内创建多级目录（目录定位属调用方）。

> 上游自身把配置写到 `.tmp`，下次启动 `move_from_tmp` 才重命名；本实现 `save_atomic` 在保存调用内完成 rename，失败不留半截文件。

### 6.6 并发与 panic 口径

- 类型均为 `'static`、`Send + Sync`；内部无共享可变全局状态。
- 所有输入路径（字符串/字节/路径）不得触发 `unwrap`/`expect`/索引越界；解析失败走 `ConfigError`，不 panic。
- 不读环境变量、不访问用户主目录、不联网、不做时间/进程副作用（纯解析/序列化 + 显式路径 IO）。

---

## 7. 原版互读验证方案（oracle）

### 7.1 验证目标

1. Rust 写出的 `config.cfg` 能被原版 CherryTree 正常加载（无解析错误、无非法值报错）；
2. Rust 写出的 `print.cfg` 能被原版 GTK 页面设置/打印设置读取（容器级往返）；
3. 原版再保存后键值不丢（配合单元测试 roundtrip）。

### 7.2 环境与命令（可复现）

前置：oracle 二进制缺失时先 `bash scripts/oracle/build.sh`（依赖清单见该脚本；基线 `1d4923ea`）。运行封装：`scripts/oracle/cherrytree.sh`（`xvfb-run` 兜底）。

```bash
export PATH="$HOME/.cargo/bin:$PATH"
TMP=$(mktemp -d)
export HOME="$TMP"
mkdir -p "$TMP/.config/cherrytree"
# 1) 放入 Rust 写出的 config.cfg / print.cfg（由 B 测试或临时工具生成）
cp /path/to/rust-written/config.cfg  "$TMP/.config/cherrytree/config.cfg"
cp /path/to/rust-written/print.cfg   "$TMP/.config/cherrytree/print.cfg"

# 2) 启动并触发配置加载（版本号 / 文档导出）
bash scripts/oracle/cherrytree.sh --version
bash scripts/oracle/cherrytree.sh \
  --export_to_html_dir /tmp/oracle-smoke \
  crates/ct-testkit/fixtures/test_документ.ctb
```

### 7.3 观察项与通过判据

- 日志不出现 `cannot be interpreted` / `KeyFileError` / `invalid value` / `parse` 类错误；
- 配置加载日志为 `config.cfg parsed`（而非 `config.cfg missing` 之外的报错；缺失本身在空配置用例允许）；
- 退出码 0；导出产物正常生成；
- `print.cfg` 场景：页面设置加载不抛错（GTK 内部 try/catch 兜底），无崩溃。

### 7.4 替代证据（CLI 无配置 dump 命令时）

原版 CLI 选项（`ct_app.cc:879-892`）：`--version/-V`、`--node-id/-i`、`--duplicate`、`--name`、`--node/-n`、`--anchor/-a`、`--export_to_html_dir/-x`、`--export_to_txt_dir/-t`、`--export_to_pdf_dir/-p`、`--export_overwrite/-w`、`--export_single_file/-s`、`--password/-P`、`--new_window/-N`、`--secondary_session/-S`；**没有**读取/回显配置文件的子命令。因此：

- 若 GUI/headless 运行无法直接断言具体键值生效，以以下替代证据补足：
  1. 上游源码对照：本规格 §3 键表与 `ct_config.cc` 写出/读入逐键对齐；
  2. GLib 行为对照：解析/转义规则与本机 GLib 2.72.4 探针实测一致（附录 A）；
  3. 单元 roundtrip：Rust 解析 Rust 写出文件模型相等；未知键/注释/顺序保留；
  4. 上游用户既有配置样本（如 B 阶段能从实测环境取得）作为固定测试向量。
- 残余风险见 §11。

---

## 8. 测试矩阵（B 阶段实现，单测命名 `config_*`）

| # | 类别 | 用例 | 预期 | 覆盖 |
| --- | --- | --- | --- | --- |
| 1 | 键表驱动 | §3 每个固定键：默认值解析、非默认值解析、写回 roundtrip | 模型往返相等；键名/类型一致 | §3.1–3.11 |
| 2 | 键表驱动 | 每个 bool/int/double 键注入非法值（`abc`、`True`、空串、越界） | 类型化 getter 抛 `InvalidValue`；`get_raw` 保留原串 | §5 |
| 3 | 键表驱动 | 用户样式 16 键 `style_1..2_*` 全量解析/写回；校验 `cusor` 拼写键名不丢 | 16 键往返相等 | §3.7 |
| 4 | 动态索引 | `doc_N/search_N/replace_N` 等 8 模式按索引 roundtrip；缺失即停读 | 索引键不串位；上限 10 | §3.13 |
| 5 | 映射组 | `keyboard`/`codexec_type`/`codexec_ext` 任意键名（含空格/`-`/`.`）保留与写回 | 未知键不丢 | §3.12 |
| 6 | 注释/空行/未知 | 注释行、空行、未知组、未知键混入；解析后再序列化 | 全部保留；顺序不变；注释归属合理 | §2.7 |
| 7 | 转义 | 注入 `\n \t \r \\ \s \; \,` 与前导空格、中文/俄文/希腊文；往返 | 反转义/再转义与 GLib 一致；UTF-8 不损坏 | §2.5/2.6 |
| 8 | 内联注释 | `key=value # comment` | 值含 `#` 后整段，不被当注释剥离 | §2.3 |
| 9 | 边界 | 空文件、空组、只有注释、组外键、非法组名/键名、行尾裸 `\`、未知转义 | 报 `Parse`/`InvalidGroupName`/`InvalidKeyName`；不 panic | §2.2/2.6/§5 |
| 10 | 文件缺失 | `load` 指向不存在路径 | `Ok(empty)`，不报错 | §5 |
| 11 | 非法文件 | 不可读路径/权限不足/非 UTF-8 | 抛 `Io`/`Parse` | §5 |
| 12 | 原子失败 | 保存到只读目录/不可写路径；模拟临时文件写失败 | 临时文件被清理；原文件不变；返回 `Io`/`InvalidSavePath` | §6.5 |
| 13 | 往返相等 | 解析 Rust 序列化字节再解析，模型深比较相等；未知键集合相等 | 两次解析模型相等 | §2.7 |
| 14 | 上游样本 | 若取得真实 `config.cfg`/`print.cfg` 样本，固定为测试向量全键比对 | 不丢键、不损坏转义 | §7.4 |
| 15 | oracle 冒烟 | 临时 `HOME`/`XDG_CONFIG_HOME` 放入 Rust 写出文件，跑 `--version` + 文档导出 | exit 0；无配置解析错误 | §7 |
| 16 | `print.cfg` | GTK 两组（`Page Setup`/`Print Settings`）样本往返；未知打印键保留 | 容器级往返相等；不做 GTK 类型化解释 | §4 |

验收命令（T2.6 退出码 0）：

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
cargo test -p ct-storage config --offline --locked
cargo test -p ct-storage --offline --locked
bash scripts/check.sh
```

---

## 9. 给 B 的实现分步建议

1. **对齐冻结口径**：读本规格 §2/§3/§6；确认 §3 注册表与上游 `ct_config.cc` 行号无出入；`lib.rs` 仅加 `pub mod config;`。
2. **容器模型**：先实现 `KeyValueConfig` 的解析/序列化（保序 Vec、原始值反转义），再补类型化 getter/setter 与错误类型；注释保留作为容器属性。
3. **键表注册表**：把 §3 固化为 Rust 常量（组/键/类型/默认值/备注），供类型化访问器与测试矩阵复用；`style_*_cusor` 拼写原样保留。
4. **原子保存**：实现同目录临时文件 + flush/fsync + rename + 失败清理；按 §6.5 自检原文件不变。
5. **单测**：按 §8 矩阵逐项落地，命名 `config_*`；先覆盖键表驱动与 roundtrip，再补边界/原子失败/oracle 冒烟。
6. **互读验证**：按 §7 准备临时 HOME 跑 oracle；命令/输出/退出码记入 `reports/verify-T2.6.md`。
7. **交付**：`handoff/T2.6.md`、`reports/T2.6.md`、`reports/verify-T2.6.md`；提交信息英文；未经指令不 push（任务卡流程为准）。

## 10. 给 C 的独立审查要点

1. **依赖与边界**：未引入 glib/gtk/`rust-ini` 等新依赖；未改 fixtures/门禁/其他 crate；无 `unsafe`；`ct-storage` 不反向依赖 `ct-core` 以外的内部 crate。
2. **格式等价**：解析/转义/反转义与 GLib 2.72.4 行为一致（对照附录 A 探针）；bool 仅 `true/1/false/0` + pygtk2 `True` 兼容；int/double 解析口径对齐 §5；未知转义上抛不静默。
3. **键表完整性**：§3 固定键、动态索引、映射组、用户样式 16 键无遗漏；键名与上游逐字一致（含 `cusor`）；未持久化成员未被新增键（§3.15）。
4. **保留语义**：未知键/未知组/注释/顺序在解析—写回后不丢；类型化访问器不删除未引用键。
5. **原子保存**：临时文件同目录、fsync、rename；失败清理、原文件不变；不留半截文件；父目录缺失报 `InvalidSavePath`。
6. **错误口径**：`ConfigError: Send + Sync + 'static`；无 `unwrap/expect` 越界；缺键返回默认而非抛错；非法值走 `InvalidValue`。
7. **配置定位**：`ct-storage` 不读环境变量/不拼主目录；路径由调用方传入；定位规则仅记录在 §1/§6 供 T4.1/CLI 使用。
8. **`print.cfg`**：容器级往返，未擅自实现 GTK 打印参数解析；未知打印键保留。
9. **互读证据**：oracle 冒烟命令可复现；替代证据（源码/GLib 探针/roundtrip）与残余风险在 verify 报告登记。

---

## 11. 风险与未决项

| 编号 | 风险/未决项 | 等级 | 处置 |
| --- | --- | --- | --- |
| R-1 | 上游 `config.cfg` 重写时丢弃注释；本实现保留注释属增强。若未来与上游产出逐字节比对（D1 语义等价下不要求），注释位置差异需登记 known-diffs | 低 | 接受语义等价；如出现字节比对需求，由 A0 决策 |
| R-2 | `enable_md_formatting` 为 `MD_AUTO_REPLACEMENT` 条件编译键；上游构建默认是否启用需以实际 oracle 构建为准。Rust 侧默认不读写该键 | 中 | B 阶段核对 oracle 构建开关；若启用，补该键访问器与测试 |
| R-3 | 平台默认差异（`menubar_in_titlebar`、`object_click_no_sel`、`weblink/filelink/folderlink_custom_act`、`vte_shell`）在 Windows/macOS 不同；本期 Linux GA（D2/D3） | 低 | 规格仅列 Linux 口径；其他平台留后续 |
| R-4 | CLI 无配置 dump 命令，GUI 行为键头less 无法直接断言生效；互读验证依赖源码对照 + GLib 探针 + roundtrip | 中 | verify 报告如实记录残余风险；T4.1 接入 UI 后补行为级冒烟 |
| R-5 | `colours_user` 用 `:` 分隔，非 GKeyFile 列表；若用户值含 `:`，按字符串原样保留，拆分语义对齐上游 `str::split`（空段跳过） | 低 | 按 §3.1 备注实现；测试覆盖含 `:` 样例 |
| R-6 | GLib 对非 UTF-8 有 `g_utf8_make_valid` 兜底；本实现选择报 `Parse`，比上游更严格。损坏配置在 Rust 侧打不开（上游可能 sanitize 后打开） | 低 | 接受读侧收紧；如后续需要编码恢复，另立任务（对齐 KD-03 口径） |
| R-7 | `print.cfg` GTK 键集合随 GTK 版本变化；T2.6 不固化打印键类型表，仅容器往返 | 低 | T5.x 打印规格需要时再扩展 `PrintConfigFile` 访问器 |
| R-8 | 本机探针基于 GLib 2.72.4；oracle 构建链接的 GLib 版本若差异较大，转义/解析边界需复核 | 低 | B 阶段核对 oracle 运行期 GLib 版本；异常行为登记 known-diffs 建议 |

## 附录 A：GLib GKeyFile 行为实测证据（本机 GLib 2.72.4）

> 探针源码与原始输出留存于 `out/` 之外的本规格证据目录（A 阶段工作区 `/tmp/ct-t26-evidence/probe/`）；以下为结论摘录，供 C 复核。

### A.1 写出转义（`g_key_file_save_to_file`）

探针构造 `GKeyFile` 写入后读原始文件字节：

- `plain=hello world`；
- `ws=\s\spadded value  `（前导两空格转义 `\s`，尾随空格原样）；
- `backslash=a\\b`；`newline=line1\nline2`；`tab=a\tb`（行首 tab 转义，非行首原样）；
- `semi=a;b;c`、`comma=a,b,c`（普通字符串不转义 `;`/`,`）；
- `uni=中文 俄文 αβγ`（UTF-8 原样）；
- `booltrue=true`、`boolfalse=false`、`int=42`、`dbl=3.5`。

### A.2 读入解析

- 布尔：`1` 接受为真；`yes` 报 `Key file contains key "tree_lines_visible2" which has a value that cannot be interpreted.`；`True`/`False` 经 GLib 判非法（上游再按 `== "True"` 兼容）。
- 内联注释：`pick_dir_import=/home/user/doc # inline comment` 读回值为 `/home/user/doc # inline comment`（`#` 不剥离）。
- 未知键：`unknown_key=keep me` 原样保留。
- 值空白：`ws=[  padded value  ]`、`leadspace=[ x]`，前后空白保留。
- 组外键、非法转义、行尾裸反斜杠按 GLib 报 `KeyFileError`（`GROUP_NOT_FOUND`/`INVALID_VALUE`/`PARSE`）。
