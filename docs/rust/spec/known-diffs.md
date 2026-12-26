# 已知差异（known-diffs.md）

> 规则（计划 §12）：每一处与原版的已知差异都要登记，含证据等级、影响、处置结论（接受 / 修复 / 转后续版本）。每次 Gate 必须复核本文件。
> 复核日期：2026-12-27（M1 Gate 前复核，覆盖 T1.1–T1.7）；复核人：A0；AH 已确认放行 M1 Gate。

## 证据等级

- `[S]`：上游源码/规格对照（上游 `master @ 1d4923ea`，v1.7.4 时代源码与历史提交）。
- `[T]`：fixtures 实测（`crates/ct-testkit/fixtures/`，10 个可读 fixtures 全量 exact diff 0 差异）。
- `[R]`：由规格/任务卡推理或后续任务约定，尚未有独立运行期证据。

## 1. 产品读路径已知差异

| 编号 | 任务 | 差异摘要 | 证据等级 | 影响 | 处置 |
| --- | --- | --- | --- | --- | --- |
| KD-01 | T1.3 / T1.4 | `.ctd` 单文件 XML 重复 `unique_id`：上游 `7fb5f99b` 自动重新分配 id；Rust 只读加载报 `DuplicateNodeId`，不修改输入 | `[S]` | 含重复 id 的损坏 `.ctd` 无法打开；不静默改号 | 接受（读侧只读安全口径）；T2.2 写侧必须按上游写路径规则处理重复 id（`ctd-schema.md` §0/§6） |
| KD-02 | T1.3 / T1.4 | 空 `<table>`：上游 `6fd65746` XML 解析阶段拒绝；Rust 保留 `Table.text` 原文，不在读入时拒绝 | `[S]` | 空表可读入并在模型中保留原文；结构校验后移 | 接受（读侧）；T2.2 写出时按上游规则校验/处理（`ctd-schema.md` §0 差异 2） |
| KD-03 | T1.3 / T1.6 | 非 UTF-8 与坏 XML 恢复：上游 `convert_if_not_utf8` 转码并对坏字符/坏 XML sanitize 后重试；Rust 单 `.ctd` 仅接受 UTF-8，非法 UTF-8 报 `InvalidUtf8`、XML 语法错误报 `Xml`，不自动修复 | `[S]` | 非 UTF-8 或 XML 语法损坏的 `.ctd` 会失败；UTF-8 BOM 支持 | 接受（只读边界，见 `ctd-schema.md` §0 差异 3）；多文件目录行为见 KD-15；后续若做编码恢复另立任务 |
| KD-04 | T1.3 / T1.6 | `ImageEmbFile.file_name`（及多文件 `filename`）读取期保留 XML `filename` 原文，不调用上游 `sanitize_filename` | `[S]` | 恶意/异常文件名不会在读模型时消毒，存在路径穿越风险 | 接受（模型保真）；提取/导出/UI 落盘层（T3.x/T5.x）必须调用与上游 `sanitize_filename` 等价的 basename 消毒，禁止直接拼路径（`ctb-schema.md` §6、`multifile-schema.md` §5） |
| KD-05 | T1.3 / T1.4 | `underline="double"`：`ct-core` `SpanStyle.underline` 为 `bool`，仅承载 single；上游 XML 可写 `single`/`double` | `[S]` | 往返（T2.2/T2.4）会丢失 double underline 区分 | 接受当前 core v1.0 冻结；转后续（T2.2/T2.4 前由 AH/A0 决策是否扩展 `ct-core`；当前仅记录，不擅自改核心契约） |
| KD-06 | T1.4 | `invisible="h1".."h6"` 折叠标题层级：`ct-core` `SpanStyle.invisible` 为 `bool`，仅保留真假；上游该属性同时承载折叠标题层级 | `[S]` | 读入与往返会丢失 `h1..h6` 层级，仅保留“是否 invisible” | 接受当前 core v1.0 冻结；转后续（T2.2/T2.4 往返覆盖与 T5.x 折叠标题编辑前评估扩展 core；`richtext-markup.md` §9.1） |
| KD-07 | T1.4 | `strikethrough` 解析：上游 GUI 侧仅精确 `"true"` 识别为 strike；Rust 规格额外接受大小写不敏感 `"1"`（及 `"true"`） | `[S]` | 对 `strikethrough="1"` 的输入会识别为真；当前 fixtures 未触发 | 接受（兼容上游 API 风格 `is_str_true`；写侧建议统一输出 `true`，T2.2 验证） |
| KD-08 | T1.4 / T2.2（预留） | 富文本属性落盘顺序：上游 `CtCurrAttributesMap` 为 `unordered_map`，顺序由哈希迭代决定；本规格渲染固定按 `TAG_PROPERTIES` 顺序 | `[S]` | 序列化字符串属性顺序可能与原版不同，语义 IR 等价；解析侧顺序不敏感 | 接受（按 D1 语义等价验收）；T2.2/T2.4 以语义 roundtrip 为准，不要求逐字节相同 |
| KD-09 | T1.4 | 脚注 token `[^...]` 未结构化，按原文回写；`richtext-markup.md` §3 明确标为未实现 | `[S]` | 脚注不解析为结构化链接/节点，保留原始标记文本 | 接受（M1 范围）；T5.x 富文本编辑前再评估是否结构化 |
| KD-10 | T1.5 | 加密容器扩展名匹配：Rust 外层/内层扩展名为 ASCII 大小写不敏感（如 `.CTX/.CTZ` 可读）；上游 `CtDocType` 后缀判断基于固定小写常量 | `[S]` | 仅扩大接受范围，读出内容不变；不改变格式字节 | 接受（宽松兼容，非格式差异；`crypt-container.md` §8.1） |
| KD-11 | T1.5 | 归档条目布局：上游 `7za e` 将目录条目内容扁平化到临时目录后检查唯一文档；Rust 要求归档恰好一个普通文件条目，含目录/额外条目返回 `UnexpectedEntryCount`/`InvalidEntry` | `[S]` | 含目录条目的手制 7z 容器可能被 Rust 拒绝；CherryTree 自产单文件容器不受影响 | 接受（读侧收紧）；T2.3 写侧产出单条目并用原版 `cherrytree` CLI 互读验证 |
| KD-12 | T1.6 | 缺失根 `subnodes.lst`：上游 `get_child_nodes_dirs` 返回空列表，打开空文档；Rust 报 `MissingRootIndex` 错误 | `[S]` | 拷贝不完整/选错目录会明确失败，不误判为空文档 | 接受（任务卡冻结，防静默清空；`multifile-schema.md` §8.1） |
| KD-13 | T1.6 | 缺失/非法/不安全 blob：上游 warn 并丢弃 widget（`_create_image_from_xml` 返回 nullptr）；Rust 报 `InvalidSha256`/`MissingBlob`/`UnsafeBlob` 硬错误 | `[S]` | 损坏目录不会静默丢内容，调用方可诊断；读取失败不产生半截文档 | 接受（可复现/可诊断优先；`multifile-schema.md` §8.2） |
| KD-14 | T1.6 | 备份恢复：上游解析失败后遍历 `.before`/`~` 备份目录最多 100 次，命中则复制回原文件并把坏文件改名 `_BAD.xml`；Rust 不做备份搜索、不写盘 | `[S]` | 不会自动恢复历史备份，也不会回写/改名用户文件 | 接受（只读加载器不写盘）；转后续（T2.5 备份/恢复功能范围评估，读路径不引入写盘） |
| KD-15 | T1.6 | 多文件节点 XML 兜底：上游 sanitize 重试 + safe_parse（失败再备份恢复）；Rust 仅对 XML 语法层错误走 header-only 兜底（保留 `<node>` 头属性、丢弃原 `readonly` 并强制 `1`、正文单块 `PARSING ERROR`），语义投影错误（`InvalidBase64`/`InvalidAnchorOffset` 等）直接上抛 | `[S]+[T]`（`SourCherry` 实测） | 坏 XML 节点可打开但正文丢失为 `PARSING ERROR`；不掩盖真实语义错误 | 接受（T1.6 冻结语义，T1.7 canonical 一致；`multifile-schema.md` §5、`canonical-dump.md` §7） |
| KD-16 | T1.6 | 多文件重复节点 id：上游整树解析后 `node_id_get()` 自动分配新 id；Rust 报 `DuplicateNodeId` | `[S]` | 含重复 id 的目录无法打开；不修改输入 | 接受（读侧不修改输入；对齐 KD-01）；T2.3 写侧按上游写路径规则处理 |
| KD-17 | T1.6 | 多文件 CSV 数值解析：上游 token 含 `0x` 按 16 进制、空/非法 token 回退 0；Rust 严格十进制 i64、容忍空白，非法/`<=0`/重复报错 | `[S]` | 旧目录索引中的 hex 或 0 值会被拒绝，避免静默 0 污染树结构 | 接受（结构安全口径；`multifile-schema.md` §8.5） |
| KD-18 | T1.6 | 无 `sha256sum` 的多文件嵌入文件：上游不读 blob，rawBlob 留空，UI 从 `pathLastMultiFile` 按文件名回查磁盘；Rust 仅按内联 base64 语义解析，不按文件名回查磁盘 | `[S]` | 旧格式多文件缺 `sha256sum` 时 blob 为空；避免读取期路径猜测与越界 | 接受（读取期不做磁盘文件名猜测；`multifile-schema.md` §8.6）；旧格式兼容需求由后续任务评估 |
| KD-19 | T1.6 / T2.3 | 多文件写出：T1.6 只读加载，不实现目录布局/索引/sha256 命名写出；上游为完整 save | `[R]`（任务边界） | 当前 Rust 尚不能写多文件目录；不影响读路径 | 接受（M1 范围）；转 T2.3 实现并复现 sha256 命名与目录布局 |

