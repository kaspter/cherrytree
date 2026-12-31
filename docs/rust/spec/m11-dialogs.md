# M11 对话框与附属功能规格（v1.0，2026-12-31 冻结）

- 里程碑：M11（计划 v3.0 §17.5）；前序：M10 已放行（`RustCT` `35426a94` / tag `m10` / `gates.M10 = passed / approved_by: AH`）；基线 `reimpl` `dccf3e90` clean。
- 目标：把 M8–M10 的**纯逻辑层**（`prefs/`、`import_export.rs`、`find_dialog.rs`、`bookmarks.rs`、`terminal_panel.rs`、`config.rs`、`state_machine.rs`、`ct-storage` 备份/配置）升级为**真实 GPUI 模态/附属对话框与可操作闭环**：通用消息/确认/输入框架、首选项 12 页、查找替换模态与全部匹配、节点属性/书签/选择节点/涉及节点/树摘要/关于、对象属性（链接/锚点/嵌入文件/LaTeX/图片/代码框/表格）、导入导出/打印页面设置/备份/首选项导入导出、树右键菜单；逐项映射 `ui-parity-matrix.md` 与 `known-diffs.md` §4.14/§4.15 的 M11 归属项；真实 GPUI 界面可见、端到端可操作、固定 1280×800 截图对照；禁止 placeholder/logic-only 冒充；完整门禁与独立 C/AV 复核；**不新增三方依赖**。

## 1. 范围与不做

**做（M11）**：

1. **通用对话框框架**（`crates/ct-ui/src/dialogs/`，新建）：可复用模态壳（标题/正文/按钮行/Esc·Enter·Tab 键盘路由/遮罩层/关闭结果）、消息框（Question 是/否、Information、Warning、Error）、文本输入（Entry，带图标）、条目选择（Choose Item）、颜色选择（调色板近似）、日期选择（Date Select）。
2. **首选项对话框**：基于既有 `prefs::{PAGES, PrefModel, PrefController, registry}` 的真实 GPUI 12 页对话框（Text and Code / Rich Text / Format / Plain Text and Code / Special Characters / Tree Explorer / Theme / Interface / Links / Toolbar / Keyboard Shortcuts / Miscellaneous）；页面切换、布尔/枚举/数值/字符串/字符集控件、脏标记、OK/Apply/Cancel、重启原因提示（13.4）；配置持久化与当前窗口即时生效；首选项导入/导出；打开配置目录（无外部打开器时状态提示）。
3. **查找/替换模态与全部匹配**：基于 `find_dialog.rs` 与 `ct-editor` 查找会话的真实模态 Find/Replace 对话框（查询/替换输入、范围/选项、上一处/下一处/替换/全部替换、无结果提示）与 Show All Matches 命中列表（可跳转）；行内 `find_bar` 与键盘路径保持不回退。
4. **树与节点对话框**：节点属性（名称/语法/只读/书签/排除搜索/图标/日期/类型信息；提交走既有树操作）、书签管理（列表/跳转/移除，`handle_bookmarks` 入注册表）、快速选择节点（Quick Node Selection）、涉及节点（Involved Nodes）、树摘要信息（统计）、关于（About CherryTree）；**树右键菜单**（节点增删改名/复制粘贴/排序/书签/属性等语义菜单，键盘可达；右键鼠标受 KD-ENV-04 记 NOT VERIFIED）；节点删除键盘入口与 10.3 待办键盘切换入口接线（M10 遗留 KD-T10.5-01）。
5. **对象属性对话框**：链接编辑（Web/Node/File/Fold、标签/样式）、锚点属性（三态）、嵌入文件属性（名称/另存语义）、LaTeX 属性（编辑源码，不编译）、图片属性（宽高/对齐/链接，旋转裁剪降级）、代码框属性（语言/宽高/字号，载入/保存文本文件走内置路径输入）、表格属性（行列/表头/浅色表/列宽）以及 7.2 遗留命令（行列移动/删表/重复行/删列——有 gpui-rich 能力则接线，否则状态提示并登记）；属性对象须按节点/选区/块定位复用 `ct-editor` 既有 `object_edit`/`codebox_edit`/`table_edit` 语义层。
6. **导入/导出/打印/备份对话框**：导入（格式选择 12 导入器、目标父节点、编码、覆盖确认）、导出（txt/html/pdf、范围：选中节点/节点及子节点/整树、目标目录、PDF 页面设置）、打印页面设置（纸张/边距/方向 → PDF 导出选项）、备份触发（`ct-storage` 备份规则，按需备份/立即备份）与配置导入导出；**文件选择统一走内置路径输入对话框**（路径输入 + 类型过滤 + 覆盖确认 + 上次目录记忆），明确标记为非原生选择器（B5 blocked 替代）。
7. **终端面板边界**：`terminal_panel.rs` 既有降级保持；B1 终端（`vt100`/`portable-pty` 离线缓存缺失且未审批）不实现真实终端，22.2 保持 blocked，22.3/22.4 仅登记；不造假终端、不 spawn shell。

