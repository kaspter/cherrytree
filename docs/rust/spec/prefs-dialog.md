# T6.1 首选项对话框（全部页面）规格 v1.0

> 阶段：M6 A 阶段规格冻结（W1）。本文件只冻结纯逻辑层契约、配置键落点、写域与验收口径；
> GPUI 视图装配是 B 阶段接线，不在本规格内实现。
> 配置键全量定义、类型、默认值、允许值、GKeyFile 序列化口径一律以
> [`config-keys.md`](config-keys.md) §3 为准，本规格不重复造键表。

## 1. 范围与上游证据

### 1.1 任务目标

按上游首选项对话框（`CtPrefDlg`）的 12 个 notebook 页面，把全部可配置键映射到 Rust 纯逻辑层：
静态页面/分组/控件描述表、当前值读取、delta 写回、校验、即时生效 vs 重启分类、controller 状态。
每个控件必须能在 headless 单测中读写配置并通过校验；GPUI 装配与即时生效的窗口广播是后续接线边界。

### 1.2 上游证据（文件 + 行号）

| 证据 | 位置 |
| --- | --- |
| 12 个 notebook 页面追加顺序 | `out/oracle-src/src/ct/ct_pref_dlg.cc:80-91` |
| 12 个 `build_tab_*` 构建器声明 | `ct_pref_dlg.h:42-53` |
| 重启原因位掩码 `RESTART_REASON`（MONOSPACE/EMBFILE_SIZE/SHOW_EMBFILE_NAME/LINKS/ANCHOR_SIZE/COLOR/SCALABLE_TAGS/LANG/SHORTCUT/CODEBOX_AUTORESIZE/TREE_NODE_WRAP/DEBUG_LOG/CURSOR_BLINK/MENUBAR_IN_TITLEBAR/OVERLAY_SCROLL/MENUS_TOOLTIPS/TEXT_MARGIN） | `ct_pref_dlg.h:56-64` |
| `need_restart()` 位或累加、首次弹窗提示重启 | `ct_pref_dlg.cc:772-778` |
| 即时生效广播 `apply_for_each_window(callback)` | `ct_pref_dlg.cc:780-782`（经 `emit_app_apply_for_each_window` 到各窗口） |
| Text and Code 页 | `ct_pref_dlg_text_n_code.cc:27`（`build_tab_text_n_code`） |
| Rich Text 页 | `ct_pref_dlg_rich_text.cc:27`（`build_tab_rich_text`） |
| Format 页（可缩放标签） | `ct_pref_dlg_rich_text.cc:356`（`build_tab_format`） |
| Plain Text and Code 页 | `ct_pref_dlg_plain_text_n_code.cc`（`build_tab_plain_text_n_code`） |
| Special Characters 页 | `ct_pref_dlg_special_chars.cc`（`build_tab_special_characters`） |
| Tree Explorer 页 | `ct_pref_dlg_tree.cc`（`build_tab_tree`） |
| Theme 页 | `ct_pref_dlg_theme.cc`（`build_tab_theme`） |
| Interface / Links 页 | `ct_pref_dlg.cc`（`build_tab_interface`、`build_tab_links`） |
| Toolbar 页 | `ct_pref_dlg_toolbar.cc`（`build_tab_toolbar`） |
| Keyboard Shortcuts 页 | `ct_pref_dlg_kb_shortcuts.cc`（`build_tab_kb_shortcuts`） |
| Miscellaneous 页 | `ct_pref_dlg_misc.cc`（`build_tab_misc`） |
| `CtConfig` 成员 → 持久化键对照 | `ct_config.h:59-294`；`config-keys.md` §3 全量键表 |
| 配置读写底层契约 | `ct-storage::config::{ConfigFile, KeyValueConfig}`（`config-keys.md` §6.3/§6.4；`crates/ct-storage/src/config.rs:643-835`） |

