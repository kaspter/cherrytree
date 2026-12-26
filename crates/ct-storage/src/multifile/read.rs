//! Read-only implementation of [`load_multifile`].
//!
//! Upstream reference: `src/ct/ct_storage_multifile.cc` (`populate_treestore`,
//! `get_child_nodes_dirs`, `read_blob`), `src/ct/ct_storage_xml.cc`
//! (`get_parser_header_only`, `_create_image_from_xml`),
//! `src/ct/ct_misc_utils.cc` (`str::replace_xml_body`).
//!
//! The per-node XML snapshot has the same `<cherrytree><node …/></cherrytree>`
//! shape as a single-file `.ctd`, so the XML projection is delegated to
//! [`crate::ctd::parse_ctd_str`]; this module adds the directory hierarchy,
//! external sha256 blob resolution, shared-node cloning and the malformed
//! header-only fallback.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ct_core::{
    AnchorKind, AnchoredObject, Bookmark, Document, NodeContent, NodeData, NodeEntry, NodeId,
    StorageKind,
};
use thiserror::Error;

use crate::ctd::{CtdError, RawXmlElement, parse_ctd_str};

/// Upstream `CtStorageMultiFile::SUBNODES_LST`.
pub const SUBNODES_LST: &str = "subnodes.lst";
/// Upstream `CtStorageMultiFile::BOOKMARKS_LST`.
pub const BOOKMARKS_LST: &str = "bookmarks.lst";
/// Upstream `CtStorageMultiFile::NODE_XML`.
pub const NODE_XML: &str = "node.xml";
/// Upstream `CtImageLatex::LatexSpecialFilename` (kept in sync with `ctd`).
const LATEX_SPECIAL_FILENAME: &str = "__ct_special.tex";

/// Errors returned while reading a multifile directory.
#[derive(Debug, Error)]
pub enum MultifileError {
    /// Root path does not exist or is not a readable directory.
    #[error("root multifile path is not a directory: {path}")]
    NotADirectory {
        /// Path that was expected to be the multifile root.
        path: PathBuf,
    },
    /// Root `subnodes.lst` is missing.
    ///
    /// Upstream would fall back to an empty document when the root index is
    /// absent; the T1.6 task card freezes this case as an explicit error.
    #[error("root index file missing: {path}")]
    MissingRootIndex {
        /// Path of the expected root index file.
        path: PathBuf,
    },
    /// A node directory is a symbolic link.
    #[error("node directory must not be a symbolic link: {path}")]
    SymlinkNodeDir {
        /// Symbolic link node directory.
        path: PathBuf,
    },
    /// Filesystem access failure.
    #[error("cannot access {path}: {source}")]
    Io {
        /// Affected path.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: io::Error,
    },
    /// A subnodes index token is not a positive decimal integer.
    #[error("invalid CSV token '{raw}' in {file}")]
    InvalidCsvToken {
        /// Index/list path carrying the bad token.
        file: PathBuf,
        /// Raw token text.
        raw: String,
    },
    /// Two entries in a subnodes list reuse the same node id.
    #[error("duplicate node id {id} in {path}")]
    DuplicateNodeId {
        /// Repeated id.
        id: i64,
        /// Index/list path carrying the duplicate.
        path: PathBuf,
    },
    /// A node directory has no `node.xml`.
    #[error("missing node.xml for node {node_id}: {path}")]
    MissingNodeXml {
        /// Owning node id.
        node_id: i64,
        /// Node XML path expected to exist.
        path: PathBuf,
    },
    /// A node XML file cannot be parsed even after the header-only fallback.
    #[error("cannot parse node {node_id} XML {path}: {source}")]
    NodeXmlParse {
        /// Node id the directory belongs to.
        node_id: i64,
        /// Node XML path.
        path: PathBuf,
        /// Underlying XML parser error.
        #[source]
        source: CtdError,
    },
    /// The `sha256sum` attribute is not a 64-char hex digest.
    #[error("invalid sha256 '{hash}' for node {node_id} ({path})")]
    InvalidSha256 {
        /// Node carrying the bad digest.
        node_id: i64,
        /// Raw digest string.
        hash: String,
        /// Node directory for context.
        path: PathBuf,
    },
    /// The external blob referenced by `sha256sum` was not found in the node directory.
    #[error("missing blob sha256 {hash} for node {node_id} in {dir}")]
    MissingBlob {
        /// Node carrying the reference.
        node_id: i64,
        /// Referenced digest.
        hash: String,
        /// Node directory searched.
        dir: PathBuf,
    },
    /// A blob entry is a symbolic link or escapes the node directory.
    #[error("refusing unsafe blob for node {node_id}: {path}: {reason}")]
    UnsafeBlob {
        /// Node carrying the reference.
        node_id: i64,
        /// Rejected blob path.
        path: PathBuf,
        /// Why the entry was rejected.
        reason: String,
    },
    /// A node directory resolves outside the multifile root.
    #[error("refusing unsafe node directory {path}: {reason}")]
    UnsafeNodeDir {
        /// Rejected node directory.
        path: PathBuf,
        /// Why the directory was rejected.
        reason: String,
    },
    /// Shared node references a master that is not present in the document.
    #[error("shared node {node_id} references missing master {master_id}")]
    MissingMaster {
        /// Shared node id.
        node_id: i64,
        /// Missing master id.
        master_id: i64,
    },
    /// Shared-node inheritance contains a cycle.
    #[error("shared node master cycle involving node {0}")]
    SharedMasterCycle(i64),
    /// A parsed external blob has no matching anchored object in the model.
    #[error("node {node_id}: {kind} at offset {offset} has no matching model object")]
    AnchorMismatch {
        /// Owning node id.
        node_id: i64,
        /// Anchored object kind.
        kind: String,
        /// Model offset.
        offset: usize,
    },
    /// `ct-core` tree invariant failure.
    #[error(transparent)]
    Core(#[from] ct_core::CoreError),
}

/// Result of a successful multifile load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultifileLoadResult {
    /// Projected document model (`storage_kind = MultiFile`).
    pub document: Document,
}

