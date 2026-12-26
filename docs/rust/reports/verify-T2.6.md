# T2.6 验证记录 — `config.cfg` / `print.cfg` GKeyFile 读写（C 审查收口后复核）

- 结论：**PASS**（本地单测 + 全量门禁全绿；oracle 1.7.4 互读 exit 0、配置解析无报错）。独立 C 审查（`/tmp/ct-t26-c-review.md`）结论为 **PASS with minors（附条件放行）**：1 MAJOR（M1）+ 5 MINOR（m1–m5）+ 6 OBS；本次收口后 M1/m1–m5 已关闭，残余 OBS 见 §8。
- 被验分支：`agent/T2.6`（基线 `reimpl @ ac7ad834`，收口前 HEAD `c2ca5287`；收口 commit 见 `git log`）
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27
- 复核范围：`crates/ct-storage/src/config.rs`、`crates/ct-storage/src/config_keys.rs`、`crates/ct-storage/src/lib.rs`；未改 ctb/ctd/crypt/multifile、ct-core、ct-format、ct-testkit、fixtures、scripts、status、known-diffs。

## 1. 写域与合规

收口后 `git status --porcelain` 仅 `M crates/ct-storage/src/config.rs`；`config_keys.rs`、`lib.rs` 自上一提交起未再改动。提交前以 `git diff --name-only ac7ad834..HEAD` 复核白名单。

