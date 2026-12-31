# 已知差异（known-diffs.md）

> 规则（计划 §12）：每一处与原版的已知差异都要登记，含证据等级、影响、处置结论（接受 / 修复 / 转后续版本）。每次 Gate 必须复核本文件。
> 复核日期：2026-12-27（M1 Gate 前复核覆盖 T1.1–T1.7，AH 已确认放行 M1；**M2 Gate 前复核覆盖 T2.1–T2.6 + fix-ctb-norm**，见 §3；M2 Gate 待 AH 确认）。复核人：A0。

## 证据等级

- `[S]`：上游源码/规格对照（上游 `master @ 1d4923ea`，v1.7.4 时代源码与历史提交）。
- `[T]`：fixtures 实测（`crates/ct-testkit/fixtures/`，10 个可读 fixtures 全量 exact diff 0 差异）。
- `[R]`：由规格/任务卡推理或后续任务约定，尚未有独立运行期证据。

## 1. 产品读路径已知差异

| 编号 | 任务 | 差异摘要 | 证据等级 | 影响 | 处置 |
| --- | --- | --- | --- | --- | --- |
| KD-01 | T1.3 / T1.4 | `.ctd` 单文件 XML 重复 `unique_id`：上游 `7fb5f99b` 自动重新分配 id；Rust 只读加载报 `DuplicateNodeId`，不修改输入 | `[S]` | 含重复 id 的损坏 `.ctd` 无法打开；不静默改号 | 接受（读侧只读安全口径）；T2.2 写侧已确认拒绝重复 id，不静默改号（`ctd-schema.md` §0/§6） |
| KD-02 | T1.3 / T1.4 | 空 `<table>`：上游 `6fd65746` XML 解析阶段拒绝；Rust 保留 `Table.text` 原文，不在读入时拒绝 | `[S]` | 空表可读入并在模型中保留原文；结构校验后移 | 接受（读侧）；T2.2 写出时已确认拒绝空表，不静默补行（`ctd-schema.md` §0 差异 2） |
| KD-03 | T1.3 / T1.6 | 非 UTF-8 与坏 XML 恢复：上游 `convert_if_not_utf8` 转码并对坏字符/坏 XML sanitize 后重试；Rust 单 `.ctd` 仅接受 UTF-8，非法 UTF-8 报 `InvalidUtf8`、XML 语法错误报 `Xml`，不自动修复 | `[S]` | 非 UTF-8 或 XML 语法损坏的 `.ctd` 会失败；UTF-8 BOM 支持 | 接受（只读边界，见 `ctd-schema.md` §0 差异 3）；多文件目录行为见 KD-15；后续若做编码恢复另立任务 |
| KD-04 | T1.3 / T1.6 | `ImageEmbFile.file_name`（及多文件 `filename`）读取期保留 XML `filename` 原文，不调用上游 `sanitize_filename` | `[S]` | 恶意/异常文件名不会在读模型时消毒，存在路径穿越风险 | 接受（模型保真）；提取/导出/UI 落盘层（T3.x/T5.x）必须调用与上游 `sanitize_filename` 等价的 basename 消毒，禁止直接拼路径（`ctb-schema.md` §6、`multifile-schema.md` §5） |
| KD-05 | T1.3 / T1.4 | `underline="double"`：`ct-core` `SpanStyle.underline` 为 `bool`，仅承载 single；上游 XML 可写 `single`/`double` | `[S]` | 往返（T2.2/T2.4）会丢失 double underline 区分 | 接受当前 core v1.0 冻结；转后续（T2.2/T2.4 已按豁免处理：写侧 `single`、生成器不产 double 语义；扩展 `ct-core` 另立任务） |
| KD-06 | T1.4 | `invisible="h1".."h6"` 折叠标题层级：`ct-core` `SpanStyle.invisible` 为 `bool`，仅保留真假；上游该属性同时承载折叠标题层级 | `[S]` | 读入与往返会丢失 `h1..h6` 层级，仅保留“是否 invisible” | 接受当前 core v1.0 冻结；转后续（T2.2/T2.4 已按豁免处理：生成器不产层级值；T5.x 折叠标题编辑前评估扩展 core；`richtext-markup.md` §9.1） |
| KD-07 | T1.4 | `strikethrough` 解析：上游 GUI 侧仅精确 `"true"` 识别为 strike；Rust 规格额外接受大小写不敏感 `"1"`（及 `"true"`） | `[S]` | 对 `strikethrough="1"` 的输入会识别为真；当前 fixtures 未触发 | 接受（兼容上游 API 风格 `is_str_true`；写侧建议统一输出 `true`，T2.2 验证） |
| KD-08 | T1.4 / T2.2（预留） | 富文本属性落盘顺序：上游 `CtCurrAttributesMap` 为 `unordered_map`，顺序由哈希迭代决定；本规格渲染固定按 `TAG_PROPERTIES` 顺序 | `[S]` | 序列化字符串属性顺序可能与原版不同，语义 IR 等价；解析侧顺序不敏感 | 接受（按 D1 语义等价验收）；T2.2/T2.4 以语义 roundtrip 为准，不要求逐字节相同 |
| KD-09 | T1.4 | 脚注 token `[^...]` 未结构化，按原文回写；`richtext-markup.md` §3 明确标为未实现 | `[S]` | 脚注不解析为结构化链接/节点，保留原始标记文本 | 接受（M1 范围）；T5.x 富文本编辑前再评估是否结构化 |
| KD-10 | T1.5 | 加密容器扩展名匹配：Rust 外层/内层扩展名为 ASCII 大小写不敏感（如 `.CTX/.CTZ` 可读）；上游 `CtDocType` 后缀判断基于固定小写常量 | `[S]` | 仅扩大接受范围，读出内容不变；不改变格式字节 | 接受（宽松兼容，非格式差异；`crypt-container.md` §8.1） |
| KD-11 | T1.5 | 归档条目布局：上游 `7za e` 将目录条目内容扁平化到临时目录后检查唯一文档；Rust 要求归档恰好一个普通文件条目，含目录/额外条目返回 `UnexpectedEntryCount`/`InvalidEntry` | `[S]` | 含目录条目的手制 7z 容器可能被 Rust 拒绝；CherryTree 自产单文件容器不受影响 | 接受（读侧收紧）；T2.3 写侧产出单条目并用原版 `cherrytree` CLI 互读验证 |
| KD-12 | T1.6 | 缺失根 `subnodes.lst`：上游 `get_child_nodes_dirs` 返回空列表，打开空文档；Rust 报 `MissingRootIndex` 错误 | `[S]` | 拷贝不完整/选错目录会明确失败，不误判为空文档 | 接受（任务卡冻结，防静默清空；`multifile-schema.md` §8.1） |
| KD-13 | T1.6 | 缺失/非法/不安全 blob：上游 warn 并丢弃 widget（`_create_image_from_xml` 返回 nullptr）；Rust 报 `InvalidSha256`/`MissingBlob`/`UnsafeBlob` 硬错误 | `[S]` | 损坏目录不会静默丢内容，调用方可诊断；读取失败不产生半截文档 | 接受（可复现/可诊断优先；`multifile-schema.md` §8.2） |
| KD-14 | T1.6 | 备份恢复：上游解析失败后遍历 `.before`/`~` 备份目录最多 100 次，命中则复制回原文件并把坏文件改名 `_BAD.xml`；Rust 不做备份搜索、不写盘 | `[S]` | 不会自动恢复历史备份，也不会回写/改名用户文件 | 接受（只读加载器不写盘）；T2.5 已实现显式备份/列出/轮转/恢复 API（`ct_storage::backup`），读路径仍不自动恢复、不产 `_BAD.xml` |
| KD-15 | T1.6 | 多文件节点 XML 兜底：上游 sanitize 重试 + safe_parse（失败再备份恢复）；Rust 仅对 XML 语法层错误走 header-only 兜底（保留 `<node>` 头属性、丢弃原 `readonly` 并强制 `1`、正文单块 `PARSING ERROR`），语义投影错误（`InvalidBase64`/`InvalidAnchorOffset` 等）直接上抛 | `[S]+[T]`（`SourCherry` 实测） | 坏 XML 节点可打开但正文丢失为 `PARSING ERROR`；不掩盖真实语义错误 | 接受（T1.6 冻结语义，T1.7 canonical 一致；`multifile-schema.md` §5、`canonical-dump.md` §7） |
| KD-16 | T1.6 | 多文件重复节点 id：上游整树解析后 `node_id_get()` 自动分配新 id；Rust 报 `DuplicateNodeId` | `[S]` | 含重复 id 的目录无法打开；不修改输入 | 接受（读侧不修改输入；对齐 KD-01）；T2.3 写侧已确认拒绝重复 id，不静默改号 |
| KD-17 | T1.6 | 多文件 CSV 数值解析：上游 token 含 `0x` 按 16 进制、空/非法 token 回退 0；Rust 严格十进制 i64、容忍空白，非法/`<=0`/重复报错 | `[S]` | 旧目录索引中的 hex 或 0 值会被拒绝，避免静默 0 污染树结构 | 接受（结构安全口径；`multifile-schema.md` §8.5） |
| KD-18 | T1.6 | 无 `sha256sum` 的多文件嵌入文件：上游不读 blob，rawBlob 留空，UI 从 `pathLastMultiFile` 按文件名回查磁盘；Rust 仅按内联 base64 语义解析，不按文件名回查磁盘 | `[S]` | 旧格式多文件缺 `sha256sum` 时 blob 为空；避免读取期路径猜测与越界 | 接受（读取期不做磁盘文件名猜测；`multifile-schema.md` §8.6）；旧格式兼容需求由后续任务评估 |
| KD-19 | T1.6 / T2.3 | 多文件写出：T1.6 只读加载，不实现目录布局/索引/sha256 命名写出；上游为完整 save | `[R]`（任务边界） | 当前 Rust 尚不能写多文件目录；不影响读路径 | **已关闭**：T2.3 实现 `multifile::save_multifile`（根 `subnodes.lst`/书签/节点 XML/共享/哈希命名 blob/镜像回滚），oracle 1.7.4 互读 exit 0、除 `index.html` title 外零差异（C PASS with minors） |

### M1 复核结论

- 上表 19 项均已对照 `ctb-schema.md`、`ctd-schema.md`、`richtext-markup.md`、`crypt-container.md`、`multifile-schema.md`、`canonical-dump.md` 与各任务报告逐项核验，来源与规格一致，无未登记遗漏。
- 其中 KD-01、KD-02、KD-05、KD-06、KD-14、KD-16、KD-19 明确移交 M2（T2.2/T2.3/T2.4/T2.5）处理；KD-04 移交提取/导出/UI 落盘层；其余为只读安全收紧或兼容宽松项，均已接受。
- **无阻断 M1 Gate 的差异**；`[T]` 实测覆盖 10 个 fixtures 全部 `exact=true, difference_count=0`。