### M1 复核结论

- 上表 19 项均已对照 `ctb-schema.md`、`ctd-schema.md`、`richtext-markup.md`、`crypt-container.md`、`multifile-schema.md`、`canonical-dump.md` 与各任务报告逐项核验，来源与规格一致，无未登记遗漏。
- 其中 KD-01、KD-02、KD-05、KD-06、KD-14、KD-16、KD-19 明确移交 M2（T2.2/T2.3/T2.4/T2.5）处理；KD-04 移交提取/导出/UI 落盘层；其余为只读安全收紧或兼容宽松项，均已接受。
- **无阻断 M1 Gate 的差异**；`[T]` 实测覆盖 10 个 fixtures 全部 `exact=true, difference_count=0`。

## 2. 验证工具/规格未决项（非产品读路径行为，记录备查）

> 来源：T1.7 C2/AV 独立复核（PASS with minors）与 `canonical-dump.md` §12；不改变产品读路径行为，但会影响后续扩展 compare/写侧时的测试口径，随 M2 相关任务跟踪。

| 编号 | 位置 | 摘要 | 证据等级 | 影响 | 处置 |
| --- | --- | --- | --- | --- | --- |
| H-01 | T1.7 `compare.rs`/`main.rs` | 单 fixture 模式格式不支持/文件缺失/加载解析错误仅 stderr 裸串，未构造带 `error` 字段的 `CompareReport` JSON；全量模式会收入报告 | `[T]`（C2 实测） | 单 fixture 错误时输出 schema 与全量模式不一致 | 转后续（M2 首批 ct-testkit 相关任务修复或规格明确允许裸串） |
| H-02 | T1.7 单测 | 负向单测仅固化 `/name` 篡改；blob sha/len、offset、is_light、bookmark 缺失、共享 clone、`.ctd`/`.ctx`/`.ctz` 篡改未固化 | `[T]`（C2 探针已证明引擎可检出） | 后续重构可能削弱真值独立性而无回归拦截 | 转后续（T2.4 往返/加固任务优先补测） |
| H-03 | T1.7 `compare_ctb.rs` | `.ctb` 真值 `is_light` 仅识别 `"1"` 未接受 `"true"`；`justification` 空/缺省/未知未归一为 `"left"` | `[S]`（规格 §2.4–§2.6 允许 `1`/`true`） | 当前 fixtures 全为显式 `left` 且 `is_light="1"`，未触发差异；未来数据可能误报 | 转后续（出现对应数据或 M2 加固时补齐） |
| H-04 | T1.7 `unify.rs` | 路径归一化（`/tmp/...`→`<TMP>`、其他绝对路径→`<ABS>`）未实现 | `[R]` | 当前 fixtures 无本地绝对路径字段，未触发差异 | 转后续（出现绝对路径字段前补齐） |
| H-05 | T1.7 `unify.rs`/`compare_ctd.rs`/`compare_ctb.rs` | 折叠态 header anchor 的 `link` 未按规格输出 `"state:coll"`，两侧恒为 `""` | `[S]` | 当前 fixtures 无折叠标题锚点，未触发差异 | 转后续（补合成 fixture 时一并实现） |
| H-06 | T1.7 `canonical-dump.md` §8.2/§12 | 目录型多文件规范列表哈希与 `CanonicalDump` 信封未接入 compare；`source_sha256` 不进 `CompareReport`（§8.1/§9.1 明确） | `[R]` | 不影响 10 fixtures exact diff 结论；目录哈希的既有向量单测尚未落地 | 转后续（D1 语义验收不依赖；后续按 §8.2 提案补已知向量单测） |
| H-07 | T1.7 `main.rs` | T1.2 基线旧 CLI 子命令 `list`/`hash` 移除；`list_fixtures`/`sha256_file` 仍在 `lib.rs` 导出并有单测 | `[T]`（C2 确认仓库内无其他调用方） | 外部脚本若依赖旧子命令会失效；当前仓库无调用方 | 接受（当前无依赖；如需兼容由需要方提出并保留子命令） |
| H-08 | T1.7 `unify.rs` | 模型投影 `shared_master_id.map_or(0, …)` 把 `None` 归为 `0`，而 `.ctb` SQLite 真值保留 `NULL→null`；模型层无法区分 NULL 与 0（T1.2 同样只把 `>0` 当共享） | `[T]` | 实际 10 fixtures 无 diff；仅模型层信息少一维 | 接受（记录为已知口径限制；模型层若未来保留 NULL/0 区分再同步调整） |

### 工具项复核结论

- H-01–H-08 均不属产品读路径行为差异，不阻塞 M1 Gate；无 BLOCKER/MAJOR。
- 建议在 M2 的 T2.4（往返/加固）或专门测试加固任务中优先关闭 H-02、H-03、H-01；其余随相关功能出现时处理。