**不做（明确范围外）**：

- 不引入任何三方依赖、不改 `Cargo.toml`/`Cargo.lock`：B1 终端（`vt100`/`portable-pty`）、B2 跨应用剪贴板（`arboard`）、B3 拼写（`zspell`/`hunspell-rs`）、B4 语法高亮（`syntect`/`two-face`）、B5 原生文件选择器（`rfd`）、B6 LaTeX 编译（latex/dvipng/typst）、B7 真实 IME、B8 Wayland、`open` crate 外部打开，全部保持 blocked，不得自行接入。
- 真实 GTK `PrintOperation` 打印到打印机（16.3，无 GPUI/系统打印后端）→ blocked；M11 以页面设置 + PDF 导出为替代路径并登记。
- 多窗口广播（13.3，多窗口模型未建，parity 1.4 缺失）→ 仅对当前窗口即时生效并登记；i18n 全量/主题视觉收敛归 M12；release/安装验收归 M13。

## 2. B10 关键路径核对（依赖源码实证，无新依赖）

已有能力（M11 复用、不重写、不引入依赖）：

| 能力 | 证据位置（本地源码） | 结论 |
| --- | --- | --- |
| 首选项逻辑 | `crates/ct-ui/src/prefs/{registry.rs(1758 行),model.rs(336),controller.rs(120),value.rs(178),tests.rs(362)}`；`docs/rust/spec/prefs-dialog.md`、`config-keys.md`；`crates/ct-storage/src/config*.rs` | 12 页描述符、类型/默认值/校验、`PrefController` 脏标记/restart flags/commit 齐备；M11 只需 GPUI 视图 + 持久化/即时生效接线 |
| 导入/导出 | `crates/ct-ui/src/import_export.rs`（控制器，纯逻辑）；`ct-import` 12 导入器；`ct-export/src/{txt,html,pdf}.rs`（`printpdf 0.14.0` 已在 lock）；`docs/rust/spec/import-export-dialogs.md` | 控制器与导出器齐备；M11 加对话框（格式/父节点/编码/覆盖/范围/页面设置）并接线 |
| 查找/替换 | `crates/ct-ui/src/find_dialog.rs`（会话投影/动作/错误映射）、`find_bar.rs`（行内条 `FindBarView`）、`ct-editor/src/find.rs`、`ct-search` | 引擎与行内条已实现；M11 加模态对话框 + Show All Matches |
| 书签/树 | `crates/ct-ui/src/bookmarks.rs`（305 行集合模型）、`tree/{ops,model,selection,view,icons}.rs`、`ct-core` 节点属性 | 书签集合与树操作齐备；M11 加对话框视图与 `handle_bookmarks` 注册 |
| 对象属性语义 | `ct-editor/src/{object_edit.rs(963),codebox_edit.rs(687),table_edit.rs(566),table_service.rs(236),char_format.rs}`；`docs/rust/spec/{object-edit,codebox-edit,table-edit}.md` | M5 纯逻辑既有；M11 只做对话框采集 → 调既有语义层 / `EditablePane` API |
| GPUI 模态先例 | `crates/ct-ui/src/palette_view.rs`、`command_palette.rs`、`app.rs` 既有关闭/焦点接管代码；`gpui`/`gpui-pre-linux` 已在 lock | 模态遮罩、键盘分发、焦点归还已有范式；不新增 GPUI API 或依赖 |
| 备份/配置时间戳 | `crates/ct-storage/src/backup*.rs`、`config.rs`；`docs/rust/spec/backup.md` | 备份规则既有纯逻辑；M11 加 UI 触发 |
| 终端 | `terminal_panel.rs`（173 行，D3 降级占位）；spike `terminal-panel.md` | 离线无 `vt100`/`portable-pty`，22.2 保持 blocked，不实装 |