## 2. 验证工具/规格未决项（非产品读路径行为，记录备查）

> 来源：T1.7 C2/AV 独立复核（PASS with minors）与 `canonical-dump.md` §12；不改变产品读路径行为，但会影响后续扩展 compare/写侧时的测试口径，随 M2 相关任务跟踪。

| 编号 | 位置 | 摘要 | 证据等级 | 影响 | 处置 |
| --- | --- | --- | --- | --- | --- |
| H-01 | T1.7 `compare.rs`/`main.rs` | 单 fixture 模式格式不支持/文件缺失/加载解析错误仅 stderr 裸串，未构造带 `error` 字段的 `CompareReport` JSON；全量模式会收入报告 | `[T]`（C2 实测） | 单 fixture 错误时输出 schema 与全量模式不一致 | **已关闭（T2.4）**：三类错误统一进 JSON `error` 字段 + 3 单测 + 独立 CLI 探针（exit 1，stdout 纯 JSON） |
| H-02 | T1.7 单测 | 负向单测仅固化 `/name` 篡改；blob sha/len、offset、is_light、bookmark 缺失、共享 clone、`.ctd`/`.ctx`/`.ctz` 篡改未固化 | `[T]`（C2 探针已证明引擎可检出） | 后续重构可能削弱真值独立性而无回归拦截 | **已关闭（T2.4）**：N1–N7 探针 + N8 写侧负向 7 用例（悬空 master/共享环/越界 offset/空表/瞬态 Link/非法 C0）；C 验证探针非空泛；残余 M4 early-return 守卫记入 §3 |
| H-03 | T1.7 `compare_ctb.rs` | `.ctb` 真值 `is_light` 仅识别 `"1"` 未接受 `"true"`；`justification` 空/缺省/未知未归一为 `"left"` | `[S]`（规格 §2.4–§2.6 允许 `1`/`true`） | 当前 fixtures 全为显式 `left` 且 `is_light="1"`，未触发差异；未来数据可能误报 | **已关闭（T2.4）**：`is_light` 接受 `"1"/"true"`（大小写不敏感、单双引号），justification 空/缺省/未知→`left`，回归向量齐 |
| H-04 | T1.7 `unify.rs` | 路径归一化（`/tmp/...`→`<TMP>`、其他绝对路径→`<ABS>`）未实现 | `[R]` | 当前 fixtures 无本地绝对路径字段，未触发差异 | 转后续（出现绝对路径字段前补齐） |
| H-05 | T1.7 `unify.rs`/`compare_ctd.rs`/`compare_ctb.rs` | 折叠态 header anchor 的 `link` 未按规格输出 `"state:coll"`，两侧恒为 `""` | `[S]` | 当前 fixtures 无折叠标题锚点，未触发差异 | 转后续（补合成 fixture 时一并实现） |
| H-06 | T1.7 `canonical-dump.md` §8.2/§12 | 目录型多文件规范列表哈希与 `CanonicalDump` 信封未接入 compare；`source_sha256` 不进 `CompareReport`（§8.1/§9.1 明确） | `[R]` | 不影响 10 fixtures exact diff 结论；目录哈希的既有向量单测尚未落地 | 转后续（D1 语义验收不依赖；后续按 §8.2 提案补已知向量单测） |
| H-07 | T1.7 `main.rs` | T1.2 基线旧 CLI 子命令 `list`/`hash` 移除；`list_fixtures`/`sha256_file` 仍在 `lib.rs` 导出并有单测 | `[T]`（C2 确认仓库内无其他调用方） | 外部脚本若依赖旧子命令会失效；当前仓库无调用方 | 接受（当前无依赖；如需兼容由需要方提出并保留子命令） |
| H-08 | T1.7 `unify.rs` | 模型投影 `shared_master_id.map_or(0, …)` 把 `None` 归为 `0`，而 `.ctb` SQLite 真值保留 `NULL→null`；模型层无法区分 NULL 与 0（T1.2 同样只把 `>0` 当共享） | `[T]` | 实际 10 fixtures 无 diff；仅模型层信息少一维 | 接受（记录为已知口径限制；模型层若未来保留 NULL/0 区分再同步调整） |

### 工具项复核结论

- H-01–H-08 均不属产品读路径行为差异，不阻塞 M1 Gate；无 BLOCKER/MAJOR。
- 建议在 M2 的 T2.4（往返/加固）或专门测试加固任务中优先关闭 H-02、H-03、H-01；其余随相关功能出现时处理。
- **M2 更新**：H-01、H-02、H-03 已由 T2.4 关闭（见上表）；H-04（绝对路径归一化）、H-05（折叠态 header anchor `link`）、H-06（多文件列表哈希/`CanonicalDump` 信封）、H-07（旧 CLI 子命令，接受）、H-08（NULL/0 模型口径，接受）保持原处置，不阻塞 M2。

## 3. M2 Gate 前复核（2026-12-27，覆盖 T2.1–T2.6 + fix-ctb-norm）

复核人：A0；依据：各任务 report + verify 独立 C 结论 + 本次 `reimpl` 全量复跑（`ct-storage` 205 passed、`ct-testkit` 39 passed、`compare`/`--with-timestamps` 10/10 exact、`roundtrip --all` exit 0：9 passed/1 excluded/0 failed，property 100/100，`check.sh` exit 0 workspace 306 passed）。

### 3.1 M1 移交项销账

| 条目 | M2 处置 | 证据 |
| --- | --- | --- |
| KD-01 / KD-02 / KD-16 | 写侧拒绝重复 id 与空表，不静默改号/补行；读侧保持原只读安全口径 | `verify-T2.2.md` §5；`verify-T2.3.md` |
| KD-05 / KD-06 | 按核心 v1.0 冻结接受；写侧仅输出可表达语义，T2.4 生成器不产 double/h1..h6，往返豁免登记于 `roundtrip.md` §3.3 | `T2.2.md`、`roundtrip.md`、`verify-T2.4.md` |
| KD-08 | 语义等价验收；属性顺序固定按 formatter，不要求字节相同 | T2.2/T2.3/T2.4 C 复核与 compare 10 exact |
| KD-14 | T2.5 实现显式备份/恢复 API；读路径仍不自动恢复/不写 `_BAD.xml` | `verify-T2.5.md`（C PASS，33 backup tests） |
| KD-15 | T2.4 `roundtrip --all` 将 `SourCherry` 显式登记 `status=excluded` + KD-15 note，不静默跳过 | `verify-T2.4.md` §2、C 报告 `/tmp/ct-t24-c-review.md` |
| KD-19 | **已关闭**：T2.3 `save_multifile` 实现；oracle 1.7.4 写出目录互读 exit 0，除 `index.html` `<title>` 随文件名外零差异 | `verify-T2.3.md` §8（C PASS with minors） |

### 3.2 M2 新登记项（均不阻断 M2 Gate）

| 编号 | 来源 | 内容 | 处置 |
| --- | --- | --- | --- |
| MD-01 | T2.1 F-01/F-02（已关闭） | 过渡桥接曾导致单 span 富文本丢字/实体 Markup、跨来源 offset 二次加 k；根因 `ctb/read.rs` 占位未解析 markup/未归一化 + `ctb/write.rs` 按 `storage_kind==Ctb` 豁免 | **已关闭**：`fix-ctb-norm`（`e1f2c33f`，merge `f9c05d77`）修 reader/writer，C PASS with minors；T2.4 翻转 3 探针后 `roundtrip --all` 0 failed。详见 `fix-ctb-normalization.md`、`verify-T2.1.md` §7 |
| MD-02 | fix-ctb-norm MINOR-2 / OBS | ctb reader 负 raw offset 拒绝 vs ctd reader 非负钳到 0 口径差异；`CtbWriteError::Markup` 生产不可达；`R=O+k` 可后续改 `checked_add`；逐节点全表扫描 | 接受/后续硬化（不改变现有 fixtures 行为；规格层后续统一负值口径） |
| MD-03 | T2.2 OBS-3/4/5/6 | 无系统级故障注入；保留表格片段仅 row/cell 子串检查+C0 扫描、不做 XML 良构解析；递归深度与 `offset+k` 边界未压测（T2.4 生成器设上界）；共享空节点标签形式差异 | 接受（设计口径）；故障注入/畸形片段后续硬化，T2.4 生成器按上界覆盖 |
| MD-04 | T2.3 MINOR-1/2 | `multifile/write.rs` 复刻 ctd 渲染/校验原语（当前逐行等价，漂移风险）；multifile `node.xml` 槽位行多 4 空格前缀（语义/读侧不受影响） | 接受；后续任务上提共享 `pub(crate)` 原语并统一 prettifier，不阻断 |
| MD-05 | T2.5 OBS | aside 交换掉电窗口（POSIX 无目录级原子替换）；无 rename/sync 故障注入；非 UTF-8 文件名缺口、目录 mtime 不保留、并发/TOCTOU 调用方串行化；R2 N1–N3 边界 | 接受（T4.x 集成时评估目录双写/校验；调用方串行化） |
| MD-06 | T2.6 R-9 / OBS | 纯字符串 getter 层 `\;` 宽松解码（`Option<&str>` 无错误通道，解析层保留 raw 编码解码；规格 §2.6 已登记）；重复组模型/条件键/权限位断言等 OBS | 接受（R-9 登记；M1 已关闭、m1–m5 已关闭；后续 API 演进再收严） |
| MD-07 | T2.4 M2–M7 | property 计数回路仅同来源同格式（G11 跨来源由 F-02 探针覆盖）；ctb/ctx 目标生成器保持纯文本；N1/N3/N5 early-return 守卫；CLI `--all`/`--fixture` 未互斥、非法数字走 clap 裸串、excluded 单例 exit 1；生成器仅前向共享/无悬空书签 | 接受/下迭代补强（C 已确认无测试内绕过，property 覆盖率真实；M1 `property.failures` 字段已补登 `roundtrip.md` §2.1，M6 过时注释已清理） |
| MD-08 | T2.4 残余 | 无系统级故障注入；临时目录并发/进程隔离边界；`--case <index>` 单例复跑未实现（以 `--seed/--cases` 全量复跑定位） | 接受（规范 §5.2.1 已允许后续扩展） |
| MD-09 | 工具/规格 | H-04 路径归一化、H-05 折叠态 header anchor `link`、H-06 列表哈希/`CanonicalDump` 信封仍未实现（当前无 fixture 触发）；T2.4 `property.failures` 已文档化 | 转后续（不阻塞 M2；出现对应数据前补齐） |

### 3.3 M2 复核结论