### 1.3 现有 Rust 资产（复用，不重造）

- `crates/ct-ui/src/config.rs`：启动期少量键读取（`UiConfig`/`WindowGeometry`/`Visibility`/`Fonts`），本任务在其上扩纯逻辑模型，不改动其既有读取语义。
- `crates/ct-ui/src/theme.rs:45-68`：`Color { parse }`，颜色控件值类型复用。
- `crates/ct-ui/src/keys.rs`：`KeyBinding`/`Modifiers`/`KeyParseError`，快捷键映射控件复用。
- `crates/ct-ui/src/lib.rs`：现有 `pub mod` 清单；B 阶段仅允许新增 `pub mod prefs;`。

## 2. 页面 → 分组/键 落点映射

> 列「上游成员」为本轮从各 `ct_pref_dlg_*.cc` 取证的 `_pConfig-><member>`；列「配置组」对应
> `config-keys.md` §3 分组。成员 → 键名以 `config-keys.md` 表内「键」列为准；控件标签/分组标题
> 以各上游 `_pConfig` 回调所在 frame 文案为准，B 阶段照上游文案落地。

### 2.1 Text and Code（`ct_pref_dlg_text_n_code.cc`）

配置组：`[editor]`（`config-keys.md` §3.3）。

| 上游成员 | 控件类型要点 |
| --- | --- |
| `autoIndent` | bool |
| `cursorBlink` | bool（重启原因 `CURSOR_BLINK`） |
| `hRule` | string（规则横线字符） |
| `lineWrapping` | bool |
| `relativeWrappedSpace` | int（相对换行缩进，int 范围） |
| `scrollBeyondLastLine` | bool（上游名 `scrollBeyondLastLine`） |
| `selwordChars` | string（选词字符集） |
| `showLineNumbers` | bool |
| `spaceAroundLines` | bool |
| `spacesInsteadTabs` | bool |
| `tabsWidth` | int（≥1） |
| `textMarginLeft` | int（重启原因 `TEXT_MARGIN`） |
| `textMarginRight` | int（重启原因 `TEXT_MARGIN`） |
| `timestampFormat` | string（时间戳格式） |
| `wrappingIndent` | int（换行缩进，int 范围） |

### 2.2 Rich Text（`ct_pref_dlg_rich_text.cc`）

配置组：`[editor]`（§3.3）、`[codebox]`（§3.4）、`[colors]`（§3.7）。

| 上游成员 | 配置组 / 控件类型要点 |
| --- | --- |
| `rtHighlCurrLine` / `rtHighlMatchBra` / `rtShowWhiteSpaces` | `[editor]` bool |
| `enableSpellCheck` | `[editor]` bool；`spellCheckLang` 依赖项（LANG 重启原因） |
| `camelCaseAutoLink` / `urlAutoLink` | `[editor]` bool |
| `tripleClickParagraph` | `[editor]` bool |
| `codeboxAutoResizeW` / `codeboxAutoResizeH` | `[codebox]` int（CODEBOX_AUTORESIZE 重启原因） |
| `codeboxWithToolbar` | `[codebox]` bool |
| `embfileIconSize` / `embfileMaxSize` | `[misc]`/`[editor]` int（EMBFILE_SIZE 重启原因） |
| `embfileShowFileName` | bool（SHOW_EMBFILE_NAME 重启原因） |
| `monospaceFg` / `monospaceBg` | `[colors]` 颜色（COLOR 重启原因） |
| `objectNoSelOnClick` | `[editor]` bool |
| `scalablesTags` | 可缩放标签复合（§3.8；SCALABLE_TAGS 重启原因） |
| `tableCellsGoLight` | `[editor]` bool |
| `limitUndoableSteps` | int（撤销/重做步数上限） |
| `enableMdFormatting` | 条件编译键（R-2，`config-keys.md` §3.3 备注）；未编译进二进制时描述表不暴露该项 |