/// Load a multifile directory from disk without modifying it.
///
/// The directory is read-only: this function never writes, renames or deletes
/// files under the source path, and never attempts backup restoration (the
/// upstream backup-fallback path is intentionally out of scope).
pub fn load_multifile(path: impl AsRef<Path>) -> Result<MultifileLoadResult, MultifileError> {
    let root = path.as_ref();
    let root_meta = fs::symlink_metadata(root).map_err(|source| MultifileError::Io {
        path: root.to_path_buf(),
        source,
    })?;
    if root_meta.file_type().is_symlink() {
        return Err(MultifileError::SymlinkNodeDir {
            path: root.to_path_buf(),
        });
    }
    if !root_meta.is_dir() {
        return Err(MultifileError::NotADirectory {
            path: root.to_path_buf(),
        });
    }
    let canon_root = fs::canonicalize(root).map_err(|source| MultifileError::Io {
        path: root.to_path_buf(),
        source,
    })?;

    let index_path = root.join(SUBNODES_LST);
    if !index_path.is_file() {
        return Err(MultifileError::MissingRootIndex { path: index_path });
    }
    let index_text = fs::read_to_string(&index_path).map_err(|source| MultifileError::Io {
        path: index_path.clone(),
        source,
    })?;
    let root_ids = parse_id_list(&index_text, &index_path)?;

    let mut document = Document::with_storage_kind(StorageKind::MultiFile);
    let mut pending_shared: Vec<NodeId> = Vec::new();
    let mut seen: HashSet<i64> = HashSet::new();

    for id in root_ids {
        load_node(
            root,
            &canon_root,
            id,
            NodeId::ROOT,
            &mut document,
            &mut pending_shared,
            &mut seen,
        )?;
    }

    resolve_shared(&mut document, &pending_shared)?;
    document.bookmarks = parse_bookmarks(root)?;

    Ok(MultifileLoadResult { document })
}

/// Recursively load one node directory and attach it under `parent`.
#[allow(clippy::too_many_arguments)]
fn load_node(
    parent_dir: &Path,
    canon_root: &Path,
    id: i64,
    parent: NodeId,
    document: &mut Document,
    pending_shared: &mut Vec<NodeId>,
    seen: &mut HashSet<i64>,
) -> Result<(), MultifileError> {
    let node_dir = parent_dir.join(id.to_string());
    let dir_meta = fs::symlink_metadata(&node_dir).map_err(|source| MultifileError::Io {
        path: node_dir.clone(),
        source,
    })?;
    let canon_node = fs::canonicalize(&node_dir).map_err(|source| MultifileError::Io {
        path: node_dir.clone(),
        source,
    })?;
    // 先做目录逃逸校验：解析后落到根目录之外（含指向外部的符号链接）判越界；
    // 根目录内的符号链接随后单独判为不支持的链接节点目录。
    if !canon_node.starts_with(canon_root) {
        return Err(MultifileError::UnsafeNodeDir {
            path: node_dir.clone(),
            reason: "node directory resolves outside the multifile root".to_owned(),
        });
    }
    if dir_meta.file_type().is_symlink() {
        return Err(MultifileError::SymlinkNodeDir {
            path: node_dir.clone(),
        });
    }
    if !dir_meta.is_dir() {
        return Err(MultifileError::NotADirectory {
            path: node_dir.clone(),
        });
    }

    let node_xml_path = node_dir.join(NODE_XML);
    if !node_xml_path.is_file() {
        return Err(MultifileError::MissingNodeXml {
            node_id: id,
            path: node_xml_path.clone(),
        });
    }
    let xml_text = fs::read_to_string(&node_xml_path).map_err(|source| MultifileError::Io {
        path: node_xml_path.clone(),
        source,
    })?;

    let opening_attrs =
        node_opening_attrs(&xml_text).ok_or_else(|| MultifileError::NodeXmlParse {
            node_id: id,
            path: node_xml_path.clone(),
            source: CtdError::Xml("no <node> opening tag".to_owned()),
        })?;
    // 目录名只用于按索引导航；节点真实 id 取自 XML unique_id，不对二者一致性做强校验（spec §1.2）。
    let master_id = attr_value(opening_attrs, "master_id")
        .and_then(|v| parse_i64_opt(v.trim()))
        .filter(|m| *m > 0);

    let entry_id = NodeId::new(id);
    // XML 中声明的 unique_id（非共享节点以投影结果为准），用于跨目录重复 id 检出。
    let xml_id: Option<i64>;
    let entry = match master_id {
        // 共享非主节点：自身 data/content 在全树加载后由 master 克隆，
        // 这里先放空条目，不能交给 ctd 解析器做 eager 的 missing-master 校验。
        Some(master) => {
            xml_id = attr_value(opening_attrs, "unique_id")
                .and_then(|v| parse_i64_opt(v.trim()))
                .filter(|v| *v > 0);
            NodeEntry {
                data: NodeData::default(),
                content: NodeContent::default(),
                shared_master_id: Some(NodeId::new(master)),
            }
        }
        None => {
            let parsed = parse_node_xml(id, &xml_text, &node_xml_path)?;
            let (parsed_id, mut entry) = take_single_entry(&parsed.document, id, &node_xml_path)?;
            xml_id = Some(parsed_id.raw());
            let raw_node = parsed
                .raw
                .root
                .elements()
                .find(|element| element.name == "node")
                .ok_or_else(|| MultifileError::NodeXmlParse {
                    node_id: id,
                    path: node_xml_path.clone(),
                    source: CtdError::Xml("missing <node> element".to_owned()),
                })?;
            resolve_external_blobs(&node_dir, id, raw_node, &mut entry)?;
            entry
        }
    };

    // 跨目录重复 id 检出：目录索引 id 与 XML unique_id 任一已在树中出现即报错，
    // 不只依赖单个 subnodes.lst 内的去重；二者相等是同一节点，不算重复。
    if !seen.insert(id) {
        return Err(MultifileError::DuplicateNodeId {
            id,
            path: node_xml_path.clone(),
        });
    }
    if let Some(xml_id) = xml_id
        && xml_id != id
        && !seen.insert(xml_id)
    {
        return Err(MultifileError::DuplicateNodeId {
            id: xml_id,
            path: node_xml_path.clone(),
        });
    }

    document.tree.append_child(parent, entry_id, entry)?;

    if master_id.is_some() {
        pending_shared.push(entry_id);
    }

    let child_index = node_dir.join(SUBNODES_LST);
    if child_index.is_file() {
        let child_text = fs::read_to_string(&child_index).map_err(|source| MultifileError::Io {
            path: child_index.clone(),
            source,
        })?;
        let child_ids = parse_id_list(&child_text, &child_index)?;
        for child_id in child_ids {
            load_node(
                &node_dir,
                canon_root,
                child_id,
                entry_id,
                document,
                pending_shared,
                seen,
            )?;
        }
    }
    Ok(())
}