- 产品读路径已知差异 KD-01–KD-18 保持逐项登记，无新增未登记差异；KD-19 关闭。
- M2 所有临时代码/过渡桥接项（T2.1 F-01/F-02）已根因修复关闭，无遗留 `legacy_ctb_projection` / 占位启发式。
- 各任务独立 C 结论：T2.1 PASS with minors（桥接已由 fix 撤销）、T2.2 PASS、T2.3 PASS with minors、T2.5 PASS、T2.6 PASS、T2.4 PASS with minors、fix-ctb-norm PASS with minors；全部 0 BLOCKER / 0 MAJOR / 0 未关闭前序 MINOR。
- 实测基线：`compare` 10 fixtures exact 0 diff；`roundtrip --all` 9 passed + `SourCherry` excluded（KD-15 note）+ property 100/100；`check.sh` 门禁全绿。
- **无阻断 M2 Gate 的已知差异；M2 Gate 自动判定可 PASS，待 AH/北仑人工确认后合入 `RustCT` 并打 tag `m2`。**
## 4. M3 Gate 前复核（2026-12-27，T3.1/T3.2/T3.3/T3.5/T3.6；T3.4 受阻）

复核人：A0；依据：各任务 spec/report/verify + 独立 C 审查（`/tmp/ct-t31-c-review.md`、`/tmp/ct-t32-c-review.md`、`/tmp/ct-t33-c-review.md`、`/tmp/ct-t35-c-review.md`、`/tmp/ct-t36-c-review.md`）与 `reimpl` 全量复跑。T3.4 因新增 PDF/字体依赖待 AH 选型（见 `blockers.md`），本批未含其实现。

### 4.1 T3.1 `ct-search` 已知差异（KD-S1–KD-S7，均不阻断）

| 编号 | 位置 | 摘要 | 证据等级 | 影响 | 处置 |
| --- | --- | --- | --- | --- | --- |
| KD-S1 | `ct-search` v1 | 不支持正则、多词 AND/OR、忽略变音符、时间过滤、方向/选区迭代、替换串反向引用 | `[S]` | 仅字面量子串匹配 | 接受（M3 headless 边界）；T5.11 编辑器接入时按需补 |
| KD-S2 | `ct-search` 匹配 | 名称与标签拆为独立字段；跨 `name + 空格 + tags` 分界的模式不命中 | `[R]` | 语义影响小 | 接受 |
| KD-S3 | `ct-search` 替换 | 跨 span 替换沿用首 span 样式，未复刻上游区间标签并集套用 | `[R]` | 替换文本样式可能较上游简化 | 接受；待 core 具备 span 标签合并能力后对齐 |
| KD-S4 | `ct-search` 大小写/词边界 | Rust `to_lowercase` / `is_alphanumeric` 近似 ICU/PCRE，Turkic/连字符/emoji 边界可能不同 | `[R]` | 少数边缘匹配差异 | 接受并已单测固化近似口径 |
| KD-S5 | `ct-search` 表格/File-Fold | 表格仅按原始 XML 文本查找，不支持单元格级；File/Fold 链接目标不替换 | `[S][R]` | 表格/文件链接替换受限 | 接受；依赖结构化表格访问器后续任务 |
| KD-S6 | `ct-search` 不可替换字段 | 标签串、嵌入文件名、锚点名只查找不替换；与上游一致（非语义差异，记录备查） | `[S]` | 无 | 接受 |
| KD-S7 | `ct-search` LinkTarget | 未启用 `ct-format` path 依赖，采用内联 Webs/Node 前缀与 base64 解码近似；未做 `LinkTarget::parse/to_raw` roundtrip | `[S][R]` | 特殊控制字符/边界序列化可能与 ct-format 微差 | 接受（B/C 复核一致）；后续批准依赖后替换并补 roundtrip 单测 |

### 4.2 T3.2 TXT 导出已知差异（不阻断）

| 编号 | 摘要 | 处置 |
| --- | --- | --- |
| KD-TXT-01 | `export_txt_document` 纯 IR 入口无源文档名，单文件 stem 固定 `document`；`export_txt_dir` 使用源基名 | 接受（API 口径，verify 固化） |
| KD-TXT-02 | 文件名去重键用 `to_lowercase()` 近似上游 NFC+casefold；层级名按 UTF-8 字节计量并预留 `.txt` 4 字节（stem 预算 138；上游按 UTF-16/142 字节） | 接受（可复现优先；极端 Unicode 长度差异后续） |
| KD-TXT-03 | 加密容器缺口令返回 `InvalidOption`（上游 CLI 退出码/文案未稳定取证） | 接受；T3.6 按 CLI 退出码口径处理 |
| KD-TXT-04 | 表格间单空格行/空文档/全净化字符名等极端样例无上游 fixture，以合成向量固化；`h_rule` 冻结 33 个 `~`（不读配置自定义） | 接受；配置集成后复核 |
| KD-TXT-05 | 扁平 `txt*.rs` 用 `#[path]` 声明子模块；oracle 门以绝对路径/`CT_ORACLE_BIN` 回退，缺失时跳过 | 接受（仅组织/测试口径） |

### 4.3 T3.3 HTML 导出已知差异（不阻断）

| 编号 | 摘要 | 处置 |
| --- | --- | --- |
| KD-20（D-10） | 目标父级为已存在普通文件：上游静默无产出，Rust 收紧为 `InvalidOutputPath` | 接受（落盘安全收紧）；待 M3 Gate 确认 |
| KD-HTML-01（D-1） | 代码型节点/codebox 上游有语法高亮 `<span style="color:…">`；Rust core 模型无高亮 span，输出无色 `<pre>`/`<div class="codebox">` | 接受；后续 core 支持高亮后再补齐（结构/清单/富文本已对齐） |
| KD-HTML-02（D-2/D-3） | `ImageLatex` alt 用相对路径 `images/<id>-<n>.png`；占位图为自生成 1×1 透明 PNG（68 B），非上游 `ct_warning` 48×48；不调用 latex/dvipng 子进程 | 接受（M3 不调子进程；PDF/LaTeX 栅格化转后续） |
| KD-HTML-04（D-4） | File/Fold 相对路径 canonical 留 T3.6 组装层；导出层仅持 basename | 接受（分层职责） |
| KD-HTML-05（OBS-7） | 内嵌 PNG 按原始 blob 落盘，上游经 GdkPixbuf 重编码导致字节差异（如 MULTI `2-1.png`）；结构/像素语义一致 | 接受（原样保留 byte 更保真） |
| KD-HTML-06 | `base64` 为预置依赖但 v1 未 `use`；T3.6 合入后清理，不在本任务改 Cargo | 接受（依赖预置待清理） |
| KD-HTML-07 | 无 fixture 触发的 `[O]` 分支（嵌套列表、RTL、invisible、`index_in_page=false`、书签、`roots` 子树）已按源码实现但行为断言暂缺 | 转后续补 fixture；不阻断 |

### 4.4 T3.5 导入器已知差异（KD-IM-01–KD-IM-10，均不阻断）

| 编号 | 摘要 | 处置 |
| --- | --- | --- |
| KD-IM-01 | 图片不嵌入：data-URI/HTTP/本地图片不解码为 PNG blob；MD alt 保留、其他 widget 丢弃 | 接受（v1 无 `image`/`png` 依赖与网络）；后续解码 crate 补 |
| KD-IM-02 | 编码仅 UTF-8（BOM 剥离，非法报 `Decode`）；不转码 UTF-16/32、Windows-1252，不嗅探 | 接受（离线依赖边界） |
| KD-IM-03 | HTML/MD 表格降级纯文本行（单元格 `" | "` 连接），不生成 `AnchoredObject::Table` | 接受（结构化表格转后续） |
| KD-IM-04 | 节点时间戳 `ts_creation/ts_last_save = 0`（上游 `time(nullptr)`） | 接受（确定性优先；上层挂载时可补） |
| KD-IM-05 | 颜色解析简化：近黑/近白丢弃与对比度保证未实现，颜色串透传 | 接受（渲染差异，后续颜色工具补齐） |
| KD-IM-06 | 目录条目按文件名字典序（上游 `Glib::Dir` 顺序不定） | 接受（可复现优先） |
| KD-IM-07 | Tomboy notebook 父节点归并：v1 同名归并为单父，上游逐 note 包一层 | 接受（树层级可能差一层；现有合成向量固化） |
| KD-IM-08 | 无 GUI 交互：不弹父节点/编码/下载对话框；产物为游离 `Document` | 接受（调用方/T6.x 负责挂载） |
| KD-IM-09（O1） | KeepNote 对回收站小写 `trash` 也做大小写不敏感排除（上游字面仅 `__TRASH__`/`__NOTEBOOK__`；fixture 实际为 `trash/`） | 接受（跟随 fixture/规格 §6.6；若后续严格上游可回退） |
| KD-IM-10（O3） | Zim/KeepNote 按上游运行时丢弃无内容顶层包装节点（与规格 §3.2 文字表述的“保留”略有出入） | 接受（与上游 `ct_actions_import.cc:483-489` 一致） |

### 4.5 T3.6 CLI 已知差异（不阻断）

| 编号 | 摘要 | 处置 |
| --- | --- | --- |
| KD-CLI-01（D-1） | 导出批次中任一文件失败：上游逐文件 try/catch 继续且最终 exit 0；v1 收紧为 exit 1 | 接受（失败可感知；M3 Gate 人工确认） |
| KD-CLI-02（D-3） | `--version` 上游输出 `CherryTree 1.7.4`；v1 输出 workspace 版本（`0.1.0`） | 记录待 A0/AH 最终确认展示策略；不阻断 |
| KD-CLI-03 | 无参数启动上游开 GUI；v1 headless 无可执行动作 exit 2；未知/未实现选项（duplicate/name/pdf/new_window/secondary_session）exit 2；`--node-id`/`--node` 仅解析与冲突校验，聚焦动作预留 | 接受（headless 范围冻结；写操作留后续） |
| KD-CLI-04 | oracle TXT 单文件及部分加密失败路径在沙箱挂起（timeout 124），CLI 退出码/文案以规格 §5 + 单测固化 | 接受（证据等级 `[S]+[T]`，缺口令 `[O]` 未定） |

### 4.6 M3 复核结论

- T3.1/T3.2/T3.3/T3.5：独立 C 审查最终 PASS / PASS with minors，所有 BLOCKER/MAJOR 已闭环；T3.6 独立 C PASS with minors，合并前将补齐 4 项 MINOR。无未登记的产品差异。
- **T3.4（PDF 导出）受阻**：A 阶段 spike/规格/任务卡已入库，但离线锁定依赖无 PDF/字体/排版库，需 AH 按 `docs/rust/plan/blockers.md` 选择 P1/P2/P3 并批准新增依赖；T3.4 未实现，M3 Gate 不能判定通过，待 AH 决策后继续。