### 2.3 Format（`ct_pref_dlg_rich_text.cc:356`）

配置组：`[editor]`/可缩放标签（§3.8）。`scalablesTags` 七个标签
（`scalable_h1..h6`、`scalable_small`），每项含尺寸/前景/背景/加粗/斜体/下划线复合子项。

### 2.4 Plain Text and Code（`ct_pref_dlg_plain_text_n_code.cc`）

配置组：`[editor]`、`[codebox]`、`[codexec_term]`（§3.11）、自由映射组（§3.12）。

| 上游成员 | 控件类型要点 |
| --- | --- |
| `ptHighlCurrLine` / `ptHighlMatchBra` / `ptShowWhiteSpaces` | bool |
| `vteShell` | string（终端可执行路径） |
| `codeExecConfirm` | bool |
| `codeExecVte` | bool |
| `customCodexecTerm` | string（终端命令模板） |
| `customCodexecType` | enum（映射组 `codexec_type` 的键：`file`/`shell` 等，上游枚举口径见 `ct_config.h`） |
| `customCodexecExt` | string 映射（`codexec_ext` 组，扩展名 → 执行模板） |

### 2.5 Special Characters（`ct_pref_dlg_special_chars.cc`）

配置组：`[editor]`（§3.3）。

| 上游成员 | 控件类型要点 |
| --- | --- |
| `autoSmartQuotes` | bool |
| `charsListbul` / `charsToc` / `charsTodo` | string（项目符号/TOC/待办字符集） |
| `chars_smart_dquote` / `chars_smart_squote` | string（智能引号字符） |
| `enableSymbolAutoreplace` | bool |
| `specialChars` | string（特殊字符字符集；编辑器内可见文本） |

### 2.6 Tree Explorer（`ct_pref_dlg_tree.cc`）

配置组：`[tree]`（§3.2）。

| 上游成员 | 控件类型要点 |
| --- | --- |
| `auxIconHide` | bool |
| `cherryWrapEnabled` | bool（TREE_NODE_WRAP 重启原因） |
| `cherryWrapWidth` | int（TREE_NODE_WRAP 重启原因） |
| `defaultIconText` | enum（`nodes_icons` 口径，§3.2） |
| `multiNodeShowTitles` | bool |
| `nodesBookmExp` | bool |
| `nodesIcons` | enum（`restore_exp_coll`/`nodes_icons` 口径，§3.2） |
| `restoreExpColl` | enum |
| `treeClickExpand` | bool |
| `treeClickFocusText` | bool |
| `treeRightSide` | bool |
| `winRect` | 几何状态由窗口自身维护，不在本对话框暴露编辑控件（边界见 §6.2） |

### 2.7 Theme（`ct_pref_dlg_theme.cc`）

配置组：`[colors]`（§3.7）、风格方案选择（§3.7 方案 id）。

| 上游成员 | 控件类型要点 |
| --- | --- |
| `coStyleScheme` / `ptStyleScheme` / `rtStyleScheme` / `taStyleScheme` | enum（代码/纯文本/富文本/表格风格方案 id） |
| `ttDefFg` / `ttDefBg` / `ttSelFg` / `ttSelBg` | 颜色（当前树/标签前景背景） |
| `update_user_style` | bool（编辑用户样式前的确认开关语义） |
| `userStyleCurrentLineBg` / `userStyleCursor` / `userStyleLineNumbersBg` / `userStyleLineNumbersFg` / `userStyleSelectionBg` / `userStyleSelectionFg` / `userStyleTextBg` / `userStyleTextFg` | 16 个用户样式循环键（§3.7，`style_user_*` 动态编号） |
| `userStyleCurrentLineBg` 等以上 | 颜色控件 |

### 2.8 Interface（`ct_pref_dlg.cc` `build_tab_interface`）

配置组：`[state]`（§3.1）、`[fonts]`（§3.6）、`[misc]`（§3.9）。