/// Parse one `node.xml`, falling back to the header-only recovery on parse failure.
fn parse_node_xml(
    id: i64,
    xml_text: &str,
    node_xml_path: &Path,
) -> Result<crate::ctd::CtdLoadResult, MultifileError> {
    match parse_ctd_str(xml_text) {
        Ok(loaded) => Ok(loaded),
        // 只有 XML 语法/解析层失败（畸形标签、非法字符引用、非 cherrytree 根等）才做
        // header-only 兜底；语义投影错误（非法 base64、锚点越界、节点 id 非法等）属于
        // 真实数据错误，必须直接上抛，不能被 PARSING ERROR 兜底掩盖。
        Err(first) if is_xml_parse_failure(&first) => match parse_header_only(xml_text) {
            Ok(recovered) => Ok(recovered),
            Err(_) => Err(MultifileError::NodeXmlParse {
                node_id: id,
                path: node_xml_path.to_path_buf(),
                source: first,
            }),
        },
        Err(source) => Err(MultifileError::NodeXmlParse {
            node_id: id,
            path: node_xml_path.to_path_buf(),
            source,
        }),
    }
}

/// Whether a `CtdError` originates from the raw XML parsing stage and is
/// eligible for the header-only recovery. Projection/semantic errors are
/// excluded so they surface to the caller unchanged.
fn is_xml_parse_failure(err: &CtdError) -> bool {
    matches!(
        err,
        CtdError::Xml(_) | CtdError::InvalidRoot { .. } | CtdError::InvalidUtf8(_)
    )
}

/// Extract the sole `<node>` entry from a parsed one-node document.
fn take_single_entry(
    document: &Document,
    expected_id: i64,
    node_xml_path: &Path,
) -> Result<(NodeId, NodeEntry), MultifileError> {
    let children = document.tree.children_of(NodeId::ROOT)?;
    let Some(&entry_id) = children.first() else {
        return Err(MultifileError::NodeXmlParse {
            node_id: expected_id,
            path: node_xml_path.to_path_buf(),
            source: CtdError::Xml("document contains no <node> element".to_owned()),
        });
    };
    if children.len() > 1 {
        return Err(MultifileError::NodeXmlParse {
            node_id: expected_id,
            path: node_xml_path.to_path_buf(),
            source: CtdError::Xml("node.xml must contain exactly one <node> element".to_owned()),
        });
    }
    let entry = document
        .tree
        .get(entry_id)
        .cloned()
        .ok_or(MultifileError::Core(ct_core::CoreError::NodeNotFound(
            entry_id,
        )))?;
    Ok((entry_id, entry))
}

/// Reconstruct a header-only XML buffer after the upstream
/// `get_parser_header_only` / `replace_xml_body` semantics: keep the
/// `<cherrytree>` and `<node …>` opening tag, drop the whole body, insert a
/// single `PARSING ERROR` rich text, and force `readonly="1"`.
fn parse_header_only(xml_text: &str) -> Result<crate::ctd::CtdLoadResult, CtdError> {
    let node_start = xml_text
        .find("<node")
        .ok_or_else(|| CtdError::Xml("header fallback: no <node> tag".to_owned()))?;
    let open_end = xml_text[node_start..]
        .find('>')
        .ok_or_else(|| CtdError::Xml("header fallback: unterminated <node> tag".to_owned()))?;
    let opening = &xml_text[node_start..=node_start + open_end];
    let attr_text = opening["<node".len()..opening.len() - 1].trim();
    let attrs = force_readonly(attr_text);
    let recovered = format!(
        "<cherrytree><node {attrs}><rich_text>PARSING ERROR</rich_text></node></cherrytree>"
    );
    parse_ctd_str(&recovered)
}