- 生产依赖：无新增；`Cargo.toml`/`Cargo.lock` 零改动。
- `unsafe`：workspace `unsafe_code = "forbid"` 生效；unsafe 守卫扫描全仓无 `unsafe`/`no_mangle`。
- 未引入 glib/gtk/`rust-ini` 等绑定或新三方依赖；`ct-storage` 未反向依赖 ct-core 以外的内部 crate。
- 实现为手写 GKeyFile 兼容解析/序列化（D5：不逐行翻译上游）。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage config --offline --locked` | 0 | **33 passed, 0 failed, 0 ignored** |
| 2 | `cargo test -p ct-storage --offline --locked` | 0 | **84 passed**（基线 51 + T2.6 新增 33）, 0 failed |
| 3 | `bash scripts/check.sh` | 0 | 依赖守卫 OK、unsafe 守卫 OK、`cargo fmt --all --check` OK、`cargo clippy -p ct-storage -- -D warnings` OK、`cargo test --workspace` **163 passed** / 0 failed；`[check] all checks passed` |

新增/调整的 `config_*` 用例（33 个，3 注册表 + 30 容器/外壳）：

```
config::config_keys::registry_tests::config_registry_entries_are_consistent
config::config_keys::registry_tests::config_registry_literal_key_count
config::config_keys::registry_tests::config_registry_style_key_names_keep_cusor_spelling
config::tests::config_atomic_save_leaves_no_tmp_file
config::tests::config_atomic_save_writes_and_keeps_original_on_failure
config::tests::config_bool_requires_exact_value
config::tests::config_comments_blank_and_unknown_entries_preserved
config::tests::config_double_rejects_trailing_and_padding_whitespace
config::tests::config_duplicate_key_latter_wins
config::tests::config_dynamic_index_keys_roundtrip
config::tests::config_empty_and_comment_only_files_parse
config::tests::config_escaped_separators_roundtrip
config::tests::config_escapes_and_utf8_roundtrip
config::tests::config_group_name_keeps_surrounding_spaces
config::tests::config_illegal_values_rejected_by_typed_getters
config::tests::config_inline_comment_is_value_not_comment
config::tests::config_legacy_aliases_are_retained
config::tests::config_list_entry_accessor_contract
config::tests::config_load_missing_file_is_empty
config::tests::config_load_save_roundtrip_on_disk
config::tests::config_locale_suffix_rejects_at_and_dot
config::tests::config_map_groups_keep_arbitrary_keys
config::tests::config_oracle_sample_dump
config::tests::config_parse_rejects_structural_errors
config::tests::config_print_cfg_roundtrip_preserves_gtk_entries
config::tests::config_registry_all_keys_roundtrip_non_default
config::tests::config_registry_defaults_parse
config::tests::config_rejects_non_utf8_bytes
config::tests::config_reserialize_is_model_equal
config::tests::config_separator_escape_semantics_align_glib
config::tests::config_shells_delegate_to_container
config::tests::config_string_list_disk_reload_roundtrip
config::tests::config_style_keys_roundtrip_all_sixteen
```

## 3. 键表覆盖证明（规格 §3）

| 类别 | 规格数量 | 注册表/测试覆盖 | 证据 |
| --- | --- | --- | --- |
| 字面量固定键 | 172 | `FIXED_KEYS` 172 条（10 组：state 31 / tree 12 / editor 65〔含 1 个 R-2 条件编译键〕/ codebox 9 / table 4 / fonts 5 / colors 19 / misc 23 / proxy 3 / codexec_term 1）；`config_registry_literal_key_count` 断言 172、`CONDITIONAL_KEYS` 1 条且被 `FIXED_KEYS` 引用 | `config_keys.rs`；`config_registry_all_keys_roundtrip_non_default`、`config_registry_defaults_parse` |
| 用户样式键 | 16 | 2 样式 × 8 后缀，`style_1..2_text_fg/_text_bg/_sel_fg/_sel_bg/_cusor/_curr_line_bg/_linenum_fg/_linenum_bg`；`cusor` 拼写逐字保留 | `config_style_keys_roundtrip_all_sixteen`、`config_registry_style_key_names_keep_cusor_spelling` |
| 动态索引模式 | 8 | `doc_/visit_/expcol_/nodep_/curs_/vscr_/search_/replace_`，0..9 roundtrip | `config_dynamic_index_keys_roundtrip` |
| 自由映射组 | 3 | `keyboard`/`codexec_type`/`codexec_ext`，任意键名（空格/`-`/`.`）保留 | `config_map_groups_keep_arbitrary_keys` |
| 历史别名 | 17 | state 4 + tree 13，读入保留不丢 | `config_legacy_aliases_are_retained` |
| 未持久化成员 | — | §3.15 成员未新增键（字体重置标志、fallback 字体族等） | 代码审查：注册表无对应键 |

键名与上游 `ct_config.cc` 写出/读入键表逐字对齐；默认值取自 `ct_config.h`/`ct_const.h`（Linux 口径）。C 审查 §3.3 脚本复核：上游写出侧 172 键 `missing in Rust: 0`、`extra in Rust: 0`。

## 4. C 审查 findings 收口证据

### 4.1 M1 — string-list 磁盘重载（MAJOR，已关闭）

- 问题：解析先全局反转义再朴素按 `;` 拆分，`is_list` 重载后恒 false；含 `;` 的元素重载后被拆错（`a;b` → `["a","b"]`）。
- 收口：
  - `KeyEntry` 同时保留 `raw`（落盘编码形态，序列化逐字写出）与 `value`（内存解码串）；解析路径不再在 list 拆分前反转义。
  - `get_string_list`：先 `split_encoded_list(&entry.raw)` 按未转义 `;` 切原始值，再逐元素 `decode_list_element`；空值 → 空列表。
  - `set_string_list`：元素 `encode_value(v, true)` 后 `;` 拼接为 `raw`，`value = values.join(";")`，`is_list = true`。
  - 新增 `is_list(group, key) -> bool` 访问器；契约：`is_list` 为进程内运行时提示，GKeyFile 落盘无 list 标记，重载后为 false；`get_raw` 返回解码标量（list 元素以 `;` 拼接）；`set_raw` 覆盖列表条目并清除 list 标志；`remove_raw` 对标量/列表条目同口径删除。
- 回归断言（`config_string_list_disk_reload_roundtrip`）：元素覆盖 `a;b`、`c,d`、`plain`、`x\y`、`has space`、`line1\nline2`、空元素、前导空格、尾随空格、`semi;comma,end`，空列表；`set_string_list → to_string → parse_str → get_string_list` 精确 roundtrip，重序列化后模型相等。`config_list_entry_accessor_contract` 覆盖访问器契约与重载降级。
- GLib 对照：`a;b\;c;d` 经 `g_key_file_get_string_list` 得 `[a, b;c, d]`（审查 P1）；Rust 重载后同口径保留元素内 `;`。

### 4.2 m1 — double 尾随/双侧空白（MINOR，已关闭）

- GLib 2.72.4 探针（`/tmp/probe_gkey.c`）：`d=4.2 `、`d= 4.2 `、`d=-3.14 `、`d=  .5  ` 的 `g_key_file_get_double` 均 INVALID_VALUE；仅前导空白可容忍。
- 收口：`parse_double` 仅 `trim_start_matches([' ', '\t'])`，剩余串直接 `f64::parse`，尾随空白/非数字 remainder 抛 `InvalidValue`。
- 回归：`config_double_rejects_trailing_and_padding_whitespace`（5 个拒绝样本 + 前导-only ` 4.2` 接受）。

### 4.3 m2 — 纯字符串路径 `\;`/`\,` 反转义（MINOR，已对齐规格；一处边缘宽松已登记）

- GLib 探针：`k=a\;b` 的 `get_string` INVALID_VALUE、`get_string_list`=`[a;b]`；`k=a\,b` 的 `get_string` 与 `get_string_list` 均 INVALID_VALUE。
- 收口：解析层只把 `\;` 识别为 list 上下文转义；`\,` 归入未知转义抛 `InvalidValue`。序列化普通字符串不转义 `;`/`,`。
- 已登记边缘：`g_key_file_load_from_data` 本身宽松（解码错误在 getter 层抛出）；本模型解析时保留编码 `raw`，`get_raw` 返回解码串。纯字符串 getter 若要在 getter 层拒绝 `\;`，需要错误返回通道；冻结 API `get_string/get_raw` 为 `Option<&str>`，无法携带 `InvalidValue`。故解析层沿用宽松 load 口径，与规格 §2.6（`\<sep>` 紧随分隔符字符保留分隔符）一致；该 getter 层严格拒绝的宽松边缘记入 §7 残余项。
- 回归：`config_separator_escape_semantics_align_glib`（`\;` list 解码、`\,` InvalidValue）。

### 4.4 m3 — setter 签名漂移（MINOR，已关闭）

- 冻结规格 §6.3：6 个 setter 无返回值 `()`；收口前实现返回 `Result<(), ConfigError>`。
- 收口：`set_raw`/`set_bool`/`set_int`/`set_double`/`set_string`/`set_string_list` 全部改回 `()`；非法组名/键名由内部 upsert 拒绝并作为 no-op（注册表键构造即合法）；`ConfigFile` 便捷写走容器 setter，无独立签名漂移。单测与文档同步去除 `.expect()`/Result 消费。

### 4.5 m4 — bool `True` 是否先 trim（MINOR，已关闭）

- GLib 探针：`b=True ` 的 `get_boolean` INVALID_VALUE；上游 `ct_config.cc:146-155` 为原始串与 `"True"` 比较，不 trim。
- 收口：`get_bool_or` 按原始串精确匹配 `true/1` → 真、`false/0` → 假、`True` → 真；其余（含 `True `、`TRUE`、`yes`）回退默认。
- 回归：`config_bool_requires_exact_value`（`True ` 假、`True` 真、`TRUE` 假、`yes` 假）。
- 注：规格 §6.3 文字曾表述“去空白后 == True”，与上游原始串比较口径不同；本次按上游 + GLib 探针口径实现，规格文字不在本任务改动域。

### 4.6 m5 — 组名空白与 locale 后缀（MINOR，已关闭）

- GLib 探针：`[ g ]` 组名保留为 ` g `（`groups = [ g ]`，`has_group("g")` false，`get_keys(" g ")` = `[k]`）；`name[en@italic]`、`name[en_US@x.y]` 的键被丢弃。
- 收口：组头解析不再 `trim_matches` 组名，仅拒绝 `]` 后 junk；locale 后缀字符集收紧为字母数字/`-`/`_`，`@`/`.` 拒绝为 `InvalidKeyName`。
- 回归：`config_group_name_keeps_surrounding_spaces`、`config_locale_suffix_rejects_at_and_dot`（`name[en_US]` 接受）。

## 5. 规格/实现对照抽查

| 检查项 | 规格 | 实现位置 | 实测 |
| --- | --- | --- | --- |
| 布尔口径 | §2.4/§5：`true/1/false/0`；非法值 pygtk2 `True` → 真，否则回退默认 | `get_bool_or` | 原始串精确匹配；`True` → true；`notabool`/`yes`/`True ` → 默认；raw 可经 `get_raw` 保留 |
| 整数口径 | §2.4：strtol 十进制，前导符号/尾随空白容忍；非数字/越界 `InvalidValue` | `parse_int` | `abc`/空串/`99999999999999999999999` → `InvalidValue` |
| Double 口径 | §2.4：`g_ascii_strtod`；空值/尾随非法字符报错 | `parse_double` | 尾随/双侧空白与 `1.5foo` → `InvalidValue`；前导空白容忍 |
| 未知转义/裸反斜杠 | §2.6：`InvalidValue`，不静默 | `decode_inner` | `\x`、`\,`、行尾 `\` → `InvalidValue` |
| 未知键/组/注释/顺序 | §2.7：全部保留 | `KeyValueConfig` 模型 | `config_comments_blank_and_unknown_entries_preserved`、`config_reserialize_is_model_equal` |
| 重复键 | §2.2：后者覆盖，序列化不重复 | 解析 upsert 路径 | `config_duplicate_key_latter_wins`（1 个键） |
| 原子保存 | §6.5：同目录 tmp → flush/fsync → rename；失败清理、原文件不变；父目录缺失 `InvalidSavePath` | `save_atomic` | `config_atomic_save_writes_and_keeps_original_on_failure`、`config_atomic_save_leaves_no_tmp_file` |
| 缺文件 | §5：`load` 返回空模型 | `load` | `config_load_missing_file_is_empty` |
| 非 UTF-8 | §5：报 `Parse`，不静默修复 | `parse_bytes` | `config_rejects_non_utf8_bytes` |
| print.cfg | §4：容器级往返，不做 GTK 解释 | `PrintConfigFile` | `config_print_cfg_roundtrip_preserves_gtk_entries` |
| string-list | §2.6/§6.3：list 写出转义分隔符；先按未转义 `;` 切分再逐元素反转义 | `set_string_list`/`get_string_list`、`split_encoded_list` | `config_string_list_disk_reload_roundtrip`、`config_list_entry_accessor_contract` |
| 配置定位 | §1/§6.6：不读环境变量、不拼主目录 | 全模块仅显式路径入参 | 代码审查：无 `std::env` HOME/XDG 读取、无进程/时间副作用 |

## 6. Oracle 互读证据（规格 §7）

### 6.1 环境

- Oracle 二进制：`out/oracle-src/build/cherrytree`，由 `bash scripts/oracle/build.sh` 构建（上游 `1d4923ea`，v1.7.4）；运行期 GTK 3.24.33、**GLib 2.72.4**、GtkSourceView 4.8.3、SQLite 3.37.2（与规格 §0/R-8 探针基线版本一致）。
- 样本生成：`CT_ORACLE_SAMPLE_DIR=/tmp/ct-oracle-t26/sample cargo test -p ct-storage config_oracle_sample_dump`，由 Rust `ConfigFile`/`PrintConfigFile` 序列化产出 `config.cfg`（171 活动固定键 + 16 样式键；R-2 条件编译键不写入；含中文路径/分号样式值）与 `print.cfg`。
- 追加 list 转义样本：在样本 `config.cfg` 尾部追加 `[state]` 段 `test_list=a\;b;plain\;x`、`special=C:\dir\line1\nline2`，覆盖 list 分隔符转义、反斜杠、换行转义与特殊字符。
- 配置目录定位实测：上游 `get_cherrytree_configdir()` = `Glib::get_user_config_dir()/cherrytree`；实测 `XDG_CONFIG_HOME` 生效，`HOME` 单独覆盖不重定位。

### 6.2 命令与输出

样本拷贝到临时配置目录：

```bash
rm -rf /tmp/ct-oracle-t26 && mkdir -p /tmp/ct-oracle-t26/xdg/cherrytree /tmp/ct-oracle-t26/html
cp /tmp/ct-oracle-t26/sample/config.cfg /tmp/ct-oracle-t26/sample/print.cfg /tmp/ct-oracle-t26/xdg/cherrytree/
printf '\n[state]\ntest_list=a\\;b;plain\\;x\nspecial=C:\\dir\\line1\\nline2\n' >> /tmp/ct-oracle-t26/xdg/cherrytree/config.cfg
```

**冒烟 1：版本启动**

```bash
XDG_CONFIG_HOME=/tmp/ct-oracle-t26/xdg HOME=/tmp/ct-oracle-t26/xdg \
  bash scripts/oracle/cherrytree.sh --version