| 上游成员 | 控件类型要点 |
| --- | --- |
| `rtFont` / `ptFont` / `treeFont` / `codeFont` / `vteFont` | font（`[fonts]` 五个字体描述） |
| `msDedicatedFont` | bool（`[fonts]`） |
| `monospaceFont` | font（MONOSPACE 重启原因） |
| `winTitleShowDocDir` | bool |
| `nodeNameHeaderShowFullPath` | bool |
| `bookmarksInTopMenu` | bool |
| `menubarInTitlebar` | bool（MENUBAR_IN_TITLEBAR 重启原因） |
| `wordCountOn` | bool |
| `toolbarIconSize` | int（`[state]` `toolbar_icon_size`） |
| `nodesOnNodeNameHeader` | int（`[state]` `nodes_on_node_name_header`） |
| `scrollSliderMin` | bool（`[misc]`） |
| `overlayScroll` | bool（OVERLAY_SCROLL 重启原因） |
| `treeTooltips` / `menusTooltips` / `toolbarTooltips` | bool（MENUS_TOOLTIPS 重启原因） |
| `maxMatchesInPage` | int（`[state]`） |
| `storeLatestSearches` | bool（`[state]`） |

### 2.9 Links（`ct_pref_dlg.cc` `build_tab_links`）

配置组：`[editor]`（§3.3）、`[colors]`（§3.7）。

| 上游成员 | 控件类型要点 |
| --- | --- |
| `weblinkCustomOn` / `filelinkCustomOn` / `folderlinkCustomOn` | bool |
| `weblinkCustomAct` / `filelinkCustomAct` / `folderlinkCustomAct` | enum（`link_type` 动作映射） |
| `doubleClickLink` | bool |
| `linksRelative` | bool |
| `linksUnderline` | bool（LINKS 重启原因） |
| `colLinkUrl` / `colLinkFile` / `colLinkFolder` | 颜色（COLOR/ANCHOR_SIZE 重启原因） |

### 2.10 Toolbar（`ct_pref_dlg_toolbar.cc`）

配置组：`[misc]`（§3.9）。`toolbarUiList`：工具栏条目顺序/可见性列表（`ToolbarList` 复合控件）。

### 2.11 Keyboard Shortcuts（`ct_pref_dlg_kb_shortcuts.cc`）

自由映射组 `[keyboard]`（§3.12）：命令 id → 快捷键字符串。表编辑：增删命令行、读 `keys.rs::KeyBinding` 解析、写回映射。

### 2.12 Miscellaneous（`ct_pref_dlg_misc.cc`）

配置组：`[misc]`（§3.9）、`[proxy]`（§3.10）、`[codexec_term]`（§3.11）。

| 上游成员 | 控件类型要点 |
| --- | --- |
| `autosaveOn` / `autosaveOnQuit` | bool |
| `autosaveMinutes` | int（依赖 `autosaveOn`） |
| `backupCopy` / `backupNum` | bool / int |
| `checkVersion` | bool |
| `customBackupDirOn` | bool；`customBackupDir` 目录路径（依赖 `customBackupDirOn`） |
| `embfileMFNameOnDisk` | bool |
| `modTimeSentinel` | bool |
| `proxyUrlColonPort` / `proxyUsername` / `proxyPassword` | string（`[proxy]`） |
| `reloadDocLast` | bool |
| `showStartDialog` | bool |
| `startOnSystray` / `systrayOn` | bool |
| `winRect` | 窗口几何，不在对话框编辑 |

### 2.13 覆盖边界（必须在描述表中显式排除）

- **动态索引键**（§3.13：`doc_N`/`visit_N`/`expcol_N`/`nodep_N`/`curs_N`/`vscr_N`/`search_N`/`replace_N`）：
  由状态机/最近文档/搜索历史运行期维护，不进首选项描述表。