/// Drop any existing `readonly` attribute and inject `readonly="1"`.
fn force_readonly(attrs: &str) -> String {
    let mut kept: Vec<&str> = attr_tokens(attrs)
        .into_iter()
        .filter(|token| {
            let name = token.split('=').next().unwrap_or(token);
            !name.eq_ignore_ascii_case("readonly")
        })
        .collect();
    kept.push("readonly=\"1\"");
    kept.join(" ")
}

/// Resolve external sha256 blobs referenced by this node's encoded widgets.
fn resolve_external_blobs(
    node_dir: &Path,
    node_id: i64,
    raw_node: &RawXmlElement,
    entry: &mut NodeEntry,
) -> Result<(), MultifileError> {
    let descriptors = collect_image_descriptors(raw_node);
    if descriptors.is_empty() {
        return Ok(());
    }
    let anchors = &mut entry.content.anchors;
    let mut consumed = vec![false; anchors.len()];

    for desc in descriptors {
        let Some(hash) = desc.hash else {
            continue;
        };
        // 上游仅对 ImagePng / EmbeddedFile 走外部 blob；锚点与 LaTeX 忽略 sha256。
        if !matches!(desc.kind, AnchorKind::ImagePng | AnchorKind::ImageEmbFile) {
            continue;
        }
        let blob = read_blob(node_dir, node_id, &hash)?;
        let position = anchors
            .iter()
            .position(|anchor| anchor.kind() == desc.kind && anchor.char_offset() == desc.offset);
        let Some(position) = position else {
            return Err(MultifileError::AnchorMismatch {
                node_id,
                kind: desc.kind.as_str().to_owned(),
                offset: desc.offset,
            });
        };
        if consumed[position] {
            return Err(MultifileError::AnchorMismatch {
                node_id,
                kind: desc.kind.as_str().to_owned(),
                offset: desc.offset,
            });
        }
        consumed[position] = true;
        match &mut anchors[position] {
            AnchoredObject::ImagePng(png) => png.png = blob,
            AnchoredObject::ImageEmbFile(emb) => emb.blob = blob,
            other => {
                return Err(MultifileError::AnchorMismatch {
                    node_id,
                    kind: other.kind().as_str().to_owned(),
                    offset: desc.offset,
                });
            }
        }
    }
    Ok(())
}

/// One encoded widget reference extracted from the raw node XML.
struct ImageDescriptor {
    kind: AnchorKind,
    offset: usize,
    hash: Option<String>,
}

/// Walk the raw node children in document order and classify encoded widgets,
/// reproducing the upstream image classification order and the ctd offset
/// normalization (raw XML offset minus earlier anchored widgets).
fn collect_image_descriptors(raw_node: &RawXmlElement) -> Vec<ImageDescriptor> {
    let mut descriptors = Vec::new();
    let mut text_chars: usize = 0;
    let mut prior_anchors: usize = 0;

    for child in raw_node.elements() {
        match child.name.as_str() {
            "rich_text" => {
                text_chars += child.text_content().chars().count();
            }
            "codebox" | "table" => {
                prior_anchors += 1;
            }
            "encoded_png" => {
                let offset = normalized_offset(child, text_chars, prior_anchors);
                prior_anchors += 1;
                let anchor = child.attr("anchor").unwrap_or("");
                let filename = child.attr("filename").unwrap_or("");
                let kind = if !anchor.is_empty() {
                    AnchorKind::ImageAnchor
                } else if filename == LATEX_SPECIAL_FILENAME {
                    AnchorKind::ImageLatex
                } else if !filename.is_empty() {
                    AnchorKind::ImageEmbFile
                } else {
                    AnchorKind::ImagePng
                };
                let hash = child
                    .attr("sha256sum")
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned);
                descriptors.push(ImageDescriptor { kind, offset, hash });
            }
            _ => {}
        }
    }
    descriptors
}

/// Normalize an XML `char_offset` to the core model's plain-text offset.
fn normalized_offset(element: &RawXmlElement, text_chars: usize, prior_anchors: usize) -> usize {
    let raw = element
        .attr("char_offset")
        .and_then(parse_i64_opt)
        .unwrap_or_else(|| {
            i64::try_from(text_chars.saturating_add(prior_anchors)).unwrap_or(i64::MAX)
        });
    let raw = if raw <= 0 {
        0
    } else {
        usize::try_from(raw).unwrap_or(usize::MAX)
    };
    raw.saturating_sub(prior_anchors)
}