```

exit 0，日志（`/tmp/ct-oracle-t26/version.log`）：

```
[debug] GTK 3.24.33, GLib 2.72.4, GtkSourceView 4.8.3, Pango 1.50.6, Cairo 1.16.0, SQLite 3.37.2, libxml2 20913 (runtime versions)
[debug] /tmp/ct-oracle-t26/xdg/cherrytree/config.cfg parsed
CherryTree 1.7.4
```

**冒烟 2：HTML 导出（带 fixture 打开文档）**

```bash
XDG_CONFIG_HOME=/tmp/ct-oracle-t26/xdg HOME=/tmp/ct-oracle-t26/xdg \
  bash scripts/oracle/cherrytree.sh --export_to_html_dir /tmp/ct-oracle-t26/html \
  crates/ct-testkit/fixtures/test_документ.ctb
```

exit 0，日志（`/tmp/ct-oracle-t26/export.log`）：

```
[debug] /tmp/ct-oracle-t26/xdg/cherrytree/config.cfg parsed
[debug] html export to: /tmp/ct-oracle-t26/html
[debug] export is done, closing app
```

HTML 产物已生成于 `/tmp/ct-oracle-t26/html/test_документ.ctb_HTML/`（页面与 `EmbeddedFiles/` 存在）。

### 6.3 判据核对

| 判据（§7.3） | 实测 |
| --- | --- |
| 无 `cannot be interpreted` / `KeyFileError` / `invalid value` / parse 错误 | 两份日志 grep 上述关键词命中 0 次 |
| 配置加载为 `config.cfg parsed`（非 `missing`） | 两份日志均观测到 `config.cfg parsed` |
| 退出码 0 | 两个命令 exit 0 |
| 导出产物正常生成 | HTML 目录与页面文件存在 |
| `print.cfg` 容器级往返 | Rust 单测往返通过；Oracle 侧 print.cfg 在 PDF 导出链路加载，HTML 冒烟未触达（见 R-7） |
| list 转义/特殊字符样本 | 追加 `\;` list 转义、反斜杠、换行转义样本后 oracle 仍 exit 0、解析干净 |

## 7. 残余风险处置（R-1..R-8）

| 编号 | 风险 | 处置/状态 |
| --- | --- | --- |
| R-1 | 上游重写配置时丢弃注释；本实现保留注释为增强 | 已接受（语义等价）；序列化回写注释；如未来需字节比对再由 A0 决策登记 known-diffs |
| R-2 | `enable_md_formatting` 条件编译键 | 上游读/写均包在 `#ifdef MD_AUTO_REPLACEMENT`（`ct_config.cc:332–334/669–671`、`ct_config.h:149–151`）；本地 oracle 构建未定义该宏。Rust 侧登记在 `CONDITIONAL_KEYS`，默认不进活动 dump/样本序列化；目标构建启用后将该键提升为活动键并补访问器 |
| R-3 | 平台默认差异（标题栏/对象点击/链接命令/vte shell） | 规格与注册表仅列 Linux 口径；其他平台留后续（D2/D3） |
| R-4 | CLI 无配置 dump，GUI 行为键 headless 不可逐项断言生效 | 已记录；当前以源码对照 + GLib 对照 + roundtrip + oracle 冒烟作为证据；T4.1 接入 UI 后补行为级冒烟 |
| R-5 | `colours_user` 用 `:` 分隔，非 GKeyFile 列表 | 按字符串原样保留；拆分语义对齐上游 `str::split`（空段跳过），归消费层；含 `:` 样例在注册表默认/单测覆盖 |
| R-6 | 非 UTF-8 读侧收紧于上游（上游 `g_utf8_make_valid` 兜底） | 已接受：报 `Parse`；如需编码恢复另立任务 |
| R-7 | `print.cfg` GTK 键集合随版本变化；T2.6 不固化类型表 | 容器级往返已覆盖；GTK 类型化访问器推迟 T5.x；Oracle 侧 PDF 加载路径未在本次 HTML 冒烟触达 |
| R-8 | 本机探针 GLib 版本与 oracle 运行期版本差异 | 实测 oracle 运行期 GLib 2.72.4，与探针基线一致；无版本差异告警 |
| R-9（m2 边缘） | 纯字符串 getter 层对 `\;` 的严格拒绝 | 冻结 API `Option<&str>` 无错误通道；解析层沿用 GLib load 宽松口径，`get_raw` 返回解码串。后续如类型化 `get_string` 需要错误通道，再随 API 演进补 getter 层严格校验 |