- **历史 / pygtk2 兼容别名键**（§3.14）：只读，不回填、不暴露控件。
- **上游未持久化内存成员**（§3.15：`ResetFontSize`/`fallbackFontFamily` 等）：禁止为本任务新增配置键。
- **`[state]` 几何/面板位置键**（`win_position_*`/`win_size_*`/`hpaned_pos`/`vpaned_pos`）：
  由窗口布局在退出时写回，对话框不提供编辑控件。

## 3. 纯逻辑 API 契约（冻结，B 不得改签名/语义）

### 3.1 模块布局（B 写域）

```
crates/ct-ui/src/prefs/
  mod.rs        // 仅 re-export 下列类型
  value.rs      // PrefValue、StringRule、PrefError
  registry.rs   // PrefKind、PrefItem、PrefGroup、PrefPage、页面静态表
  model.rs      // PrefModel：ConfigFile 读取/校验/delta 写回/复位
  controller.rs // PrefController：页面导航、脏标记、重启原因位、提交/取消
```

### 3.2 值类型

```rust
/// 控件值；所有读写经此枚举走类型安全路径。
pub enum PrefValue {
    Bool(bool),
    Int(i64),
    Double(f64),
    String(String),
    Color(theme::Color),
    Font(String),
    List(Vec<String>),
    Map(Vec<(String, String)>),
}

/// 字符串类控件的校验规则（不含 GPUI 类型）。
pub enum StringRule {
    FreeText,
    FontDescription,
    DirPath,
    ExecPath,
    CharSet,
    ActionTemplate,
    RegexpTimestamp,
}
```

### 3.3 控件类型

```rust
pub enum PrefKind {
    Bool,
    Int { min: i64, max: i64 },
    Double { min: f64, max: f64 },
    Enum { options: &'static [(&'static str, &'static str)] }, // (value, label)
    String { rule: StringRule },
    Color,
    Font,
    DirPath,
    ExecPath,
    CharSet,
    ActionTemplate,
    ScalableTag,            // §3.8 复合标签
    StringMap { separator: Option<char> }, // keyboard / codexec_ext
    ToolbarList,
}
```

### 3.4 描述项

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestartFlags(u16); // 位掩码，位定义对齐上游 RESTART_REASON（§1.2）

pub struct PrefItem {
    /// 稳定项 id（`<group>.<key>`），全局唯一。
    pub id: &'static str,
    /// GKeyFile 组名（`[editor]`/`[state]`/…）。
    pub group: &'static str,
    /// 持久化键名（与 config-keys.md §3 表一致）。
    pub key: &'static str,
    /// 上游 frame 标签（去掉 `_("…")` 包装与 mnemonic `&`）。
    pub label: &'static str,
    pub kind: PrefKind,
    /// 变更后是否必须重启；不含位时即时生效。
    pub restart: RestartFlags,
    /// 仅在 `depends_on` 为真时可见（依赖项 id；None = 始终可见）。
    pub depends_on: Option<&'static str>,
    /// 控件旁提示/占位说明（可空）。
    pub hint: &'static str,
}

pub struct PrefGroup {
    pub label: &'static str,
    pub items: &'static [PrefItem],
}

pub struct PrefPage {
    pub id: &'static str,
    pub label: &'static str,
    pub groups: &'static [PrefGroup],
}
```

### 3.5 模型（读当前 ConfigFile / 写回 delta / 校验）

```rust
#[derive(Debug, thiserror::Error)]
pub enum PrefError {
    #[error("unknown preference item: {0}")]
    UnknownItem(String),
    #[error("item {0}: value out of range [{min}, {max}]")]
    OutOfRange { item: String, min: String, max: String },
    #[error("item {0}: invalid value: {1}")]
    InvalidValue(String, String),
    #[error("item {0}: parse failed: {1}")]
    Parse(String, String),
    #[error("item {0}: kind mismatch")]
    KindMismatch(String),
    #[error("item {0}: hidden by dependency")]
    HiddenByDependency(String),
}