/// Read an external blob from a node directory using the upstream `read_blob`
/// security rules: 64 hex chars, regular non-symlink file, canonicalized parent
/// must be the node directory itself.
fn read_blob(node_dir: &Path, node_id: i64, hash: &str) -> Result<Vec<u8>, MultifileError> {
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(MultifileError::InvalidSha256 {
            node_id,
            hash: hash.to_owned(),
            path: node_dir.to_path_buf(),
        });
    }
    let canon_dir = fs::canonicalize(node_dir).map_err(|source| MultifileError::Io {
        path: node_dir.to_path_buf(),
        source,
    })?;
    let entries = fs::read_dir(node_dir).map_err(|source| MultifileError::Io {
        path: node_dir.to_path_buf(),
        source,
    })?;
    // 命中过候选但被安全规则拒绝（符号链接/非普通文件/越界）的首个候选，用于区分 UnsafeBlob 与 MissingBlob。
    let mut unsafe_match: Option<(PathBuf, String)> = None;
    for entry in entries {
        let entry = entry.map_err(|source| MultifileError::Io {
            path: node_dir.to_path_buf(),
            source,
        })?;
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        let is_exact_or_ext = name.as_ref() == hash
            || (name.len() > hash.len()
                && name.starts_with(hash)
                && name.as_bytes()[hash.len()] == b'.');
        if !is_exact_or_ext {
            continue;
        }
        let file_type = entry.file_type().map_err(|source| MultifileError::Io {
            path: entry.path(),
            source,
        })?;
        if file_type.is_symlink() {
            unsafe_match = Some((entry.path(), "blob is a symbolic link".to_owned()));
            continue;
        }
        if !file_type.is_file() {
            unsafe_match = Some((entry.path(), "blob is not a regular file".to_owned()));
            continue;
        }
        let canon_file = fs::canonicalize(entry.path()).map_err(|source| MultifileError::Io {
            path: entry.path(),
            source,
        })?;
        if canon_file.parent() != Some(canon_dir.as_path()) {
            unsafe_match = Some((
                entry.path(),
                "blob resolves outside the node directory".to_owned(),
            ));
            continue;
        }
        return fs::read(entry.path()).map_err(|source| MultifileError::Io {
            path: entry.path(),
            source,
        });
    }
    if let Some((path, reason)) = unsafe_match {
        return Err(MultifileError::UnsafeBlob {
            node_id,
            path,
            reason,
        });
    }
    Err(MultifileError::MissingBlob {
        node_id,
        hash: hash.to_owned(),
        dir: node_dir.to_path_buf(),
    })
}

/// Resolve shared non-master nodes: clone the master's `data`/`content` onto
/// each shared node, keeping `shared_master_id`. Rejects missing masters and
/// cycles, matching the ctd loader's reference behavior.
fn resolve_shared(document: &mut Document, pending: &[NodeId]) -> Result<(), MultifileError> {
    let mut ids = pending.to_vec();
    ids.sort_unstable();
    for start in ids {
        let mut path = Vec::new();
        let mut current = start;
        let base = loop {
            if path.contains(&current) {
                return Err(MultifileError::SharedMasterCycle(current.raw()));
            }
            let entry =
                document
                    .tree
                    .get(current)
                    .cloned()
                    .ok_or(MultifileError::MissingMaster {
                        node_id: current.raw(),
                        master_id: current.raw(),
                    })?;
            match entry.shared_master_id {
                Some(master) => {
                    path.push(current);
                    if !document.tree.contains(master) {
                        return Err(MultifileError::MissingMaster {
                            node_id: current.raw(),
                            master_id: master.raw(),
                        });
                    }
                    current = master;
                }
                None => break entry,
            }
        };
        for shared_id in path.into_iter().rev() {
            let existing =
                document
                    .tree
                    .get(shared_id)
                    .cloned()
                    .ok_or(MultifileError::MissingMaster {
                        node_id: shared_id.raw(),
                        master_id: shared_id.raw(),
                    })?;
            let slot = document
                .tree
                .get_mut(shared_id)
                .ok_or(MultifileError::MissingMaster {
                    node_id: shared_id.raw(),
                    master_id: shared_id.raw(),
                })?;
            *slot = NodeEntry {
                data: base.data.clone(),
                content: base.content.clone(),
                shared_master_id: existing.shared_master_id,
            };
        }
    }
    Ok(())
}

/// Parse a comma-separated positive integer list (whitespace tolerant).
fn parse_id_list(text: &str, list_path: &Path) -> Result<Vec<i64>, MultifileError> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for token in text.split(',') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let id = parse_i64_opt(token).ok_or_else(|| MultifileError::InvalidCsvToken {
            file: list_path.to_path_buf(),
            raw: token.to_owned(),
        })?;
        if id <= 0 {
            return Err(MultifileError::InvalidCsvToken {
                file: list_path.to_path_buf(),
                raw: token.to_owned(),
            });
        }
        if !seen.insert(id) {
            return Err(MultifileError::DuplicateNodeId {
                id,
                path: list_path.to_path_buf(),
            });
        }
        out.push(id);
    }
    Ok(out)
}

/// Parse bookmarks: optional CSV, deduped, non-positive ids filtered, file order kept.
fn parse_bookmarks(root: &Path) -> Result<Vec<Bookmark>, MultifileError> {
    let path = root.join(BOOKMARKS_LST);
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path).map_err(|source| MultifileError::Io {
        path: path.clone(),
        source,
    })?;
    let mut seen = HashSet::new();
    let mut bookmarks = Vec::new();
    for token in text.split(',') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let Some(id) = parse_i64_opt(token) else {
            continue;
        };
        if id <= 0 || !seen.insert(id) {
            continue;
        }
        bookmarks.push(Bookmark::new(
            NodeId::new(id),
            i64::try_from(bookmarks.len() + 1).unwrap_or(i64::MAX),
        ));
    }
    Ok(bookmarks)
}

/// Extract the attribute text between `<node` and the opening tag's `>`.
fn node_opening_attrs(xml_text: &str) -> Option<&str> {
    let start = xml_text.find("<node")?;
    let end = xml_text[start..].find('>')?;
    Some(xml_text[start + "<node".len()..start + end].trim())
}

/// Read a single attribute value from an opening tag attribute list.
fn attr_value(attrs: &str, name: &str) -> Option<String> {
    for token in attr_tokens(attrs) {
        let Some(eq) = token.find('=') else {
            continue;
        };
        let (attr_name, raw_value) = (&token[..eq], token[eq + 1..].trim().trim_end_matches('/'));
        if attr_name.eq_ignore_ascii_case(name) {
            return Some(unquote(raw_value));
        }
    }
    None
}