**B10 结论**：M11 全部目标可由现有 `gpui`/`gpui-rich`（经 `ct_editor`）+ `ct-ui` 既有逻辑模块 + `ct-storage`/`ct-export`/`ct-import` 完成，**无需新增三方依赖**；文件选择以内置路径输入对话框作为 B5 阻塞下的可操作替代并登记 known-diff；终端/打印到打印机/多窗口广播/外部打开保持 blocked 或降级。

## 3. 依赖与阻塞边界（M11 blocked 清单）

| 编号 | 项 | 状态 | M11 处置 | 解锁条件 |
| --- | --- | --- | --- | --- |
| B1 | 终端 VTE（`vt100`/`portable-pty`；22.2/22.3/22.4、8.5） | blocked | 保持 `terminal_panel.rs` 降级；不造假终端、不 spawn | AH 批准依赖入 lock 且缓存可用 |
| B2 | 跨应用剪贴板 `arboard`（6.8） | blocked | 保持；进程内富文本/表格复制粘贴沿用 M10 | AH 批准 |
| B3 | 拼写 `zspell`/`hunspell-rs`（6.10） | blocked | 保持 | AH 批准 |
| B4 | 语法高亮 `syntect`/`two-face`（8.2） | blocked | 保持；代码框属性对话框不提供高亮预览 | AH 批准 |
| B5 | 原生文件选择器 `rfd`（23.1） | blocked | **不引入**；M11 内置路径输入对话框（路径/文件名/过滤标签/覆盖确认/上次目录记忆）作为可操作替代，登记 KD-M11 | AH 批准 `rfd` 后替换为原生选择器 |
| B6 | LaTeX 编译栅格化（11.2） | blocked | LaTeX 属性对话框只编辑源码；保持降级占位 | AH 批准 typst/外部工具链 |
| B7 | 真实 IME（文本输入） | blocked | 保持既有键入路径 | AH 批准 |
| B8 | Wayland 后端 | blocked | X11/Xvfb 验证；Wayland 记 NOT VERIFIED | AH 批准 |
| B9 | `open` crate 外部打开（外链/配置目录/嵌入文件另存后打开） | 未审批 | 不引入；对话框显示路径与状态提示 | AH 批准 |
| P16.3 | 真实打印到打印机（GTK `PrintOperation`） | blocked（无后端） | 打印页面设置对话框 + PDF 导出替代；真实打印机 NOT VERIFIED | GPUI/系统打印能力核验 |

- 环境限制沿用：KD-ENV-04 Xvfb XTest 鼠标不产生 XI2 `ButtonPress` → 鼠标点击/右键菜单指针交互/拖拽/tooltip 记 `NOT VERIFIED`，键盘/命令路径必须真实 e2e 取证；KD-ENV-06 共享 target 跨 worktree 污染 → `flock /tmp/ct-cargo.lock` 串行 + 仅清必要产物。
- 截图口径沿用 M8–M10：Xvfb 1280×800x24 + openbox，client `1280×780` + `windowmove 0 0`，整屏 1280×800；`out/ui-baseline/rustct/` 存帧并更新 `manifest.sha256`（保留既有 18 条，追加 M11 帧）。

## 4. Parity matrix 映射（M11 目标行）