pub struct PrefModel {
    config: ct_storage::config::ConfigFile,
}

impl PrefModel {
    /// 以现有配置文件为工作副本（adapter 从磁盘加载后传入）。
    pub fn new(config: ct_storage::config::ConfigFile) -> Self;

    /// 按描述项读当前值；缺键/非法值取 config-keys.md §3 文档默认值。
    pub fn read(&self, item: &PrefItem) -> Result<PrefValue, PrefError>;

    /// 校验并写入工作副本 delta；不触盘。校验失败不改动工作副本。
    pub fn write(&mut self, item: &PrefItem, value: PrefValue) -> Result<(), PrefError>;

    /// 校验（不改状态）；写前/提交前通用。
    pub fn validate(&self, item: &PrefItem, value: &PrefValue) -> Result<(), PrefError>;

    /// 复位：删除该键原始值，回退到默认；等价上游「Reset」。
    pub fn reset_item(&mut self, item: &PrefItem) -> Result<(), PrefError>;

    /// 描述项文档默认值（与 config-keys.md §3 表一致）。
    pub fn default_of(item: &PrefItem) -> PrefValue;

    /// 工作副本底层句柄（提交时由 adapter 调 `save_atomic`）。
    pub fn config(&self) -> &ct_storage::config::ConfigFile;
    pub fn config_mut(&mut self) -> &mut ct_storage::config::ConfigFile;
}
```

校验口径（对齐 `config-keys.md` §2.4/§2.8）：
- `Int`：文档范围内整数；`Double`：范围内浮点数。
- `Enum`：值必须在 `options` 内。
- `Color`：经 `theme::Color::parse`，失败记 `Parse`。
- `Font`：非空字符串即接受（Pango 描述合法性由视图层提示，纯逻辑不解析 Pango 语法）。
- `DirPath`/`ExecPath`：非空 UTF-8 字符串；路径存在性不在纯逻辑层校验（不做文件系统访问）。
- `CharSet`：UTF-8 字符集合；空串允许（上游空字符集语义保留）。
- 非法值：读路径保留默认（对齐上游 `_populate_*` 容错）；写路径拒绝并返回 `PrefError`。

### 3.6 Controller（导航 / 脏标记 / 重启分类 / 提交）

```rust
pub struct PrefController {
    model: PrefModel,
    pages: &'static [PrefPage],
    current_page: usize,
    dirty: std::collections::HashSet<&'static str>,
    restart_flags: RestartFlags,
}

impl PrefController {
    pub fn new(model: PrefModel) -> Self;

    /// 静态页面表（12 页，顺序对齐上游 §1.2）。
    pub fn pages() -> &'static [PrefPage];

    pub fn current_page(&self) -> &PrefPage;
    pub fn goto_page(&mut self, index: usize) -> Result<(), PrefError>;

    /// 读当前值（转发 model，附依赖可见性判定）。
    pub fn get(&self, item_id: &str) -> Result<PrefValue, PrefError>;

    /// 校验 + 写入 + 记脏 + 累加重启原因位。
    pub fn set(&mut self, item_id: &str, value: PrefValue) -> Result<(), PrefError>;

    pub fn reset_item(&mut self, item_id: &str) -> Result<(), PrefError>;

    /// 脏项 id 列表（提交后清空）。
    pub fn dirty_items(&self) -> Vec<&'static str>;

    pub fn needs_restart(&self) -> bool;
    pub fn restart_reasons(&self) -> RestartFlags;

    /// 把工作副本交付 adapter；adapter 负责 `save_atomic` 与即时生效广播。
    /// 提交后清空脏标记；重启原因由 adapter 决定是否弹窗。
    pub fn commit(self) -> Result<ct_storage::config::ConfigFile, PrefError>;