### 4.7 T3.4 PDF 导出已知差异（P2 printpdf 0.14.0，AH 2026-12-27 选定，均不阻断 M3 Gate）

| 编号 | 摘要 | 证据等级 | 处置 |
| --- | --- | --- | --- |
| KD-PDF-01 | 行内空白/换行度量与上游 Pango 不同（MULTI 38 页 vs oracle 37 页；字符集合覆盖 1.00，不丢字） | `[T]` | 接受（P2 纯 Rust 排版度量差异；spec §7.4 允许） |
| KD-PDF-02 | 代码框/表格未做行内/单元格二分切分；超高行整体跳页 | `[R]` | 接受（不丢文本；跨页细分转后续） |
| KD-PDF-03 | RTL/双向文本未实现，按 LTR 输出 | `[R]` | 接受（M3 范围外；后续补） |
| KD-PDF-04 | 内嵌文件附件图标未绘制（仅文件名标签；test_doc/mimetype 图片计数各少 1） | `[T]` | 接受（缺上游图标资产；不影响文本/链接） |
| KD-PDF-05 | File/Fold 相对路径 URI 不补 `file://` 前缀（按 oracle 真值） | `[T]` | 接受（与 oracle 一致；spec §5.4 已回填） |
| KD-PDF-06 | 未启用 printpdf `text_layout` 特性，整字体嵌入不能子集化（单份约 6.30–6.53 MB；`pdffonts sub=no`） | `[T]` | 接受（避免引入 azul-layout 额外依赖；后续评估子集化瘦身） |
| KD-PDF-07 | 单趟排版导致**前向内部 Node 链接**被误判为缺失而降级纯文本（`node_page` 仅当前/已渲染节点入表；`include_node_name=false` 时内部链接均降级）；当前 M3 fixtures 仅回溯/自引用未触发，文本不丢 | `[R]`（C 审查指出） | 接受为已知限制/后续修复（C 判为非阻断跟进项；按北仑提速指令不扩大 T3.4 返工范围，后续 PDF 迭代优先改两趟排版） |
| KD-PDF-08 | C 非阻断 MINOR 汇总：跨度背景色未渲染、ImageAnchor 未留占位空格、EmbFile 标签未加粗、代码框跨页边框不连续、Web URL 未 XML 转义（当前 fixtures 未触发）、超长不可断词横向溢出、子树 happy path 缺 fixture | `[R]`（C 审查） | 记录不返工；后续 PDF/字体增强任务处理 |

### 4.8 M3 复核结论（T3.4 收口后更新）

- T3.4 经 AH 选定 P2 `printpdf 0.14.0`（`decisions.md` D7），B 提交 `c8a1d5a6`/`f8b1f27c`，A0 预置 `4827313f`，合并 `6e7dddc3`；单轮聚焦 C/AV 审查结论 **PASS with minors**（`/tmp/ct-t34-c-review.md`，无 BLOCKER；1 项潜在 MAJOR 记为 KD-PDF-07 非阻断跟进）。
- C 独立验收（offline + locked）：`cargo test -p ct-export` 69 passed、`cargo test --workspace` 511 passed、fmt/clippy/check.sh 全绿；外部抽查 unicode 链接 1 页 4 条 `/URI` 与上游逐串一致、`%%EOF`、双跑 SHA-256 一致；依赖闭包全为宽松许可（MIT/Apache/BSD/Zlib/0BSD/Unlicense），无 fontconfig/GTK/Pango/azul 系统绑定。
- 前述 KD-S/TXT/HTML/IM/CLI 与新增 KD-PDF-01…08 均已登记；无阻断 M3 Gate 的已知差异。D-1/KD-CLI-01、KD-CLI-02 仍待 AH 人工确认展示策略，不影响自动 Gate。

### 4.9 M4 GPUI 外壳与只读浏览已知差异（均不阻断 M4 Gate；按北仑提速规则登记不返工）

| 编号 | 来源 | 摘要 | 处置 |
| --- | --- | --- | --- |
| KD-UI-01（T4.1 m1/m2/m3/m4） | T4.1 C/AV | `Other` 命令类别未使用且文案与上游不完全一致；`ActionContext` 预留变体未标注 reserved；书签分类偏离上游（`handle_bookmarks` 暂归 Navigation）；`tests/shell.rs` 类别集合缺 Bookmarks | 记录；T4.5+/菜单接线时统一 |
| KD-UI-02（T4.1 m5/m9/m11） | T4.1 C/AV | `fallback_fg/bg` 预留未消费；smoke 未校验 Xvfb 存活（本轮已改为进程组清理+超时，仍以应用存活为准）；命名色表为 CSS 命名色子集 | 记录；T5 主题完善 |
| KD-TREE-01（T4.2 OBS） | T4.2 B/C | 树视图仅只读投影：拖拽重排未接 `NodeTree::move_node` 写路径；展开/折叠点击、↑↓←→/Home/End/Enter、Ctrl/Shift 修饰键、行缓存、tooltip、树线、右布局、图标明暗变体、长名换行、会话展开态恢复、行内粗/斜/下划线/删除线未落地；未知语法图标回落 `ct_code`（规格要求默认文本图标）；图标线性查找；`TargetNotFound` 缺单测；资产体积报告文案 4.8 MB 与实测 4.02 MiB 偏差 | 记录；展开/拖拽/修饰键随 T4.4+交互或 T5 波次补齐；共享 master 选中去重 MAJOR 已由 `8e7dceec` 修复 |
| KD-RO-01..12 | T4.3 spec §9.2 / C 审查 | 代码框纯等宽无语法高亮/无行号映射/无括号高亮/固定宽高未映射（01/11）；LaTeX 仅 200 字符占位不编译（02）；嵌入文件仅占位不可打开（03）；`invisible` 暂按普通文本（04）；48 位色截 24 位（05）；链接单击激活（06）；表格格内富文本不呈现（07）；Anchor 静态 chip 无折叠展开（08）；缩进 pt 近似（09）；标题取 gpui-rich 内置字号（10）；重/轻表格列宽边框近似（12） | 已登记；T5.6/后续对象交互补齐 |
| KD-RO-C | T4.3 C/AV | 解码失败的 `[image]` 占位 chip 未携带 link；段内 scalar→byte 定位未做；CodeBox/Table justification 丢弃；代码框语言隐藏口径不全；alt 占位简化；`scroll_to_anchor` 预留未实现；集成测试多为存在性断言；8/16 位色单测缺口；实体转义顺序、文档锁口径偏差 | 记录；非阻断 minor |
| KD-NAV-01（T4.4 OBS-1/OBS-A/OBS-B/OBS-C） | T4.4 B + 接线 | 外部 opener 只记录 web/file/folder/custom argv，不真实 spawn 外部进程；锚点命中仅记消息，pane 内滚动未接 `AnchorNav`；书签增删与只读翻转仅内存态 `BookmarkSet`/描述符，未写 `Document`/落盘（写路径留 M5） | 记录；真实 opener/anchor 滚动/写路径随 M5 补齐 |
| KD-NAV-02（T4.4 OBS-3/4/5/6/7/9） | T4.4 B | 书签管理对话框、后台进度条/停止按钮、头部上一/下一访问按钮、`from_wheel` 打开父目录暂缓；字数按空白分词而非上游细分词法；时间格式化为自包含 UTC+最小 strftime（无 chrono/本地时区）；自定义模板为简化 shell 解析（argv 数组边界保证无 shell 拼接） | 记录；后续 UI/时间/词法器任务 |
| KD-NAV-03（接线 OBS-D/E/F） | T4.4 接线 | 树展开/折叠、拖拽、修饰键选择、tooltips 等交互仍为 T4.2 后续；实体级 headless GPUI 测试受离线缓存缺 `gpui-fast` 阻塞，当前以编译+单测+Xvfb 冒烟/截图验证；menu bar/toolbar 仍为 T4.1 占位 | 记录；不作为 M4 Gate 阻断 |
| KD-ENV-01 | A0 环境 | 沙箱缺 `libxkbcommon-x11.so` 开发符号链接；所有 M4 构建统一 `source scripts/m4-env.sh`（`RUSTFLAGS="-L /tmp/ct-ui-lib"`、`CARGO_TARGET_DIR=spikes/gpui_linux/target`、`CARGO_BUILD_JOBS=1`、offline）；CI/镜像需安装 `libxkbcommon-x11-dev`。`smoke.sh` 已强制 `timeout`+独立进程组清理，避免孤儿 `ct-ui`/`Xvfb` | 环境项；镜像构建时安装 dev 包即可消除 workaround |


### 4.10 M5 编辑器实现已知差异（按北仑提速规则登记，非阻断不返工）

