//! KeepNote notebook importer (spec §6.6).
//!
//! Only `page.html` files are imported; the node name is the parent directory
//! stem. Paths carrying `__TRASH__` or `__NOTEBOOK__` are skipped with a warning.

use std::path::Path;

use crate::common::{RawNode, Syntax, read_utf8, traverse_dir, unwrap_dir_wrapper};
use crate::error::{ImportError, ImportWarning};
use crate::html::parse_html;

/// Import a KeepNote notebook directory.
pub fn import_keepnote_dir(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<RawNode>, ImportError> {
    let nodes = traverse_dir(path, keepnote_file_node, warnings)?;
    Ok(unwrap_dir_wrapper(nodes))
}

fn keepnote_file_node(path: &Path, warnings: &mut Vec<ImportWarning>) -> Option<RawNode> {
    if path.file_name().and_then(|n| n.to_str()) != Some("page.html") {
        return None;
    }
    let excluded = path.components().any(|comp| {
        let seg = comp.as_os_str().to_string_lossy();
        seg.contains("__TRASH__")
            || seg.contains("__NOTEBOOK__")
            || seg.eq_ignore_ascii_case("trash")
    });
    if excluded {
        warnings.push(ImportWarning::new(
            "path_excluded",
            format!("KeepNote entry '{path:?}' matches the trash/notebook exclusion"),
        ));
        return None;
    }
    let text = match read_utf8(path) {
        Ok(text) => text,
        Err(err) => {
            warnings.push(ImportWarning::new(
                "unreadable_note",
                format!("KeepNote page '{path:?}' could not be read: {err}"),
            ));
            return None;
        }
    };
    let name = path
        .parent()
        .and_then(|p| p.file_stem())
        .and_then(|s| s.to_str())
        .unwrap_or("KeepNote")
        .to_owned();
    let content = parse_html(&text, warnings);
    Some(RawNode::new(name, Syntax::Rich).with_content(content))
}
