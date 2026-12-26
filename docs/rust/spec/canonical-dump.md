# Canonical dump 规范（v0.1，T0.5）

> 目的：给 `.ctb` / `.ctd` / 多文件 / 加密文档提供可重复、可 exact diff 的结构快照，供 L1/L2/L3 验收使用。字段定义随 T1.1 核心契约冻结；本文件定义**信封、顺序与归一化规则**。

## 1. 信封（T0.5 已固化）

`ct_testkit::CanonicalDump`：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `schema_version` | u32 | 当前为 `1`（`CANONICAL_DUMP_SCHEMA_VERSION`） |
| `source_sha256` | string | 源文档原始字节的小写 hex SHA-256；目录型多文件为各文件 `path\0sha256` 的规范列表哈希 |
| `document` | object | 文档载荷，结构见 §2 |

序列化规则：UTF-8，`serde_json::to_string_pretty`（两空格缩进），非 ASCII 字符原样输出，结尾追加一个换行。字段顺序固定为信封顺序，再按 §2 的固定顺序。

## 2. document 载荷（T1.7 填充）

```json
{
  "storage_kind": "ctb | ctd | ctx | ctz | multifile",
  "nodes": [
    {
      "node_id": 0,
      "name": "Node 0",
      "txt": "",
      "syntax": "",
      "tags": "",
      "is_ro": {"raw": 0, "custom_icon_id": 0, "is_readonly": false},
      "is_richtxt": {"raw": 0, "is_bold": false, "is_italic": false, "is_underline": false, "is_strike": false, "foreground_set": false, "foreground_rgb24": 0, "is_rich": false},
      "has_codebox": false,
      "has_table": false,
      "has_image": false,
      "level": {"raw": 0, "exclude_child_from_search": false, "exclude_me_from_search": false},
      "ts_creation": "<TS>",
      "ts_lastsave": "<TS>"
    }
  ],
  "codeboxes": [
    {"node_id": 0, "offset": 0, "justification": "left", "txt": "", "syntax": "", "width": 0, "height": 0, "is_width_pix": true, "do_highl_bra": true, "do_show_linenum": false}
  ],
  "grids": [
    {"node_id": 0, "offset": 0, "justification": "left", "txt": "", "col_min": 0, "col_max": 0}
  ],
  "images": [
    {"node_id": 0, "offset": 0, "justification": "left", "anchor": "", "png_sha256": "", "png_byte_len": 0, "filename": "", "link": "", "time": "<TS>"}
  ],
  "children": [{"node_id": 0, "father_id": 0, "sequence": 0, "master_id": 0}],
  "bookmarks": [{"node_id": 0, "sequence": 0}]
}
```

- `storage_kind` 与表/字段的最终命名以 `docs/rust/spec/core-model.md`（T1.1）为准；本文件只固定顺序、归一化和比较语义。
- `.ctd`、多文件格式缺失的表（如 `bookmarks` 不在 XML 中）按空数组或模型默认值输出，不省略字段。

## 3. 排序规则

| 集合 | 排序键 |
| --- | --- |
| `nodes` | `node_id` 升序 |
| `codeboxes`、`grids`、`images` | `node_id` 升序，其次 `offset` 升序；仍相同按规范化 JSON 字典序 |
| `children` | `father_id` 升序，其次 `sequence` 升序，其次 `node_id` 升序 |
| `bookmarks` | `node_id` 升序，其次 `sequence` 升序 |

## 4. 归一化规则（diff 前统一执行）

1. **时间戳**：`ts_creation`、`ts_lastsave`、`time` 等整数时间戳替换为字面量 `"<TS>"`；只有显式 `--with-timestamps` 时才保留原值。
2. **路径**：`/tmp/...` 等临时目录前缀替换为 `"<TMP>"`，其它绝对路径（以 `/` 开头或匹配 Windows 盘符）替换为 `"<ABS>"`；只替换完整的路径字段值，不改正文文本。
3. **文本**：以 UTF-8 解码后的原始内容比较，不做 Unicode 归一化（NFC/NFD 不互换），不折叠空白，不转换 `\r\n` 与 `\n`。无法按 UTF-8 解码的文本记录为 `{"hex": "<hex bytes>"}`。
4. **二进制块**（PNG、嵌入文件）：不内联 base64，统一表示为 `{"sha256": "<hex>", "byte_len": <n>}`；对应请求字段见 §2 的 `png_sha256`/`png_byte_len`。
5. **NULL 与空值**：数据库 NULL 输出 `null`，空字符串输出 `""`，二者不等价。
6. **布尔与位域**：同时输出 `raw` 位域整数与解包字段，避免不同解释器口径漂移。

## 5. 比较语义

- `exact diff`：两份 `CanonicalDump` 序列化后的 JSON 文本逐字节相等即 PASS；否则按 JSON Pointer（`/document/nodes/3/name`）输出差异清单。
- 任何为了让 diff 通过而放宽归一化规则（如忽略文本差异、忽略字段）的改动，必须记录到 `docs/rust/plan/decisions.md` 并经 AH 确认。
- `source_sha256` 用于确认比较对象未被改动；fixtures 只读。