| 编号 | 来源 | 摘要 | 处置 |
| --- | --- | --- | --- |
| KD-BR-01..10 | T5.1 C/AV | 编辑器桥不可逆项：48/16 位色与 alpha 丢高位（01）、Small 近似 11×0.83pt（02）、`invisible` 无字段（03）、CodeBox 宽高/单位/括号/行号回退默认（04）、Table 原始 XML/col_min/max 规范重建（05）、PNG alt/尺寸不携带（06）、块内中段偏移归块边界（07）、格内富文本纯文本（08）、部分对象 justification 丢失（09）、非 solid 下划线/其他字体族丢弃（10） | 接受；富文本/表格/代码框/对象后续增强任务处理 |
| KD-TXN-01 | T5.2 C/AV | 撤销合并字符分类器缺口（上游 alnum 连续词口径未完全对齐）；程序槽边界未置 `coalescing_broken`（T5.3 输入接线时补） | 登记；非阻断，T5.3+ 输入层接线补 |
| KD-CB-01..05 | T5.9 B/C | v1 不交换 RTF（01）；选区 HTML 片段渲染器未落地出栈 HTML 恒 None（02）；`arboard` 未批准，系统剪贴板后端为 `NullProvider` 占位（03）；私有 `CTD_*` 跨进程互通待 spike（04）；HTML 表格降级文本行（05） | 接受；真实系统剪贴板后端与 RTF/HTML 出栈留后续（需 A0 依赖准入） |
| KD-ED-01 | T5.3 B/C | 文本手术纯逻辑重建受影响块为纯文本 span（影响区内联样式丢失）；前向 Delete 块尾未合并下一块；可编辑 GPUI pane/选区回写/鼠标选区/caret 跟随未接；真实 XIM 候选窗/preedit 高亮未验证（沙箱无 CJK IME，降级直入字符） | 接受；富文档样式保留与可编辑 pane 接线随视图波次，IME 结论见 `spikes/linux-ime-input.md` |
| KD-ED-02 | T5.4 B/C | 双下划线/其他 UnderlineKind 未开放（RO-05）；标题字号随 gpui-rich 内置（RO-10）；latest-tag 复用与配置持久化未做；`invisible` 无编辑入口（RO-04）；段落级 h1..h6/对齐/缩进归 T5.5；变更检测按 span 快照可能对等价合并误报 true | 接受；视图/配置接线与规范化快照 diff 后续处理 |
| KD-ED-03 | T5.5 B/C | 普通行缩进/反缩进把多 run 正文塌缩为单 span；`ListInfo.startoffs` 恒 0 待桥回填；普通段回车 auto_indent 继承、段首退格合并 deferred；待办 checkbox 独立控件未做；显式列表块类型未入 IR（OBS-04 待 A0 另立任务）；多语言自定义符号集未接；嵌套 bullet/todo 空项降级缺直接用例 | 接受；rich 样式保留与段落边界随输入/桥接线补齐 |
| KD-ED-04 | T5.6 B/C | CodeBox 高亮 v1 纯等宽不引 syntect；行号/括号匹配字段保留但无 UI 开关；自动宽高/换行待 Xvfb 复核；Ctrl+Space/缩放/属性对话框/执行/存取文件 v1 未开；宽高/单位/括号/行号无 gpui-rich 可逆载体（KD-BR-04） | 接受；视图/首选项波次补 |
| KD-ED-05 | T5.7 B/C | 行列排序/矩形列选是否纳入 M5 待 A0；列宽拖拽/ColumnSpec 映射/表格插入对话框归视图或首选项；heavy 格内富文本口径未定；`set_col_width` 空操作仍置脏（M-1）；方向键注释错位（M-2）；缺 `set_col_width_default` 包装（M-3） | 接受；非阻断 minor 登记，不返工 |
| KD-ED-06 | T5.8 B/C | PNG 尺寸/alt 与块内偏移/部分 justification 不可逆（KD-BR-06/07/09）；图片旋转裁剪无像素变换；图片/嵌入文件另存与真实打开未开；LaTeX 无编译后端/占位；多文件外链/锚点折叠跳转/锚点正则严格校验未做；`InvalidLink` 不可达变体、`edit_image` 链接单改也校验尺寸、文件名仅剥 ASCII 控制字符、embfile time 未范围校验 | 接受；对象/导航/视图波次补 |
| KD-ED-07 | T5.9 B/C | `ClipFormat` 占位未消费；paste 不消费 codebox/table 交接字段；rich markup 解析失败回退缺单测；服务命名偏离 spec 草案 `ClipboardEditor`；`FallbackHost` 目录/文件仅按扩展名；`percent_decode` lossy；图片锚点 justification/offset 归 T5.8；cut 选区不带 anchors | 接受；随系统剪贴板/视图接线补 |
| KD-ED-08 | T5.10 A0 | 离线不可得 `zspell`/`hunspell-rs`：M5 v1 不接拼写引擎，仅保留 `enable_spell_check`/`spell_check_lang` 配置键与 UI 占位（行为等价关闭）；D-10-02/03 联网后另提 | A0 已接受 D-10-01 降级；验收走「记录降级结论」分支 |
| KD-ED-09 | T5.11 B/C | 全量匹配高亮装饰/从光标起迭代/计数展示位置/禁用选项提示文案/查找替换共用面板 GPUI 装配未做；`NoActiveDocument`/`ReadOnly` 预留变体未构造；`SelectedNodeSubtree` 传 None 会退化全文档；替换末位定位不回绕；重算错误吞掉 | 接受；视图接线波次补 |
| KD-ED-10 | T5.12 B/C | 多节点纯模型/缓存 headless 落地：GPUI 视图装配/实体挂载/事件订阅/Xvfb 多选分页走查未做；临时实例上限/24px 行高与 80 下限/光标滚动缓存 key/选择历史按钮/多文档多窗口/主题 token 未定；`toggle_targets` 返回 roots 而非完整选中集（祖先+后代只读态待核对）；`is_stale` 未在生产路径调用；分页钳制未对齐 25 边界；页高估算未复用 paging 口径；未绑定节点 `allows=false` 与 `is_readonly=false` 口径不一致；`ViewHandle` 占位待 T5.1 桥替换 | 接受；随视图/动作波次补 |
| KD-ENV-02 | M5 B/C/AV | 共享 target 多 worktree 重复编译与 4 核 LTO 链接导致排队超时；约定 `flock /tmp/ct-cargo.lock timeout 2400s` 串行、统一 `source scripts/m4-env.sh`、禁私有 target；T5.4/T5.7 C 阶段锁饥饿改由最终 AV `scripts/check.sh` 统一复跑全绿 | 环境项；最终 AV 记录为准 |

**AH/北仑确认（2026-12-28）：接受 §4.10 M5 编辑器全部非阻断差异与残余 MINOR/OBS，批准 M5 Gate 放行与发布存档。**

### 4.11 M6 全量功能对齐与打包已知差异（按北仑提速规则登记，非阻断不返工；待 AH 确认）

| 编号 | 来源 | 摘要 | 处置 |
| --- | --- | --- | --- |
| KD-PREF-01..05 | T6.1 B/C | 首选项 v1 为纯逻辑 controller + 12 页/89 描述符：路径控件仅文本输入（无 rfd 原生选择器）；`KeyBinding` 解析/序列化归 adapter；方案目录校验/热加载归 adapter；`commit` 交整份 `ConfigFile` clone、无逐键 on-disk diff；不做跨键/路径/字体存在性校验，映射组仅校验键值非空，动作模板 shell 转义/白名单留 adapter | 接受；GPUI 控件装配与文件选择器随视图/依赖准入补 |
| KD-PREF-06 | T6.1 C | C 轮 MINOR：`RestartFlags` 代码 u32（承载 bit16）而 spec 曾写 u16；`StringMap::reset_item` 仅删固定 key；`ScalableTag` 强制 6 字段；颜色写回归一化 hex；`codexec_ext` 未挂依赖门；`monospace_bg` 默认值与持久化空串口径差；P-02 缺少正向键集断言；spec 两处 bool 标注/`update_user_style` 源键描述偏差；自由映射组合成 item id；`verify-T6.1.md` 集成数 60 为 59 笔误 | 记录不返工；后续 spec 勘误/adapter 接线统一 |
| KD-IMPEXP-01 | T6.2 B/C | TXT 导出下层 `TxtExportOptions` 无 roots/include_subnodes，控制器对 CurrentNode/NodeAndSubnodes 的 TXT 请求在选中校验后实际导出整树（静默作用域回退）；属 ct-export 下层能力缺口 | 非阻断登记；后续下层补 roots 或控制器显式拒绝前不得视为已支持 TXT 节点裁剪 |
| KD-IMPEXP-02 | T6.2 B/C | D-1 `ExportRequest.selected` 为规格表遗漏的必要字段；D-2 控制器错误手工实现 `Error` 不保留下层 source；D-4 测试临时目录用 `temp_dir()` 自造（ct-ui 无 tempfile dev-dep），best-effort 清理；D-5 Markdown 节点名取文件茎；E-10 依赖 `/proc`；目录型格式 `is_dir` 仅元数据校验；编码选择/覆盖确认/进度/自动打开目录/ct 另存为推迟 OBS-03/06 | 接受；测试基础设施/下层能力后续补 |
| KD-SM-01..02 | T6.3 B/C | `\w` 词字符：上游 GLib 计下划线，Rust `is_alphanumeric` 不计；撤销前隐式落状态复用 adapter 缓存 `last_snapshot`，适配器须保证撤销前喂最新快照；`\r` 与 `\n` 同按换行落状态待 T6.4 核对；快照 XML 对齐 T5.1 bridge；撤销步数上限构造注入 | 记录；adapter 接线时按清单覆盖 |
| KD-PAL-01 | T6.3 B/C | `CommandDef` 无空 category 隐藏标记；按写域未改 `commands.rs`，面板全量派生；空类命令未排除；预留错误枚举/from_registry 恒 Ok 为 adapter 预留；P-03 对 level 2..5 缺显式评分断言 | 接受；后续如需隐藏空类命令须 A0 批准注册表字段 |
| KD-TERM-01 | T6.4 B/C | 终端面板按 D3 降级为纯逻辑占位：不接 PTY、不 spawn shell（`exec_command` 恒 NotSupported）、无终端 widget；占位默认壳 `bash` 与上游 `/bin/bash` 口径差异；`vte_visible` 未在 `from_file` 读取（由调用方传入初值）；GPUI 装配/复制粘贴/滚动/字体/与 T6.3 对接均推迟 OBS-01..04 | 接受降级；联网后评估 `vt100`/`portable-pty` 或官方终端组件并另立任务 |
| KD-I18N-01..02 | T6.5 B/C | 否决离线不可得的 gettext-rs，改纯 Rust `.po` 解析器 + `include_str!` 内嵌 `zh_CN.po`；不支持 plural/msgctxt/索引占位符/.mo/热重载；上游快照 33 个 po，v1 仅内置简体中文，其余语言/其它 locale 回退英文；命令注册表标签批量翻译与语言选择 UI 推迟 OBS-03/04 | 接受；后续 catalog 扩展与 UI 接线补 |
| KD-I18N-03 | T6.5 C | C 轮 latent MAJOR：`parse_po` 的 `pending_fuzzy` 在 fuzzy 条目后未随新条目复位，紧随 fuzzy 的普通条目会被误丢；内嵌 `zh_CN.po` 当前 0 fuzzy，发布行为不受影响；另有 `StdEnv` 键名大小写敏感、头条目字面量静默容忍、`contains("fuzzy")` 未限 `#,` 行、转义引号边界、`zh*` 全量归并等 MINOR | 登记不返工；po 刷新/多 catalog（D-T6.5-01）前必须修复并补 fuzzy→普通条目回归测试 |
| KD-PERF-01 | T6.6 B/C | criterion 0.8.2 离线不可得，v1 用零三方依赖 harness（`bench/`）；仓库无 M0 历史性能基线，按 spec 同机现场测 oracle；本机 oracle `out/oracle-src/build/cherrytree` 缺 13 个 GTK3/gtkmm 共享库（启动 exit 127）且上游无 headless 打开/保存/搜索路径，故四场景基线/比率全部如实 N/A，未给 PASS/FAIL，未伪造数值；D2 1.20 阈值未放宽 | 非阻断登记并作为 M6 Gate 人工确认点（性能基线）；GTK 栈/干净容器就绪后现场补测基线与 PASS/FAIL，criterion 联网后升级 |
| KD-PERF-02 | T6.6 B/C | v1 为 dev profile；RSS 为进程级 VmHWM 高水位；S3 仅跑合成树、缺 fixture 侧搜索；S4 每样本覆写同一临时文件；RSS 解析自测为空壳；万节点构建 dev 约 1.97 s，release 口径待 T6.7 后复测 | 记录不返工；后续 release 复测与单测补强 |
| KD-PKG-01 | T6.7 B/C | 打包脚本用系统 dpkg-deb 手工组包（无 cargo-deb/联网）；因并行构建占用 release 编译窗口，交付的 deb 由既有 debug 二进制（未 strip，108.28 MiB）打入并在 `delivery.md` 如实标注；沙箱无 docker/podman，`unshare -U -m chroot` EPERM，无法完成干净容器启动验收，按 spec §5.2 记录阻塞；真实 Debian `dpkg -i`/release 重打包含待 AH 干净环境复验 | 非阻断登记并作为 M6 Gate 人工确认点（打包清单）；不伪造容器内 PASS |
| KD-PKG-02 | T6.7 B/C | `usr/share/doc/cherrytree` 缺 changelog；`ldd not found` 仅告警不阻断组包；soname→包名手工映射表待真机复核；入包 README 为打包口径文档；desktop `Exec --new_window` 待 CLI 对齐；AppImage/snap/Flatpak、fakeroot 属主权限、外挂主题/图标/i18n 资源范围推迟 OBS | 记录不返工；后续打包迭代与真机验证处理 |
| KD-ENV-03 | M6 B/A0 | 共享 target 继续用 `scripts/m4-env.sh` + `flock /tmp/ct-cargo.lock` 串行；`/tmp` 清理后需重建 `/tmp/ct-ui-lib/libxkbcommon-x11.so` 与 `libxkbcommon.so` 链接；`bench/` 加入 root workspace members；`ct-ui` 新增首方 path 依赖 `ct-import`/`ct-export`（无新三方 crate） | 环境项；镜像安装 `libxkbcommon-x11-dev` 可消除链接 workaround |