> 原收口前预登记的“附-1：string-list 磁盘重载”已随 M1 关闭，不再列为残余项。

## 8. C 审查 OBS 处置

| OBS | 内容 | 处置 |
| --- | --- | --- |
| o1 | `save_atomic` 权限位：覆盖已有目标继承原权限，新文件取 umask；未做显式断言 | 保持现状；后续补一条权限保留断言测试（不阻塞 T2.6） |
| o2 | 重复组头：两组 GroupEntry 并存，`get_raw/keys` 解析到首个同名组；GLib 同样保留 | 保持现状；若上游 UI 依赖后者覆盖再评估 |
| o3 | R-2 条件键 `enable_md_formatting` | 见 R-2；目标构建启用 `MD_AUTO_REPLACEMENT` 后再提升为活动键 |
| o4 | 头less oracle 不回写配置（`config.cfg` md5 运行前后一致） | 无需动作；T5.x 主窗口退出保存路径另立任务验证 |
| o5 | `config_oracle_sample_dump` 受 `CT_ORACLE_SAMPLE_DIR` 门控，默认 `cargo test` 跳过 | 已接受；CI 提供 oracle 样本目录后启用 |
| o6 | `KeyNotFound` 变体已定义但生产代码无触发路径；测试矩阵缺口 | list 重载/double/bool/locale 边界用例已随 M1/m1/m4/m5 补齐；`KeyNotFound` 为规格预留变体，待后续类型化外壳消费 |