    /// 取消：丢弃工作副本（纯逻辑层不持有磁盘句柄副作用）。
    pub fn cancel(self);
}
```

### 3.7 即时生效 vs 重启分类（冻结口径）

- 描述项 `restart` 非空：该值变更进入 `restart_flags`，上游弹窗提示重启；本层不自动重启、不广播。
- `restart` 为空：即时生效候选；实际广播由 adapter 调 `apply_for_each_window` 等价路径，
  纯逻辑层只负责把值写回配置并标记 `immediate`。
- 重启原因位映射按 §1.2 `RESTART_REASON` 枚举；逐项归属见 §2 表注。
- 条件编译键（`enable_md_formatting`）在未编译进二进制时不进静态表，亦不写空键。

### 3.8 错误矩阵

| 场景 | 返回 | 行为 |
| --- | --- | --- |
| 项 id 不在静态表 | `UnknownItem` | 不改脏标记 |
| 枚举值不在 options | `InvalidValue` | 不写工作副本 |
| 整数/双精度越界 | `OutOfRange` | 不写工作副本 |
| 颜色解析失败 | `Parse` | 不写工作副本 |
| 依赖项为假时访问隐藏项 | `HiddenByDependency` | 视图层不应显示；纯逻辑层拒绝写 |
| 提交时工作副本已被外部改 | 不覆盖；`ConfigFile` 句柄由 adapter 管理 | 纯逻辑层不做合并 |
| 配置文件缺失/损坏 | 模型以默认值构造（对齐 `config-keys.md` §1 容错） | 不 panic |

## 4. 测试矩阵（headless，纯逻辑）

> 开发期只跑 `-p ct-ui` 目标测试，offline + locked；测试文件位于 `crates/ct-ui/src/prefs/**` 内联 `#[cfg(test)]` 或 `crates/ct-ui/tests/prefs_*.rs`。

| 编号 | 用例 | 判据 |
| --- | --- | --- |
| P-01 | 静态表 12 页、分组顺序与上游一致 | 页面 id/label 序列对齐 §2 |
| P-02 | 描述表覆盖 `config-keys.md` §3.1/§3.2/§3.3/§3.4/§3.6/§3.7/§3.9/§3.10/§3.11/§3.12 中暴露给对话框的全部键；§3.13/§3.14/§3.15 键零出现 | 覆盖率脚本/表核对；无重复 `(group,key)` |
| P-03 | 每个描述项 `read` 缺键返回文档默认值 | 逐类型抽样 + 全表默认值快照 |
| P-04 | `write` → `read` 往返保留值（bool/int/double/string/color/font/list/map） | 类型不变、值相等 |
| P-05 | 越界 int/double、非法 enum、非法颜色被拒且工作副本不变 | 错误类型匹配 §3.8 |
| P-06 | `reset_item` 删除原始值后 `read` 回退默认 | 底层 raw 键移除 |
| P-07 | 重启类项 `set` 后 `needs_restart()` 为真、位归属正确；即时项不置位 | 逐项比对 §2 表注 |
| P-08 | `commit` 只写出脏项；`cancel` 不产出写盘内容 | 工作副本 delta 比对 |
| P-09 | 快捷键映射 `[keyboard]`：增删映射、解析 `KeyBinding`、写回字符串 | 往返一致 |
| P-10 | `codexec_ext` 映射：扩展名 → 模板往返 | 往返一致 |
| P-11 | 可缩放标签复合：尺寸/颜色/加粗/斜体/下划线子项读写往返 | 复合结构一致 |
| P-12 | 工具栏列表条目顺序/可见性读写往返 | 列表一致 |
| P-13 | 依赖项可见性：`autosaveMinutes` 仅在 `autosaveOn` 为真时可写；`customCodexecExt` 随 `customCodexecType` 约束 | 隐藏项写返回 `HiddenByDependency` |
| P-14 | 不引用 GPUI 视图类型；无 `unsafe`；生产路径无 `unwrap/expect/panic` | 代码审查 + clippy |

## 5. GPUI 视图装配范围（B 阶段边界，本规格只划界）

- 允许 B 阶段在 `crates/ct-ui/src/prefs/` 内持有视图装配辅助（页面组/行渲染），但纯逻辑类型（§3）不得回渗 `gpui-kit` 类型。
- **禁止引入** `rfd`（文件选择对话框）、`arboard` 等新三方依赖；目录/可执行路径控件在 v1 为文本输入 + 占位提示，不接原生选择器。
- 不改动 `crates/ct-ui/src/app.rs` 既有接线语义；若必须最小接线（对话框入口挂载），
  改动须在任务卡/handoff 列明并证明最小（仅一行 `prefs::open(...)` 调用，不重构现有启动流程）。
- 视图层不在本任务交付可点击对话框；B 阶段若装配视图，以 headless 可构造为前提，不依赖 Xvfb 截图。

## 6. 写域、禁止项与验收命令

### 6.1 B 写域（严格隔离）

- 允许：`crates/ct-ui/src/prefs/**`；`crates/ct-ui/src/lib.rs`（仅新增 `pub mod prefs;`）；目标 crate 测试；本规格/任务卡/handoff/报告。
- 禁止：改 `crates/ct-core/**`、`ct-format/**`、`ct-storage/**`、`ct-editor/**`、`ct-testkit/**`；改其他 crate；改 `Cargo.toml`/`Cargo.lock`；新增三方依赖；引入 `unsafe`/`#[no_mangle]`；直连 GTK/X11/Wayland；改 fixtures/`scripts/**`/`status.json`/`known-diffs.md`/`decisions.md`/`blockers.md`。

### 6.2 验收命令（B 阶段执行，A 阶段不 cargo 编译）

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
flock /tmp/ct-cargo.lock timeout 2400s cargo test -p ct-ui --offline --locked
flock /tmp/ct-cargo.lock timeout 2400s cargo fmt --check -p ct-ui
flock /tmp/ct-cargo.lock timeout 2400s cargo clippy -p ct-ui --all-targets -- -D warnings
```

- 判据：P-01..P-14 全部通过；无 unsafe；无 panic/unwrap/expect（单测除外）；未越写域；未改 Cargo/fixtures/scripts/status/known-diffs。
- 开发期只跑 `-p ct-ui`，不跑全量 workspace、不跑 `scripts/check.sh`；禁止私有 `CARGO_TARGET_DIR`。
- clippy 排队不上时如实记录（规格/报告注明已尝试命令与环境限制），不得跳过记录。

### 6.3 未决项（B 复核回填规格）

- OBS-01：**已收口（B 实现）**。`enable_md_formatting` 为上游 `MD_AUTO_REPLACEMENT` 条件编译键；Rust 侧默认不读写该键，描述表不暴露该项（对齐 `config-keys.md` §3.3 备注与 §11 R-2）。feature 开关口径待 T4.1/构建脚本定稿后再回填。
- OBS-02：**已收口（B 实现）**。`customCodexecType` 经 `ct_config.h:290-294` 复核为 `std::map<string,string>` 自由映射组 `codexec_type`（键=类型代码，值=动作模板），**不是闭合 enum**；描述表按 `PrefKind::StringMap` 落地，不补 `Enum::options`。
- OBS-03：**已收口（B 实现）**。16 个用户样式循环键按 `config-keys.md` §3.7 复核：`style_1_*`/`style_2_*` 各 8 个，顺序 `text_fg/text_bg/sel_fg/sel_bg/cusor/curr_line_bg/linenum_fg/linenum_bg`；上游拼写 `cusor` 原样保留，键名不改。
- OBS-04：**已收口（B 实现）**。路径类控件 v1 保持文本输入 + 占位提示，未接 `rfd`/原生选择器；待 A0 批准后由 T6.2 视图层接入。