| parity 行 | 现状 → M11 目标 | 说明/差异 |
| --- | --- | --- |
| 9.7 链接属性对话框 | missing → implemented | `ct_dialogs_link.cc`；Web/Node/File/Fold + 样式/标签 |
| 9.8 锚点/嵌入文件/LaTeX 属性对话框 | missing → implemented（LaTeX 仅源码编辑，不编译） | `ct_dialogs_anch_widg.cc` |
| 12.2 查找/替换对话框 + 全部匹配 | implemented(行内条) → 增模态对话框与 Show All Matches | 行内条保留；键盘可达 |
| 13.1 首选项 12 页静态结构 | logic-only → implemented（真实 GPUI 12 页） | 控件类型按 `prefs/registry.rs` 描述符 |
| 13.2 配置键全量映射 | logic-only → implemented（读写+校验+序列化接线） | `ct-storage/config` |
| 13.3 即时生效广播 | missing → 当前窗口即时生效；多窗口广播仍缺失（登记） | 多窗口模型未建 |
| 13.4 重启原因位掩码与首次提示 | logic-only → implemented（重启提示对话框） | `RestartFlags` |
| 13.6 特殊字符页 | logic-only → implemented（字符集选择器 + 自定义字符） | — |
| 13.7 首选项导入/导出 | logic-only → implemented（对话框 + 路径输入 + 覆盖确认） | B5 替代 |
| 14.2 节点属性对话框 | missing → implemented | 提交走树操作/节点字段 |
| 14.3 书签对话框 | missing → implemented（`handle_bookmarks` 入册） | `bookmarks.rs` |
| 14.4 选择节点对话框 | missing → implemented（Quick Node Selection） | — |
| 14.5 涉及节点对话框 | missing → implemented（或降级清单并登记） | 按 `ct_dialogs_tree.cc:800,918` 范围 |
| 14.6 消息对话框 | missing → implemented（Question/Info/Warning/Error） | T11.2 框架 |
| 14.7 属性对话框族 | missing → implemented | 见 9.7/9.8/8.4/7.2 |
| 14.9 未保存变更/覆盖/执行确认 | missing → implemented（退出/覆盖确认链路） | 退出确认接 `lifecycle` |
| 14.10 导入/导出对话框 | missing → implemented | 范围/编码/父节点/覆盖 |
| 15.3 导入/导出 GPUI 对话框 | missing → implemented | — |
| 15.5 导入编码自动探测 | logic-only → 对话框展示探测结果并允许覆盖 | `encoding_rs` |
| 16.2 打印页面设置 | logic-only → implemented（对话框 → PDF 页面选项） | — |
| 22.1/22.2/22.3/22.4 终端 | 22.1/22.2 保持；22.3/22.4 记 blocked 未实现 | B1 |
| 23.2 选择器目录记忆/过滤/覆盖确认 | missing → implemented（内置路径输入对话框） | 非原生选择器 |
| 23.3 打开首选项目录 | missing → 路径显示 + 状态提示（B9 未审批） | `open_cfg_folder` |
| 24.1 树右键菜单 | missing → implemented（语义菜单；指针右键 NOT VERIFIED） | 键盘入口可达 |
| 24.8 备份与恢复触发链路 | logic-only → implemented（立即备份/恢复对话框） | `ct-storage` 备份规则 |
| 6.5 / 7.2 / 8.4 / 10.3 M10 遗留 | 属性对话框与 10.3 键盘入口 → M11 接线 | KD-T10.5-01/KD-T10.6-02..04 |

## 5. 任务拆分、Owner、分支、AU、写域