/// Split an opening tag attribute list on whitespace outside quotes.
fn attr_tokens(attrs: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let bytes = attrs.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        let mut in_single = false;
        let mut in_double = false;
        while i < bytes.len() {
            let b = bytes[i];
            match b {
                b'\'' if !in_double => in_single = !in_single,
                b'"' if !in_single => in_double = !in_double,
                _ if b.is_ascii_whitespace() && !in_single && !in_double => break,
                _ => {}
            }
            i += 1;
        }
        tokens.push(&attrs[start..i]);
    }
    tokens
}

fn unquote(value: &str) -> String {
    let b = value.as_bytes();
    if b.len() >= 2 && (b[0] == b'\'' || b[0] == b'"') && b.last() == Some(&b[0]) {
        value[1..b.len() - 1].to_owned()
    } else {
        value.to_owned()
    }
}

/// Strict signed decimal integer parse: the whole token (after trimming)
/// must be an optional sign followed by digits; trailing non-digits and
/// out-of-range values are rejected as `None` instead of being silently
/// clamped or partially consumed.
fn parse_i64_opt(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    let (negative, digits) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    if digits.is_empty() {
        return None;
    }
    let mut magnitude: u128 = 0;
    for ch in digits.chars() {
        let digit = ch.to_digit(10)?;
        magnitude = magnitude.checked_mul(10)?.checked_add(u128::from(digit))?;
    }
    Some(if negative {
        let min_magnitude = (i64::MAX as u128) + 1;
        if magnitude > min_magnitude {
            return None;
        }
        // 2^63 对应 i64::MIN，不能再取负（会溢出）。
        if magnitude == min_magnitude {
            i64::MIN
        } else {
            -(magnitude as i64)
        }
    } else {
        if magnitude > i64::MAX as u128 {
            return None;
        }
        magnitude as i64
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::AnchoredObject;
    use std::fs;

    fn fixture_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ct-testkit/fixtures")
            .join(name)
    }

    fn ids(tree: &ct_core::NodeTree, parent: NodeId) -> Vec<i64> {
        tree.children_of(parent)
            .unwrap()
            .iter()
            .map(|id| id.raw())
            .collect()
    }

    fn node_xml(id: i64, master: i64, name: &str, body: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<cherrytree><node unique_id=\"{id}\" master_id=\"{master}\" name=\"{name}\">{body}</node></cherrytree>"
        )
    }

    fn write_node(dir: &Path, id: i64, xml: &str) -> PathBuf {
        let node_dir = dir.join(id.to_string());
        fs::create_dir_all(&node_dir).unwrap();
        fs::write(node_dir.join(NODE_XML), xml.as_bytes()).unwrap();
        node_dir
    }

    fn write_subnodes(dir: &Path, csv: &str) {
        fs::write(dir.join(SUBNODES_LST), csv.as_bytes()).unwrap();
    }

    #[test]
    fn multifile_read_test_papka_full_tree() {
        let loaded = load_multifile(fixture_path("test_папка")).expect("fixture loads");
        let doc = &loaded.document;
        assert_eq!(doc.storage_kind, Some(StorageKind::MultiFile));
        assert_eq!(doc.tree.len(), 10);
        assert_eq!(ids(&doc.tree, NodeId::ROOT), vec![1, 2, 4, 10, 5]);
        assert_eq!(ids(&doc.tree, NodeId::new(2)), vec![3, 6, 7]);
        assert_eq!(ids(&doc.tree, NodeId::new(6)), vec![8, 9]);

        assert_eq!(
            doc.bookmarks,
            vec![
                Bookmark::new(NodeId::new(1), 1),
                Bookmark::new(NodeId::new(2), 2),
            ]
        );

        let n4 = doc.node(NodeId::new(4)).unwrap();
        assert!(n4.data.is_readonly);
        assert_eq!(n4.data.custom_icon_id, 45);

        let n5 = doc.node(NodeId::new(5)).unwrap();
        assert_eq!(n5.content.anchors.len(), 7);
        assert!(n5.content.has_codebox() && n5.content.has_table() && n5.content.has_image());

        let AnchoredObject::CodeBox(codebox) = &n5.content.anchors[0] else {
            panic!("expected codebox");
        };
        assert_eq!(codebox.char_offset, 28);
        assert_eq!(codebox.syntax, "python");
        assert_eq!(codebox.width, 297);
        assert_eq!(codebox.height, 50);

        let AnchoredObject::ImageAnchor(anchor) = &n5.content.anchors[1] else {
            panic!("expected anchor");
        };
        assert_eq!(anchor.char_offset, 38);
        assert_eq!(anchor.anchor_name, "йцукенгшщз");

        let AnchoredObject::TableHeavy(heavy) = &n5.content.anchors[2] else {
            panic!("expected heavy table");
        };
        assert_eq!(heavy.char_offset, 47);
        let AnchoredObject::TableLight(light) = &n5.content.anchors[3] else {
            panic!("expected light table");
        };
        assert_eq!(light.char_offset, 48);
        assert!(light.text.contains("is_light=\"1\""));

        let AnchoredObject::ImagePng(png) = &n5.content.anchors[4] else {
            panic!("expected png");
        };
        assert_eq!(png.char_offset, 57);
        assert_eq!(png.link, "webs http://www.ansa.it");
        let png_bytes = fs::read(fixture_path(
            "test_папка/5/5fca3acaf280d30c46d74bf1a281324ceda43272ddad16942010a1cbfcda3107.png",
        ))
        .unwrap();
        assert_eq!(png.png, png_bytes);
        assert_eq!(png.png.len(), 2870);

        let AnchoredObject::ImageEmbFile(emb) = &n5.content.anchors[5] else {
            panic!("expected embedded file");
        };
        assert_eq!(emb.char_offset, 74);
        assert_eq!(emb.file_name, "йцукенгшщз.txt");
        assert_eq!(emb.time, 1_565_442_560);
        let txt_bytes = fs::read(fixture_path(
            "test_папка/5/e3e7946d63c8627b1d0633cd03b18493166ddd2c0fa1b8b17bc7c590abaa8bcb.txt",
        ))
        .unwrap();
        assert_eq!(emb.blob, txt_bytes);
        assert_eq!(emb.blob.len(), 21);

        let AnchoredObject::ImageLatex(latex) = &n5.content.anchors[6] else {
            panic!("expected latex");
        };
        assert_eq!(latex.char_offset, 92);
        assert!(latex.latex.contains("$a^2+b^2=c^2$"));

        let shared = doc.node(NodeId::new(10)).unwrap();
        assert_eq!(shared.shared_master_id, Some(NodeId::new(5)));
        assert_eq!(shared.data, n5.data);
        assert_eq!(shared.content, n5.content);
    }

    #[test]
    fn multifile_read_sourcherry_header_only_fallback() {
        let loaded = load_multifile(fixture_path("SourCherry")).expect("SourCherry loads");
        let doc = &loaded.document;
        assert_eq!(doc.tree.len(), 1);
        let node = doc.node(NodeId::new(113)).unwrap();
        assert_eq!(node.data.name, "ChatGPT");
        assert!(node.data.is_readonly);
        assert_eq!(node.content.plain_text(), "PARSING ERROR");
        assert!(node.content.anchors.is_empty());
    }

    #[test]
    fn multifile_read_rejects_missing_root_index() {
        let dir = tempfile::tempdir().unwrap();
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(
            matches!(err, MultifileError::MissingRootIndex { .. }),
            "{err}"
        );
    }

    #[test]
    fn multifile_read_rejects_non_directory_root() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("not-a-dir");
        fs::write(&file, "x").unwrap();
        let err = load_multifile(&file).unwrap_err();
        assert!(matches!(err, MultifileError::NotADirectory { .. }), "{err}");
    }

    #[test]
    fn multifile_read_rejects_missing_node_xml() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "1");
        write_node(
            dir.path(),
            1,
            &node_xml(1, 0, "n", "<rich_text>hi</rich_text>"),
        );
        fs::remove_file(dir.path().join("1").join(NODE_XML)).unwrap();
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(
            matches!(err, MultifileError::MissingNodeXml { .. }),
            "{err}"
        );
    }

    #[test]
    fn multifile_read_rejects_symlink_node_directory() {
        let dir = tempfile::tempdir().unwrap();
        // 根目录内的真实节点目录，作为根内符号链接的目标。
        write_node(
            dir.path(),
            2,
            &node_xml(2, 0, "real", "<rich_text>hi</rich_text>"),
        );
        write_subnodes(dir.path(), "1");
        std::os::unix::fs::symlink(dir.path().join("2"), dir.path().join("1")).unwrap();
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(
            matches!(err, MultifileError::SymlinkNodeDir { .. }),
            "{err}"
        );
    }

    #[test]
    fn multifile_read_rejects_escaping_node_directory() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(
            outside.path().join(NODE_XML),
            node_xml(1, 0, "n", "<rich_text>hi</rich_text>"),
        )
        .unwrap();
        write_subnodes(dir.path(), "1");
        std::os::unix::fs::symlink(outside.path(), dir.path().join("1")).unwrap();
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(matches!(err, MultifileError::UnsafeNodeDir { .. }), "{err}");
    }

    #[test]
    fn multifile_read_rejects_invalid_sha256() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "1");
        let body = "<encoded_png sha256sum=\"zz\"/>";
        write_node(dir.path(), 1, &node_xml(1, 0, "n", body));
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(matches!(err, MultifileError::InvalidSha256 { .. }), "{err}");
    }

    #[test]
    fn multifile_read_rejects_missing_blob() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "1");
        let hash = "a".repeat(64);
        let body = format!("<encoded_png sha256sum=\"{}\"/>", hash);
        write_node(dir.path(), 1, &node_xml(1, 0, "n", &body));
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(
            matches!(err, MultifileError::MissingBlob { hash: ref got, .. } if got == &hash),
            "{err}"
        );
    }

    #[test]
    fn multifile_read_rejects_symlink_blob() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let secret = outside.path().join("secret.bin");
        fs::write(&secret, b"secret").unwrap();
        write_subnodes(dir.path(), "1");
        let hash = "c".repeat(64);
        let body = format!("<encoded_png sha256sum=\"{}\"/>", hash);
        let node_dir = write_node(dir.path(), 1, &node_xml(1, 0, "n", &body));
        std::os::unix::fs::symlink(secret, node_dir.join(format!("{hash}.txt"))).unwrap();
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(matches!(err, MultifileError::UnsafeBlob { .. }), "{err}");
    }

    #[test]
    fn multifile_read_rejects_invalid_subnodes_token() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "abc");
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(
            matches!(err, MultifileError::InvalidCsvToken { .. }),
            "{err}"
        );
    }

    #[test]
    fn multifile_read_rejects_duplicate_node_id() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "1,1");
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(
            matches!(err, MultifileError::DuplicateNodeId { id: 1, .. }),
            "{err}"
        );
    }

    #[test]
    fn multifile_read_rejects_missing_master() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "1");
        write_node(dir.path(), 1, &node_xml(1, 99, "shared", ""));
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(
            matches!(
                err,
                MultifileError::MissingMaster {
                    node_id: 1,
                    master_id: 99
                }
            ),
            "{err}"
        );
    }

    #[test]
    fn multifile_read_rejects_shared_master_cycle() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "1,2");
        write_node(dir.path(), 1, &node_xml(1, 2, "a", ""));
        write_node(dir.path(), 2, &node_xml(2, 1, "b", ""));
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(matches!(err, MultifileError::SharedMasterCycle(_)), "{err}");
    }

    #[test]
    fn multifile_read_rejects_non_regular_blob_candidate() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "1");
        let hash = "d".repeat(64);
        let body = format!("<encoded_png sha256sum=\"{}\"/>", hash);
        let node_dir = write_node(dir.path(), 1, &node_xml(1, 0, "n", &body));
        // 与哈希同名的目录（非普通文件）作为 blob 候选，应被安全校验拒绝。
        fs::create_dir(node_dir.join(&hash)).unwrap();
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(matches!(err, MultifileError::UnsafeBlob { .. }), "{err}");
    }

    #[test]
    fn multifile_read_propagates_invalid_base64_without_fallback() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "1");
        // 合法 XML 结构，但内联 base64 是垃圾内容：属于语义投影错误，
        // 必须直接上抛 InvalidBase64，不能被 header-only PARSING ERROR 兜底掩盖。
        let body = "<encoded_png char_offset=\"0\">!!!not-base64!!!</encoded_png>";
        write_node(dir.path(), 1, &node_xml(1, 0, "n", body));
        let err = load_multifile(dir.path()).unwrap_err();
        match err {
            MultifileError::NodeXmlParse {
                source: CtdError::InvalidBase64 { .. },
                ..
            } => {}
            other => panic!("expected InvalidBase64 wrapped in NodeXmlParse, got {other}"),
        }
    }

    #[test]
    fn multifile_read_propagates_anchor_offset_overflow_without_fallback() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "1");
        // 合法 XML，但锚点 offset 超出纯文本长度：语义错误直接上抛。
        let body = "<encoded_png char_offset=\"9999\"/>";
        write_node(dir.path(), 1, &node_xml(1, 0, "n", body));
        let err = load_multifile(dir.path()).unwrap_err();
        match err {
            MultifileError::NodeXmlParse {
                source: CtdError::InvalidAnchorOffset { .. },
                ..
            } => {}
            other => panic!("expected InvalidAnchorOffset wrapped in NodeXmlParse, got {other}"),
        }
    }

    #[test]
    fn parse_i64_opt_is_strict_decimal() {
        assert_eq!(parse_i64_opt("5"), Some(5));
        assert_eq!(parse_i64_opt("+5"), Some(5));
        assert_eq!(parse_i64_opt(" 7 "), Some(7));
        assert_eq!(parse_i64_opt("-3"), Some(-3));
        assert_eq!(parse_i64_opt(&i64::MAX.to_string()), Some(i64::MAX));
        assert_eq!(parse_i64_opt(&i64::MIN.to_string()), Some(i64::MIN));
        // 尾随非数字、小数、空串、纯符号、超范围均拒绝，不做截断或 clamp。
        assert_eq!(parse_i64_opt("12a"), None);
        assert_eq!(parse_i64_opt("12.0"), None);
        assert_eq!(parse_i64_opt(""), None);
        assert_eq!(parse_i64_opt("-"), None);
        assert_eq!(parse_i64_opt("12 3"), None);
        assert_eq!(parse_i64_opt("99999999999999999999999999"), None);
        assert_eq!(parse_i64_opt("-99999999999999999999999999"), None);
    }

    #[test]
    fn multifile_read_rejects_token_with_trailing_digits() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "12a");
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(
            matches!(err, MultifileError::InvalidCsvToken { .. }),
            "{err}"
        );
    }

    #[test]
    fn multifile_read_rejects_out_of_range_token() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "99999999999999999999999999");
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(
            matches!(err, MultifileError::InvalidCsvToken { .. }),
            "{err}"
        );
    }

    #[test]
    fn multifile_read_rejects_cross_directory_duplicate_id() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "1,2");
        write_node(
            dir.path(),
            1,
            &node_xml(1, 0, "a", "<rich_text>a</rich_text>"),
        );
        write_node(
            dir.path(),
            2,
            &node_xml(2, 0, "b", "<rich_text>b</rich_text>"),
        );
        // 节点 2 的子索引再次引用 id 1，构成跨目录重复。
        fs::write(dir.path().join("2").join(SUBNODES_LST), "1").unwrap();
        write_node(
            &dir.path().join("2"),
            1,
            &node_xml(1, 0, "c", "<rich_text>c</rich_text>"),
        );
        let err = load_multifile(dir.path()).unwrap_err();
        assert!(
            matches!(err, MultifileError::DuplicateNodeId { id: 1, .. }),
            "{err}"
        );
    }

    #[test]
    fn multifile_read_bookmarks_are_deduped_and_filtered() {
        let dir = tempfile::tempdir().unwrap();
        write_subnodes(dir.path(), "1,2");
        write_node(
            dir.path(),
            1,
            &node_xml(1, 0, "a", "<rich_text>a</rich_text>"),
        );
        write_node(
            dir.path(),
            2,
            &node_xml(2, 0, "b", "<rich_text>b</rich_text>"),
        );
        fs::write(dir.path().join(BOOKMARKS_LST), "1, 1, 0, -5, 2").unwrap();
        let loaded = load_multifile(dir.path()).unwrap();
        assert_eq!(
            loaded.document.bookmarks,
            vec![
                Bookmark::new(NodeId::new(1), 1),
                Bookmark::new(NodeId::new(2), 2),
            ]
        );
    }
}