## 9. 给 C 复核的要点（规格 §10）

1. 依赖与边界：无 glib/gtk/`rust-ini` 新依赖；未改 fixtures/门禁/其他 crate；无 `unsafe`；无反向内部依赖。
2. 格式等价：解析/转义/反转义对照 GLib 2.72.4 探针；bool 原始串精确匹配；int/double 口径对齐 §5；未知转义上抛不静默。
3. 键表完整性：172（含 1 个 R-2 条件编译键 `CONDITIONAL_KEYS`，默认不活动）+ 16 样式 + 8 模式 + 3 组 + 17 别名无遗漏；`cusor` 拼写未被改正；§3.15 未持久化成员未新增键。
4. 保留语义：未知键/未知组/注释/顺序在解析—写回后不丢；类型化访问器不删除未引用键。
5. 原子保存：tmp 同目录、flush/sync、rename；失败清理、原文件不变；无半截文件；父目录缺失 `InvalidSavePath`。
6. 错误口径：`ConfigError: Send + Sync + 'static`；生产代码无 `unwrap/expect`；缺键回默认；非法值走 `InvalidValue`。
7. 配置定位：模块不读环境变量、不拼主目录；路径全由调用方传入。
8. print.cfg：容器级往返，未擅自实现 GTK 打印解析；未知打印键保留。
9. 互读证据：oracle 冒烟命令可复现；追加 list 转义/特殊字符样本后仍 exit 0、解析干净。
10. 收口对照：M1/m1–m5 逐条关闭证据见 §4；残余 OBS 见 §8。