| 任务 | Owner | 分支/worktree | AU | 目标与写域 |
| --- | --- | --- | --- | --- |
| T11.1 | A0 | `reimpl` | 2 | M11 规格/任务卡/依赖与 blocked 清单冻结 + `status.json`/`gate.sh M11`（本任务） |
| T11.2 | W1 | `agent/T11.2` | 5 | **对话框框架与通用对话框**（ct-ui）：新建 `crates/ct-ui/src/dialogs/{mod.rs,frame.rs,message.rs,input.rs}`、新建 `crates/ct-ui/tests/dialogs_common.rs`。可复用模态壳（标题/正文/按钮行/Esc·Enter·Tab 键盘路由/遮罩/关闭结果/尺寸约束 1280×800 内不溢出）、消息（Question/Info/Warning/Error）、Entry（带图标、确认/取消、校验）、Choose Item（列表/颜色/日期选择）。纯模型 + GPUI 视图；不依赖 `app.rs`。**波次 1 先行**，合并后波次 2 才拉分支。 |
| T11.3 | W2 | `agent/T11.3` | 5 | **首选项对话框**（ct-ui）：新建 `crates/ct-ui/src/dialogs/prefs.rs`、新建 `crates/ct-ui/tests/dialogs_prefs.rs`。基于 `prefs::{PAGES,PrefModel,PrefController,registry}` 的真实 GPUI 12 页对话框（左排标签页/控件按描述符类型/脏标记/OK·Apply·Cancel/重启提示/特殊字符页选择器；首选项导入导出对话框在本任务内实现，路径输入复用 `dialogs::input`）；提供提交（写回 config 文件 + 当前窗口即时生效回调）的显示无关结果类型，供 T11.7 接线。不改 `prefs/*` 逻辑（仅可加 pub 访问器并保持测试通过？禁止：只读，必要时 handoff）。 |
| T11.4 | W3 | `agent/T11.4` | 5 | **树/节点/附属对话框族**（ct-ui）：新建 `crates/ct-ui/src/dialogs/tree_dialogs.rs`、新建 `crates/ct-ui/tests/dialogs_tree.rs`。节点属性（名称/语法/只读/书签/排除搜索/图标/日期）、书签管理、Quick Node Selection、Involved Nodes、树摘要信息、关于；树右键菜单（语义菜单视图 + 键盘可达）模型。写域仅本文件与测试。 |
| T11.5 | W4 | `agent/T11.5` | 5 | **对象属性 + 查找/替换对话框**（ct-ui）：新建 `crates/ct-ui/src/dialogs/object_dialogs.rs`、`crates/ct-ui/src/dialogs/find_dialogs.rs`、新建 `crates/ct-ui/tests/dialogs_object.rs`、`tests/dialogs_find.rs`。链接/锚点/嵌入文件/LaTeX/图片/代码框/表格属性对话框（采集值 → 结果类型，语义由 T11.7 调既有 `ct-editor` 层）；模态 Find/Replace + 无结果提示 + All Matches 列表。 |
| T11.6 | W1 | `agent/T11.6` | 4 | **导入导出/打印/备份/文件路径对话框**（ct-ui）：新建 `crates/ct-ui/src/dialogs/io_dialogs.rs`、新建 `crates/ct-ui/tests/dialogs_io.rs`。导入对话框（12 格式/父节点/编码探测/覆盖确认）、导出对话框（txt/html/pdf 范围/目录/PDF 页面设置）、打印页面设置、备份触发与恢复、**内置路径输入文件/文件夹选择对话框**（过滤标签/覆盖确认/上次目录记忆，B5 替代）。 |
| T11.7 | W1 | `agent/T11.7` | 6 | **主窗集成与端到端证据**（ct-ui）：在 T11.2–T11.6 全部合并后拉分支；`dialogs/mod.rs` 注册子模块、`app.rs`/`wiring.rs`/`commands.rs`/`keys.rs`/`lib.rs`/`lifecycle.rs`/`state_machine.rs`/`navigation.rs`（按需）接线对话框宿主（打开/关闭/焦点/键盘路由/结果应用：配置写回+即时生效、节点属性/书签/树动作、查找替换执行、对象属性写回、导入导出/备份执行、退出确认/覆盖确认）、`READY_IDS` 提升、`handle_bookmarks` 入册、树右键菜单键盘入口、10.3 待办键盘入口；新建 `crates/ct-ui/scripts/m11_e2e.sh`、增量 `crates/ct-ui/tests/dialogs_wiring.rs`；三帧 1280×800 截图 + manifest（保留 18 条 + 追加 M11）；报告/验证/handoff。 |