**M6 Gate 人工确认点（待北仑/AH）：1) 性能基线（见 KD-PERF-01：oracle 缺 GTK 运行栈，四场景 N/A）；2) 打包清单（见 KD-PKG-01：debug 降级、干净容器阻塞）。确认接受上述非阻断差异并批准 M6 Gate 放行后，方可合并 `RustCT` / 打 `m6` tag。**

**A0 最终 AV 修复记录（2026-12-28）**：`ct-export` 可选 oracle 字节比对此前只检查可执行位，遇到 oracle 存在但缺 GTK 运行库（exit 127）会失败。最终 AV 以最小测试修复 `6b7796c6` 在 `oracle_binary()` 通过 `ldd` 预检共享库，缺库按不可用跳过（定向 `cargo test -p ct-export --lib` 69 passed；产品导出断言不放松）；重跑完整 `check.sh` 964 passed / 0 failed。此环境项与 KD-ENV-03/KD-PERF-01 同口径。

**AH/北仑确认（2026-12-28）：接受 §4.11 M6 全部非阻断差异；接受性能基线按 N/A 如实记录、D2 ×1.20 阈值不放宽，待 GTK 栈/干净容器就绪后补测；接受当前 debug 未 strip 打包清单，后续安排真实 Debian/release 重打包复验；批准 M6 Gate 放行与发布存档。**

### 4.12 M7 发布审计与归档确认（AH/北仑 2026-12-28）

M7 未新增产品行为类 known-diff；发布审计新增/确认项如下并已获 AH/北仑签字：

**AH/北仑确认（2026-12-28）：1) 接受性能基线四场景 N/A、D2 ×1.20 阈值不放宽，KD-PERF-01/02 待 GTK 栈/干净容器就绪后补测；2) 接受当前 debug 未 strip 打包清单，KD-PKG-01/02 安排真实 Debian/Ubuntu `dpkg -i` 与 release 重打包复验；3) 接受环境阻塞的 NOT VERIFIED 行（oracle 互读/export-diff、replay、可编辑交互走查、30 分钟长跑、D2 性能比率）以现有等价覆盖作为 v1 证据并列入后续补测计划；4) 确认 7 个标记传递包按 C2 Linux 发货路径结论使用宽松选项链接（不选 GPL-2.0-only/LGPL 选项）；5) 确认 `packaging/deb/copyright` 在打包迭代补登 Rust 重实现作者署名行；6) 批准 M7 Gate 放行与发布存档，授权 `reimpl → RustCT` `--no-ff` 合并、创建 annotated tag `m7`、推送 `RustCT`/`reimpl`/tag `m7` 并 `ls-remote` 复核。**

- 根目录 `LICENSE` 已由 A0 `9faf8683` 补齐 GPL-3.0 全文（674 行），C2 M-1 关闭；`packaging/deb/copyright` 署名行按第 5 项随打包迭代补登。
- 审计报告与证据：`docs/rust/reports/release-audit.md`、`gate-M7.md`、`verify-T7.1.md`、`review-T7.1-C1.md`、`review-T7.1-C2.md`。

**GitHub Actions release 自动化进展（2026-12-28）**：新增 `.github/workflows/release-linux.yml`，run `52282232150` success，产出 stripped release `.deb`（12,244,232 B）、`.tar.gz`（16,517,626 B）与 `SHA256SUMS` 并发布 GitHub Release `m7-release`；不改业务代码与 `packaging/build-deb.sh`，既有 tag `m7` 未移动。KD-PKG-01 中“release 重打包复验”已由 Actions 自动构建完成（二进制 43,835,624 B stripped，最高 GLIBC_2.35）；真实 Debian/Ubuntu 干净环境 `dpkg -i` 安装、KD-PKG-02 与 `packaging/deb/copyright` 作者署名行仍待后续。

**KD-PKG-01/02 闭环（2026-12-28，干净 Ubuntu 22.04 CI）**：首次 CI `dpkg -i` 暴露 `Architecture: any` 缺陷，已修复为 `Architecture: amd64`（`0d974b6e`）并补登 `packaging/deb/copyright` Rust 署名（`889b5138`）；Release `m7-release` 已重打包（tag 未移动）为 stripped release `.deb`（12,244,544 B，sha256 `4a371cb9…e70827`，Architecture amd64，GLIBC 2.35），run `52320301989` 在干净 ubuntu-22.04 完成 `dpkg -i`、`dpkg -s`、15s Xvfb 启动存活与 `dpkg -r` 卸载全部通过，完整日志 `docs/rust/reports/ci-install-verify-m7-release.log`。KD-PKG-01 原“debug 未 strip / 干净容器阻塞”项已由 release 重打包与 CI 干净 Ubuntu 安装复验闭环；KD-PKG-02 的 soname→包名映射已在真实 `dpkg -i` 安装中验证，`changelog`/desktop `Exec --new_window`/AppImage/snap 等扩展项仍按原记录留待后续打包迭代（非阻断）。`m7`/`m7-release` tag 均未移动。


### 4.13 M8 主窗口真实外壳已知差异（按北仑提速规则登记，非阻断不返工；待 AH 确认）

| 编号 | 来源 | 摘要 | 处置 |
| --- | --- | --- | --- |
| KD-M8-01 | T8.1 C/AV + 集成 | 主窗五区域真实布局已落地；观察项：`app.rs` 中标题/路径 `expect` 防御待收敛、`resolve_close(SaveAndClose)` 语义与上游确认待补、中文截图与英文截图曾同字节（`书签`等状态栏硬编码文案后在 T8.6 改走 `I18n::tr`）、`load_document` 初始化路径重复 | 记录；M9 可编辑/多文档接线时统一治理，不阻断 M8 |
| KD-M8-02 | T8.2 C/AV | 菜单 10 顶层/子菜单/分隔符/快捷键/可用性/本地化已接线；二级子菜单为内联常显而非 hover 弹层；面板固定宽 300px 未右对齐，右侧菜单可能视口溢出；`Missing` 命令描述/图标缺失；功能键小写 `f1/f2` 归一化根因在 `keys.rs`；闭包谓词为启动快照 | 记录；hover 子菜单/实时可用性与键名归一化随 M9–M12 补齐；菜单点击/展开因 X11 限制记 NOT VERIFIED（KD-ENV-04） |
| KD-M8-03 | T8.3 C/AV | 工具栏 icon-only、SVG 着色修复、本地化与禁用谓词已落地；缺图标防御回退 label；label 本地化按剥离助记符 msgid，部分 zh 标签缺译回退英文；模型层/视图层谓词重复求值；`tree/view.rs` 同构 SVG 着色路径存在父级颜色不继承隐患（未在本任务写域） | 记录；tooltip 悬停/真实点击 NOT VERIFIED（KD-ENV-04）；树图标走查归 M9 |
| KD-M8-04 | T8.4 C/AV | 状态栏与标题栏模型/视图挂载完成；进度条/停止按钮槽位保留但隐藏；光标行列回传归 M9；菜单栏隐藏快捷键标签解析归 T8.6；多文件目录标题口径未做专用分支；字数按空白分词、时间戳 UTC 格式化、缩放级别等上游字段未落地；品牌版本沿用 `CARGO_PKG_VERSION`（0.1.0）而非 `CT_VERSION`；空名/空目录分隔符守卫与缺动作 `"?"` 口径待补 | 记录；后续状态字段/多文件/时间本地化随 M9–M12 补齐 |
| KD-M8-05 | T8.5 C/AV | 主题注册/默认方案常量/`TreePalette`、22 类 42 条 CSS 声明、6 FontRole、动作→图标映射与缺口表已落地；变体类折叠、Win32 进度条规则省略、CSS 条数与上游 43 条的口径偏差、上游行号轻微漂移；编辑器深色主题未接入（归 M12）；仅消费主窗所需主题/CSS/图标/字体 | 记录；非阻断，M12 全量视觉波次对齐 |
| KD-M8-06 | T8.6 C/AV | 命令接线 `wiring.rs`（`CommandRouter`/6 个 Ready 含 `command_palette`/`Availability`/`is_ready`）、主窗挂载、根焦点修复、面板 overlay 已落地；菜单/工具栏可用性为启动快照；面板打开时根处理器优先转发导致 Ctrl/Alt/Platform/Function 组合键被吞（如重复 Ctrl+Shift+P 不能切换关闭）；面板中文过滤按英文 msgid 子串匹配、中文标签未命中；目录键 `_` 前缀缺口回退英文；Esc 关闭帧未入库；历史 `c15c32da` 曾越域改 `main.rs`，已由 `ef2e43c5` 还原；全量测试缺口按 KD-ENV-05 处理 | 记录；组合键让渡/中文过滤/滚动视口归后续 i18n 与交互波次；不阻断 M8 |
| KD-M8-07 | T8.7 C/AV | `PaletteView` 真实 GPUI 面板、实时过滤/六级评分/高亮/↑↓/Enter 激活/Esc 关闭/非 Enabled 不可激活已接线；图标列未渲染；译文标签高亮偏移；空白归一化口径偏宽；Delete/Backspace 同处理；无滚动视口/IME/粘贴/右键菜单；合成字符串未入目录；面板弹窗无原版基准截图（`NOT VERIFIED`） | 记录；i18n/滚动/输入法随后续波次；不阻断 M8 |
| KD-ENV-04 | M8 全体 + A0 | 真实截图环境 `Xvfb 1280x800x24 + openbox` 下 `gpui-pre-linux 0.3.12` 只处理 XI2 `XinputButtonPress`，XTest 注入鼠标点击不触达 GPUI（xev 证核心 ButtonPress 送达）→ 鼠标点击、菜单下拉展开、子菜单、tooltip 悬停均记 `NOT VERIFIED`，未冒充 PASS；键盘路径在根视图 `Focusable`+首帧 `focus` 后经 `xdotool key/type` 真实生效（F12/Ctrl+Shift+P/过滤/Enter/激活/Esc）。共享 target 继续 `source scripts/m4-env.sh` + `flock /tmp/ct-cargo.lock` 串行，`/tmp/ct-ui-lib` 符号链接需在位 | 环境项；菜单 deferred 覆盖层由模型测试+静态核对+真实帧可见性佐证，真实鼠标走查待 XI2 可用环境补测 |
| KD-ENV-05 | M8 Gate 前 | `cargo test -p ct-ui --offline --locked` 单测试二进制 LTO 链接极慢（曾 2400s 超时停在编译/链接阶段）；最终集成态 `e37681a8` 已补跑：ct-ui 全量 **310 passed / 0 failed**（19 test result 行），`check.sh` **1074 passed / 0 failed / 0 ignored**（71 test result 行）；日志 `/tmp/ct-ui-fulltest-m8-final.log`、`/tmp/ct-m8-check.log`，详情 `docs/rust/reports/gate-M8.md` §2 | 闭环；旧态 292 passed 仅作历史，不替代最终态证据 |