## 10. 未决项

无阻塞。`status.json` 由 A0 更新，本任务未改动。

## 11. 独立 C 复核结论（A0 回填）

- **最终结论：PASS，可合并，无遗留 BLOCKER/MAJOR/未关闭 MINOR**（R2 复核 `c2ca5287..5fa4349d`，隔离 worktree `/tmp/ct-av-t26-r2`，报告 `/tmp/ct-t26-c-review-r2.md`；R1 报告 `/tmp/ct-t26-c-review.md`）。
- 独立复跑（exit 0）：`cargo test -p ct-storage config` **33 passed**；`ct-storage` **84 passed**；`bash scripts/check.sh` workspace **163 passed**、fmt/clippy `-D warnings`/依赖与 unsafe 守卫全绿；oracle 1.7.4（临时 `XDG_CONFIG_HOME`，含 list 转义样本）`--version` 与 `--export_to_html_dir` 均 exit 0、日志 `config.cfg parsed`、无 KeyFileError/invalid/parse、17 个 HTML 产物。独立核实版本 CherryTree 1.7.4 / GLib 2.72.4。
- 主核验：键表脚本比对规格 + 上游写出/读入侧，172 字面量固定键双向零差异；16 样式键（保留 `_cusor`）、8 动态模式、3 自由映射组、17 别名齐备；`Cargo.toml`/`Cargo.lock` 0 改动、无 unsafe/新依赖/读时钟/env/HOME。
- **M1（原 MAJOR）已关闭**：`KeyEntry` 保留编码 `raw`，`get_string_list` 先按未转义 `;` 切原始值再逐元素解码；17 元素混合样本（`;` `,` `\` `\n` `\t` 前后导空格 空元素 CRLF Unicode）磁盘 roundtrip 经 Rust 探针 + GLib 2.72.4 `g_key_file_get_string_list` 双口径逐值一致；`is_list`/`set_raw`/`remove_raw` 契约自洽无二次反转义。
- **m1/m3/m4/m5 关闭**：double 仅容忍前导空白、尾随/双侧拒绝；6 个 setter 改回冻结 `()` 签名（非法名 no-op、不 panic、不误建组，外壳无签名漂移）；bool 原始串精确匹配（`True` 真、`True ` 假）；组名周边空白保留、locale `@`/`.` 拒绝、`-`/`_`/字母数字接受；均有负向/边界单测且 GLib 探针逐项一致。
- **m2 部分关闭**：`\,` 已拒绝；纯字符串 `\;` 宽松解码残余登记为 R-9（OBS，规格 §2.6 已把 `\<sep>` 列为识别序列且 `Option` API 无错误通道，不违背规格）。
- 剩余仅 OBS（不阻断）：o1 权限位断言、o2 重复组模型、o3 条件键 R-2、o4 oracle 不回写、o5 dump 门控、o6 `KeyNotFound` 预留、o7 setter 非法名静默 no-op、o8 verify 措辞严于实现；o1/o5/o7 留后续相邻任务。
- 合并记录：`5c7186b8 merge: T2.6 config and print config io`（reimpl）；合并后集成复跑 `ct-storage` **125 passed**、10 fixtures compare `difference_count=0`、`scripts/check.sh` 全绿。