**写域隔离**：T11.2 独占 `dialogs/{mod.rs,frame.rs,message.rs,input.rs}`；T11.3–T11.6 各自只新建自己的 `dialogs/<name>.rs` 与 `tests/dialogs_<x>.rs`，**不得改 `dialogs/mod.rs`/`frame.rs`/`input.rs`/`message.rs`**（子模块注册由 T11.7 在 `dialogs/mod.rs` 与 `lib.rs` 完成；测试文件用 `#[path = "../src/dialogs/<name>.rs"] mod …;` 编译自有模块，或依赖已合并 `pub mod dialogs;`）；T11.7 独占其余 `ct-ui` 接线文件与脚本/报告。禁止改 `ct-core`/`ct-search`/`ct-storage`/`ct-editor`/`ct-export`/`ct-import`/`Cargo.toml`/`Cargo.lock`/`status.json`/`scripts/**`/`known-diffs.md`/parity/fixtures。如确需他域 API，handoff 登记由 A0 协调。

> 波次：**波次 1** = T11.2（W1）；A0 单轮复核 0 阻断后合并 `reimpl`；**波次 2** = T11.3（W2）、T11.4（W3）、T11.5（W4）、T11.6（W1）并行，各自从含 T11.2 的 `reimpl` 拉分支；**波次 3** = T11.7（W1）集成 + e2e + 截图。

## 6. 接口契约（冻结；细节以 T11.2 合并后源码为准，并在各 handoff 列清）

- **T11.2**（`crate::dialogs`）：
  - `frame`：模态壳/遮罩/键盘路由（Esc=取消、Enter=默认确认、Tab 切换）、按钮定义（`DialogButton { label, role: Primary|Secondary|Destructive }`）、`DialogOutcome`（确认/取消/自定义）、对话框尺寸约束（适配 1280×800，长内容滚动）；无 `unsafe`、无 panic/unwrap。
  - `message`：`MessageKind::{Question, Info, Warning, Error}`、`MessageDialog` + 纯状态 `MessageState`（按钮/默认/结果），供 T11.7 全局复用。
  - `input`：`TextEntryState`（值/校验/多行/带图标/确认取消，校验失败不关闭）、`ChooseItemState`（条目列表/选中/过滤/确认）、`ColorPickState`、`DateSelectState`。
  - 提供 GPUI `Render` 视图；所有状态机可 headless 单测。
- **T11.3**：`PrefsDialog`（或 `PrefsDialogState` + view）：构造自 `prefs::PrefModel`/`PrefController`；`tabs()` 返回 12 标签；切页/编辑/脏/`apply()`/`ok()`/`cancel()`；`PrefsOutcome::{Applied{ config, restart_flags }, Cancelled}`；重启提示使用 `dialogs::message`；特殊字符页含字符集选择；导入/导出首选项经 `dialogs::input` 路径输入；显示无关结果供 T11.7 写回配置与即时生效。
- **T11.4**：`NodePropsDialog`（字段：name/syntax/readonly/bookmark/exclude_from_search/icon/date 只读展示/type）→ `NodePropsResult`；`BookmarksDialog`（列/选/跳转/移除）→ `BookmarksResult::{Jump(NodeId), Remove(NodeId), Close}`；`QuickSelectDialog`（过滤/选中 → `NodeId`）；`InvolvedNodesDialog`；`TreeSummaryDialog`（统计值）；`AboutDialog`（版本/许可/作者文案，读现有常量，不联网）；`TreeContextMenu`（条目/键盘导航/选中 → `TreeMenuAction`）。
- **T11.5**：对象属性对话框每人一个 `XxxPropsDialog` → `XxxPropsResult`：`LinkProps`（target 类别/地址/节点/标签/样式）、`AnchorProps`（名称/三态）、`EmbFileProps`（名称/另存目标路径）、`LatexProps`（源码）、`ImageProps`（宽/高/对齐/链接）、`CodeBoxProps`（语言/宽/高/宽度单位/字号）、`TableProps`（行/列/表头/浅色表/列宽）；`FindDialog`（query/replace/scope/options/动作 `FindNext|FindPrev|FindAll|Replace|ReplaceAll`/无结果状态）与 `AllMatchesDialog`（命中列表/选中跳转），复用 `find_dialog.rs` 既有动作/错误映射与 `FindSession` 类型（不跨域改 `find_dialog.rs`）。
- **T11.6**：`ImportDialog`（格式/父节点/路径/编码+探测结果/覆盖确认）→ `ImportRequest`；`ExportDialog`（格式 txt/html/pdf/范围/目标目录/PDF 页面选项）→ `ExportRequest`；`PrintPageSetupDialog`（纸型/边距/方向/缩放）→ `PrintSetup`；`BackupDialog`（立即备份/恢复/规则开关）→ `BackupAction`；`PathPickerDialog`（文件/文件夹/保存模式/过滤标签/初始目录/覆盖确认/上次目录记忆）→ `Option<PathBuf>`。
- **T11.7**：`ShellApp` 增加对话框宿主（`active_dialog` 枚举/模式）；主窗 `Render` 顶层绘制遮罩与对话框；`dispatch_ready` 对已实装命令打开对话框（`ct_preferences`/`preferences_dlg`、`tree_node_prop`、`handle_bookmarks`、`select_node`、`ct_about`、`print_page_setup`、`ct_import_in_cherrytree` 及 `import_*`、`export_*`、`handle_link`/`handle_anchor`/`handle_embfile`/`handle_latex`/`handle_image`/`handle_codebox`/`handle_table`、`codebox_change_properties`、`find_*`/`replace_*`、`toggle_show_allmatches_dlg`、`pref_import`/`pref_export`、`open_cfg_folder`、`exit_app` 确认）；快捷键/菜单可用性同步；`m11_e2e.sh` 可复跑、幂等更新 manifest（保留非 M11 条目）；报告/验证含真实退出码/计数/耗时/受限项。