**AH/北仑确认（2026-12-29）：接受 §4.13 M8 主窗口真实外壳全部非阻断差异（KD-M8-01..07、KD-ENV-04/05）；确认 M8 范围仅主窗口真实外壳；确认鼠标点击/菜单展开/tooltip 与面板弹窗基准按 NOT VERIFIED 如实记录不阻断 Gate；批准 M8 Gate 放行与发布存档（`reimpl → RustCT` `--no-ff`、annotated tag `m8`、推送与 `ls-remote` 复核）。**

### 4.14 M9 树侧栏与编辑交互闭环已知差异（AH/北仑 2026-12-30 确认接受，非阻断不返工）

| 编号 | 来源 | 摘要 | 处置 |
| --- | --- | --- | --- |
| KD-T9.2-01 | T9.2/T9.5 复核 | `TreeView` 已实现箭头独立热区、行点击/Ctrl/Shift 多选、键盘 ↑↓←→/Home/End/Enter/F2、行内重命名缓冲、GPUI `on_drag`/`on_drag_move`/`on_drop` 落点提示、右键语义入口与 `TreeFilter`；Xvfb 无鼠标环境下真实指针点击/拖拽/右键/tooltip 记 `NOT VERIFIED`（沿用 KD-ENV-04，XTest 不产生 XI2 `ButtonPress`），树焦点按键直入同样受限，handler/状态机由 `tree_interactions` 31 用例覆盖 | 记录；真实鼠标走查待 XI2 可用环境补测；不阻断 M9 |
| KD-T9.2-02 | T9.2 复核 | 右键仅提供 `TreeAction::ContextMenu` 语义入口，不造占位菜单；完整树右键菜单、节点属性对话框归 M11；F2 重命名缓冲在 `TreeView` 自有 key handler（gpui-kit 无现成文本控件，未引入 IME/富文本光标） | 记录；M11 对话框波次补齐；不阻断 M9 |
| KD-T9.2-03 | T9.2 复核 | 树侧栏仍缺 8 条上游动作（复制/粘贴子节点、明日节点、子级继承语法、书签对话框、兄弟排序等）；`tree_node_del` 注册表无键盘绑定，删除走右键菜单/属性对话框（M11） | 记录；随 M10/M11 动作补齐；不阻断 M9 |
| KD-T9.3-01 | T9.3 复核 | `EditablePane` 全程经 gpui-rich `dispatch_command` 用户门控，未绕过 `InteractionPolicy`，`ReadonlyPane` 零 diff；ct-editor 集成测试受未启用 gpui-kit `test-support` 限制，真实按键/策略拒绝 outcome/剪贴板往返/undo-redo/切节点串扰由 T9.5 Xvfb 端到端补齐（键入 `PERSIST9`、Home/Shift+End、Ctrl+B、Ctrl+Z/Y、保存重开） | 记录；不阻断 M9 |
| KD-T9.3-02 | T9.3/T9.5 复核 | 剪贴板仅 gpui-rich 内建 Copy/Cut/Paste + GPUI 进程内剪贴板，未引入 `arboard`（B2 仍 blocked）；跨应用系统剪贴板/HTML/RTF/图片剪贴板未接 | 记录；待 A0 审批 `arboard` 后补；不阻断 M9 |
| KD-T9.3-03 | T9.3 复核 | 选区投影为顶层块 1-based 行 + 块内标量字符 1-based 列，表格单元格返回 `None`（不 panic）；状态栏按 0-based `CursorPos` 转换 | 记录；表格单元格光标归 M10；不阻断 M9 |
| KD-T9.3-04 | T9.3 复核 | 跨节点全局撤销历史不做：切换节点后编辑器内建历史重置（每节点历史独立）；跨节点撤销候选归后续波次 | 记录；不阻断 M9 |
| KD-T9.4-1 | T9.4 复核 | `ShowAllMatches`（全部匹配对话框）未实现，`apply_action` 返回明确 unsupported error，不冒充面板；归 M11 | 记录；M11 补齐；不阻断 M9 |
| KD-T9.4-2 | T9.4 复核 | i18n 缺 `Find`、`Replace All` 等 po key，按英文 msgid 回退；行内条中文界面出现英文回退标签（T9.2 帧可见“匹配大小写/正则表达式/查找上一个/查找下一个/关闭”已中文化，其余英文） | 记录；M12 i18n 全量补齐；不阻断 M9 |
| KD-T9.4-3 | T9.4 复核 | 正则引擎 deferred（KD-S1）；UI 暴露开关但由 host 守卫 | 记录；不阻断 M9 |
| KD-T9.4-4 | T9.4/T9.5 复核 | 查找条键入不实时搜索：需 Enter/F3 触发（适配器侧 fresh/iterate 分流）；完整模态查找对话框归 M11 | 记录；不阻断 M9 |
| KD-T9.5-01 | T9.5 复核 | F2 内联重命名真实键盘路径 `RESTRICTED`：`tree_node_prop` 在 app 层仅记录状态提示（“Inline rename: press F2 in the tree…”），重命名缓冲在冻结 `TreeView` 自有 handler 内，headless 程序化 `window.focus()` 进不了 GPUI dispatch tree；`tree/ops.rs` Rename 写回与缓冲逻辑已由 T9.2 单测覆盖 | 记录；冻结 API 缺口登记，必要时后续波次回推 TreeView 暴露缓冲入口；完整属性对话框 M11；不阻断 M9 |
| KD-T9.5-02 | T9.5 复核 | 替换条第二录入框键盘 `RESTRICTED`：Tab 焦点遍历被吞，坐标无法命中第二合成条目；Ctrl+H 后键入落入查找框。替换当前/全部写回由 ct-editor headless 测试 + `FindBarHost` 适配覆盖 | 记录；后续焦点遍历修复或 M11 对话框承接；不阻断 M9 |
| KD-T9.5-03 | T9.5 复核 | 树节点删除键盘入口 `RESTRICTED`：注册表无 `tree_node_del` 键盘绑定；删除写回 `TreeOp::Delete`（含选中根去重）由 T9.2 单测覆盖，UI 入口走 M11 右键菜单/属性对话框 | 记录；M11 补齐；不阻断 M9 |
| KD-T9.5-04 | T9.5 复核 | 编辑器 Left/Right 范围选区与 `Shift+Alt` 树移动和弦未闭环（Home/Shift+End 已验证）；`toggle_focus_tree_text`（Ctrl+Tab）提供树/编辑器焦点切换；点击获得编辑器焦点后的键入已验证 | 记录；后续键位补齐；不阻断 M9 |
| KD-T9.5-05 | T9.5 复核 | 真实窗口 `m9_e2e.sh` 已覆盖：几何 1280×780 client（整屏 1280×800）、Ctrl+F `ciao` 1/1 + 高亮、F3 迭代、键入 `PERSIST9`、Home/Shift+End、Ctrl+B（落盘 XML `weight="heavy"`）、Ctrl+N 新增节点 + 脏标记、Ctrl+S 落盘、重启持久化、Ctrl+Z/Y、Ctrl+T 定位 `b` 1/1 并切换右栏富文本；三帧 `T9.1/T9.2/T9.3` 1280×800 通过 manifest 15/15 校验（含 M8 12 条基线保留） | 闭环证据；不阻断 M9 |
| KD-T9.5-06 | M9 沿用 | 真实 IME（B7）、跨应用剪贴板（B2）、文件选择器（B5）、终端、LaTeX（B6）、拼写（B3）、语法高亮（B4）及 Wayland（B8）沿用既有 blocked 分级，不纳入 M9 | 记录；不阻断 M9 |
| KD-ENV-06 | M9 构建过程 | 共享 `CARGO_TARGET_DIR` 下三 worktree 并行曾出现 `ct-editor` 跨 worktree 指纹/rmeta 污染（`unresolved import ct_editor::EditablePane`）；处置：`flock /tmp/ct-cargo.lock` 内仅清 `debug/build/ct-editor`、`deps/libct_editor*`、`deps/ct_editor-*` 后串行重建，不清其它 crate；t9.2/t9.3 完成后 `ct-ui` 全量测试分别 341/390 passed；`check.sh` 最终结果见 `gate-M9.md` §2 | 环境项；不改 `scripts/m4-env.sh`，后续波次维持 flock 串行与必要清理 |


**AH/北仑确认（2026-12-30）：接受 §4.14 M9 全部非阻断差异（KD-T9.2-01..03、KD-T9.3-01..04、KD-T9.4-1..5、KD-T9.5-01..06、KD-ENV-06），含 Xvfb 受限键盘路径/鼠标拖拽/tooltip NOT VERIFIED、F2 内联重命名/Left-Right 选区/Shift+Alt 和弦等遗留项如实记录并留后续波次；批准 M9 Gate 放行与发布存档（`reimpl → RustCT` `--no-ff`、annotated tag `m9`、推送与 `ls-remote` 复核）。**

### 4.15 M10 富内容编辑界面已知差异（按北仑提速规则登记，非阻断不返工；待 AH 确认）

| 编号 | 来源 | 摘要 | 处置 |
| --- | --- | --- | --- |
| KD-T10.2-01 | T10.2/T10.2b/T10.4/T10.6 复核 | 列表前缀口径：可编辑视图 `list_item` 块经 T10.2b 前向桥剥离 core 前缀为元数据、反向按元数据重建规范前缀（`• `、`n. `、`☑ `/`☐ `，3 空格/级，有序按层级栈重编号），消除“双符号”；只读视图剥离前缀由列表块自绘符号；仅覆盖规范化前缀，原始字形不复原 | 记录；T10.6 真实窗口 `toggle-bullet`/`toggle-checklist` 单符号 + 前缀落盘 PASS；不阻断 |
| KD-T10.2-02 | T10.2b 复核 | 列表细粒度元信息不可往返：bullet 6 字形变体、数字分隔符 4 变体、显式序号/重启、字母/罗马编号、第三态 ☒ 归 ☑、跨非连续行分组；相邻不同 ListId 的有序列表不重置（按层级栈统一重编号近似） | 记录；M11 或后续按需补齐；不阻断 |
| KD-BR-04..09 | T10.2/T10.2b/T10.4 复核 | 桥保真不可逆项：CodeBox 固定宽高/flags/行号/括号高亮/逐 token 配色（高亮 B4 blocked）；Table 原始 XML 片段、`col_min`/`col_max`、列比例宽度、表格 justification；PNG alt/显示尺寸；对象 justification（除 CodeBox/LaTeX/EmbFile）；格内富文本（持久化纯文本口径）；既有 KD-BR-01/02/03/07/10 未变 | 记录；不阻断；T10.6 帧核对 heavy/light 表、codebox、PNG、anchor 渲染一致 |
| KD-T10.4-01 | T10.4 复核 | 只读渲染差异：LaTeX 仅源码降级占位（B6 blocked）；嵌入文件仅名称 chip（blob 不解码、不可打开/另存）；锚点 chip 三态无折叠/展开跳转；外链图片无网络且不引入新依赖未验证（沿用 KD-HTML-02） | 记录；不阻断 |
| KD-T10.5-01 | T10.5 复核 | 预留意图未接线（`DeleteColumn`/`SetLanguage`/`ResizeImage`/`OpenLink`/`ToggleChecklistItem`/`Blockquote`/`InsertSoftBreak`/`SplitBlock`/列表缩进-反缩进）；`SpacesToTabs` 无上游菜单命令仅纯函数；`rich_ops.rs` 保留文件级 `#![allow(dead_code)]`（预留 M11 变体未构造，未放宽 `-D warnings`） | 记录；M11 接完预留意图后复核豁免可删；不阻断 |
| KD-T10.6-01 | T10.6 复核 | 字符格式/文本转换作用于整节点而非选区（选区→核心偏移访问器缺 API）；表格格内光标投影沿用 KD-T9.3-03 | 记录；M11 选区映射补齐；不阻断 |
| KD-T10.6-02 | T10.6 复核 | 表格行列移动/删表/重复行无 gpui-rich 0.1.0-pre.3 原生命令，路由状态提示；删列预留未接线；Add Column 无上游加速键，经命令面板派发 | 记录；M11 所需命令/自定义块定位 API 补齐；不阻断 |
| KD-T10.6-03 | T10.6 复核 | 嵌套表不落盘：光标位于表格单元格内时 InsertTable 等结构块在 cell 内嵌套 Grid；`.ctd` 模型与 `rich_to_core` 仅支持顶层 Grid。非本轮验收路径（e2e 用 `ctrl+Home` 顶层插入）；`.ctd` 能否表达嵌套表待定 | 记录；M11 处理或保持已知差异；不阻断 |
| KD-T10.6-04 | T10.6 复核 | 代码框属性/语言/删除、图片/锚点/嵌入文件/LaTeX/链接属性对话框、完整查找对话框、树右键菜单归 M11；B5 原生文件选择器（rfd）未引入 | 记录；M11 补齐；不阻断 |
| KD-T10.6-05 | T10.6 复核 | 命令面板基线缺陷已修（`e146223b`）：构造期灵敏度快照致命令全灰 + 编辑器焦点吞 Enter/Escape 不收起 → 打开时按当前 router 重投影并 root 接管焦点、关闭归还焦点；`palette_view.rs` 未改；中文过滤按英文 msgid 子串等 i18n 面板差异沿用 KD-M8-06/07 | 记录；不阻断 |
| KD-T10.6-06 | T10.6 复核 | Xvfb XTest 鼠标点击/拖拽/右键/tooltip 不触达 GPUI（沿用 KD-ENV-04）→ `pointer-interaction` NOT VERIFIED；e2e 点击为焦点兜底（`ctrl+Home` 显式移光标）；树拖拽/右键/指针勾选/图片缩放未验证 | 记录；环境项；待 XI2 可用环境补测；不阻断 |
| KD-T10.6-07 | M10 沿用 | 跨应用系统剪贴板（B2 `arboard`）、拼写（B3）、语法高亮（B4）、LaTeX 编译（B6）、真实 IME（B7）、Wayland（B8）保持 blocked；终端/PTY 仍 blocked | 记录；不阻断 |
| KD-ENV-06 | M10 构建过程 | 共享 `CARGO_TARGET_DIR` 跨 worktree 污染沿用既有处置（flock 内仅清 `ct-editor` 旧产物）；最终集成态 `f3c97225` 门禁：ct-ui 438 passed、ct-editor 321 passed、workspace 1279 passed、fmt/clippy 0、smoke OK、m10_e2e 40 PASS | 闭环；`cargo test -p ct-ui` 单二进制 LTO 链接慢沿用 KD-ENV-05 口径（最终态已实跑） |


**AH/北仑确认（2026-12-31）**：接受 §4.15 M10 全部非阻断差异（KD-T10.2-01/02、KD-BR-04..09、KD-T10.4-01、KD-T10.5-01、KD-T10.6-01..07、KD-ENV-06），含文本转换/字符格式整节点粒度、无原生命令的行列移动/删表/重复行、嵌套表不落盘、对象/代码框属性对话框与 B5 归 M11、Xvfb 鼠标 NOT VERIFIED、列表细粒度元信息不可逆等；确认 `ui-parity-matrix.md` M10 统计（implemented 36 / logic-only 44 / missing 56 / blocked 7，合计 143）；确认沿用 B2/B3/B4/B6/B7/B8、终端 blocked 分级，M10 未新增三方依赖、无 unsafe；确认共享节点「渲染 master、写回 master」作为 M10 实现口径（原版只读语义差异如需区分留后续单列决策）；批准 M10 Gate 放行与发布存档（`reimpl → RustCT` `--no-ff`、annotated tag `m10`、推送与 `ls-remote` 复核）。

### 4.16 指针点击链路闭环更正（2026-12-31，KD-ENV-04 纠偏）

| 编号 | 来源 | 摘要 | 处置 |
| --- | --- | --- | --- |
| KD-ENV-04-CORR | A0/主 agent 现场复验 | 原“Xvfb XTest 不投递 XI2 ButtonPress”诊断有误：XI2 事件可达 GPUI，真实根因是 ct-ui 的匿名 `div` 未设置 GPUI `ElementId`，而 `on_click`/`on_drag`/tooltip 只在 `with_optional_element_state` 内注册，导致左键点击与悬停监听从未挂载；右键 `on_mouse_down` 不依赖 element state，故曾可触发。已新增 `crates/ct-ui/src/click_id.rs` 并在菜单顶层/动作行、工具栏、树行/箭头、命令面板、查找条、对话框按钮/首选项控件补齐稳定唯一 ID；同时修复 `TreeAction::ToggleExpand` 回调在 TreeView 更新栈内同步 `tree.update` 导致的重入 panic（`crates/ct-ui/src/app.rs`） | 闭环；2026-12-31 实测 Xvfb 1280×800 + openbox 下 `xdotool` 左键：文件菜单展开、视图→显示/隐藏工具栏生效、树节点选择/富文本切换、树箭头展开、工具栏按钮与悬停提示、中文界面均正常，见 `docs/rust/reports/evidence/mouse-click-fix-zh-{menu,tree,tooltip}.png`；§4.13/§4.14/§4.15 中引用 KD-ENV-04 的历史 NOT VERIFIED 仅代表当时状态，不改写历史记录，后续 Gate 以真实鼠标走查为准 |


## UI 差异基线（v3.0 / P0.3，2026-12-28 冻结）

- 逐项矩阵：`docs/rust/spec/ui-parity-matrix.md`（143 行 / 24 区域）；当前 implemented 13（9.09%）、logic-only 60（41.96%）、missing 63（44.06%）、blocked 7（4.90%）。注册表数据/headless 服务/占位文本均不计 implemented。
- 动作：上游 234 条真实动作，Rust 注册表 153 条，覆盖 65.38%，缺 81 条（Edit/Insert 24、Format 2、Tools 1、Tree 8、Find/Replace 2、View 9、Import 3、其他上下文菜单 32）——由 M8 命令接线与 M9–M12 分波补齐。
- 资产：顶层 SVG 372/372、主题 XML 12/12、zh_CN 1037 条已内嵌；缺失 476 图标（165×48px + 155 Light + 155 Dark + 1 .ico）、8 个 `.lang`、32 个语言目录、2 个 GTK CSS——目标波次见矩阵（M8 仅接入主窗所需主题/CSS/图标/字体，余留 M12）。
- blocked（审批项，未批不得改 Cargo）：终端/PTY（vt100+portable-pty）、系统剪贴板（arboard）、拼写（zspell/hunspell-rs）、代码框高亮（syntect+two-face）、原生文件选择器（rfd）、LaTeX 后端（typst 已排除）；已否决 `gettext-rs 0.9.0`（FFI/unsafe 冲突 + 离线不可得）。
- NOT VERIFIED：真实 IME 预编辑（XIM 后端/沙箱无 XIM）、Wayland 合成器渲染（无 weston/sway）、可编辑 GPUI 视图（gpui-rich editable 策略 spike 未做，M9 关键路径）。
- P0.4 冻结：M8 仅主窗口真实外壳（五区域/菜单/工具栏/状态栏/主题 CSS/命令接线/命令面板 i18n），不含可编辑视图/富内容/对话框/终端/文件选择器；禁止 placeholder/静态图/logic-only 进 Gate。依赖/风险详见 `docs/rust/reports/P0.3.md`、`gate-P0.md`。