## 7. 验收与 Gate 条件

- 每个任务：目标测试 + crate 全量（`cargo test -p ct-ui` 至少编译通过且无回退）+ `cargo fmt --check` + `cargo clippy --all-targets -D warnings`（exit 0）、无 `unsafe`、无新依赖、写域干净、单条英文 commit（不 push/merge/tag）、report/handoff/verify 如实记录；验证口径同 M10（真实退出码 + 计数）。
- 独立 C/AV：A0 单轮聚焦复核（PASS 或 PASS WITH NOTES 且 0 阻断）后合并 `reimpl`；T11.7 首轮若未达真实界面/端到端证据标准，A0 可退回返工。
- M11 Gate（放行前）：`cargo test -p ct-ui`、`cargo test -p ct-editor` 无回退（基线 ct-ui 438 / ct-editor 321 / workspace 1279，以合并后实测为准）；`bash scripts/check.sh` 全通过；`smoke.sh` 3s 存活；`m11_e2e.sh` exit 0 + 三帧 1280×800 + manifest 校验（保留 18 条 + 新增 M11）；`bash scripts/gate.sh M11` clean PASS；`known-diffs.md` §4.16 汇总 M11 非阻断差异并经 AH 确认；`status.json` `gates.M11 = passed / approved_by: AH`；`gate-M11.md` 证据齐全。
- 六条完成标准沿用 M8–M10（真实界面可见/端到端可操作/资产与文案一致/固定尺寸截图对照/门禁不降级/无 placeholder）；不可验证项如实 `NOT VERIFIED`/`RESTRICTED`/`blocked` 分组，禁止冒充。

## 8. 已知风险（候选 known-diffs，供 Gate 汇总）

- B5 文件选择以内置路径输入对话框替代（非原生选择器）；B1 终端、B2/B3/B4/B6/B7/B8、B9 外部打开、16.3 真实打印机保持 blocked。
- Xvfb 鼠标点击/右键/拖拽/tooltip 受限（KD-ENV-04）→ 菜单/右键菜单指针交互只能 NOT VERIFIED，键盘/命令路径须 e2e 取证。
- 首选项 12 页控件完全忠实于上游 GTK 外观有差距（数值/下拉/字符集控件近似）；多窗口即时生效广播缺失（单窗口模型）；主题/i18n 全量归 M12。
- 打印仅页面设置 + PDF 导出，真实打印机无后端；PDF 排版沿用 `ct-export/pdf.rs` 现状（16.1）。
- 涉及节点/树摘要等统计口径与上游近似；对象属性中继承语法/图标等语义按既有 `ct-core` 字段能力，缺口登记。
- 共享 target 跨 worktree 污染（KD-ENV-06）：flock 串行 + 仅清必要产物；ct-ui 全量测试链接极慢，波次 2 并行 worker 需后台跑并记录耗时。
