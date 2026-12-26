//! Anchor object and rich-text slot serialization for the `.ctd` writer.
//!
//! This module is private to `ct-storage`; the public writer surface lives in
//! [`super::write`]. Rules are frozen by `docs/rust/spec/ctd-write.md` §4/§6.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use ct_core::{
    AnchoredObject, Block, CodeBox, EmbeddedFile, ImageAnchor, ImageLatex, ImagePng, NodeContent,
    PLAIN_TEXT_SYNTAX, Table,
};
use ct_format::render_node_markup;

use super::write::{CtdWriteError, check_control_char, escape_attr, escape_text};

/// Regex-free LaTeX special filename marker (`CtImageLatex::LatexSpecialFilename`).
pub(crate) const LATEX_SPECIAL_FILENAME: &str = "__ct_special.tex";

/// Render the node's `<rich_text>` slot sequence, stripping the declaration and
/// `<node>` wrapper that [`render_node_markup`] adds.
pub(crate) fn render_slots(content: &NodeContent) -> String {
    let markup = render_node_markup(content);
    let after_decl = markup
        .split_once('\n')
        .map(|(_, rest)| rest)
        .unwrap_or(&markup);
    let inner = after_decl.strip_prefix("<node>").unwrap_or(after_decl);
    inner.strip_suffix("</node>").unwrap_or(inner).to_owned()
}

/// Pre-flight validation for one node's content (ctd-write.md §7.1 steps 3–6).
pub(crate) fn validate_content(content: &NodeContent, node_id: i64) -> Result<(), CtdWriteError> {
    let text_len = content.char_len();

    for block in &content.blocks {
        scan_block(node_id, block)?;
    }

    for anchor in &content.anchors {
        if !anchor.is_persisted() {
            return Err(CtdWriteError::Unsupported(
                "transient link anchor must not be persisted".to_owned(),
            ));
        }
        let offset = anchor.char_offset();
        if offset > text_len {
            return Err(CtdWriteError::InvalidAnchorOffset {
                node_id,
                offset,
                text_len,
            });
        }
        match anchor {
            AnchoredObject::CodeBox(box_) => {
                check_control_char(node_id, &box_.text)?;
                check_control_char(node_id, &box_.syntax)?;
            }
            AnchoredObject::TableHeavy(table) | AnchoredObject::TableLight(table) => {
                validate_table_snippet(node_id, offset, table)?;
                check_control_char(node_id, &table.text)?;
            }
            AnchoredObject::ImagePng(image) => {
                check_control_char(node_id, &image.link)?;
            }
            AnchoredObject::ImageAnchor(anchor) => {
                check_control_char(node_id, &anchor.anchor_name)?;
            }
            AnchoredObject::ImageLatex(latex) => {
                check_control_char(node_id, &latex.latex)?;
            }
            AnchoredObject::ImageEmbFile(file) => {
                check_control_char(node_id, &file.file_name)?;
            }
            AnchoredObject::Link(_) => unreachable!("persistence checked above"),
        }
    }
    Ok(())
}

fn scan_block(node_id: i64, block: &Block) -> Result<(), CtdWriteError> {
    for span in &block.spans {
        check_control_char(node_id, &span.text)?;
        if let Some(link) = &span.style.link {
            check_control_char(node_id, link)?;
        }
        if let Some(foreground) = &span.style.foreground {
            check_control_char(node_id, foreground)?;
        }
        if let Some(background) = &span.style.background {
            check_control_char(node_id, background)?;
        }
    }
    Ok(())
}

/// Validate a retained `<table>` snippet has at least one `<row>` and `<cell>`.
fn validate_table_snippet(node_id: i64, offset: usize, table: &Table) -> Result<(), CtdWriteError> {
    if table.text.trim().is_empty() {
        return Err(CtdWriteError::InvalidTable {
            node_id,
            offset,
            reason: "table snippet is empty".to_owned(),
        });
    }
    if !table.text.contains("<row") {
        return Err(CtdWriteError::InvalidTable {
            node_id,
            offset,
            reason: "table has no <row>".to_owned(),
        });
    }
    if !table.text.contains("<cell") {
        return Err(CtdWriteError::InvalidTable {
            node_id,
            offset,
            reason: "table row has no <cell>".to_owned(),
        });
    }
    Ok(())
}

/// Persist all anchored objects of one node, after the rich-text slots.
///
/// The inverse offset transform is `raw = normalized_offset + k`, where `k` is
/// the 0-based index among persisted anchors in model order (ctd-write.md
/// §4.3).
pub(crate) fn render_anchors(
    out: &mut String,
    content: &NodeContent,
    depth: usize,
) -> Result<(), CtdWriteError> {
    let indent = "  ".repeat(depth);
    for (k, anchor) in content.anchors.iter().enumerate() {
        if !anchor.is_persisted() {
            return Err(CtdWriteError::Unsupported(
                "transient link anchor must not be persisted".to_owned(),
            ));
        }
        let raw_offset = anchor.char_offset() + k;

        match anchor {
            AnchoredObject::CodeBox(box_) => render_codebox(out, &indent, box_, raw_offset),
            AnchoredObject::TableHeavy(table) => {
                render_table(out, &indent, table, raw_offset, false)
            }
            AnchoredObject::TableLight(table) => {
                render_table(out, &indent, table, raw_offset, true)
            }
            AnchoredObject::ImagePng(image) => render_png(out, &indent, image, raw_offset),
            AnchoredObject::ImageAnchor(anchor) => render_anchor(out, &indent, anchor, raw_offset),
            AnchoredObject::ImageLatex(latex) => render_latex(out, &indent, latex, raw_offset),
            AnchoredObject::ImageEmbFile(file) => render_embfile(out, &indent, file, raw_offset),
            AnchoredObject::Link(_) => unreachable!("persistence checked above"),
        }
    }
    Ok(())
}

fn render_codebox(out: &mut String, indent: &str, box_: &CodeBox, raw_offset: usize) {
    let syntax = if box_.syntax.is_empty() {
        PLAIN_TEXT_SYNTAX
    } else {
        box_.syntax.as_str()
    };
    out.push_str(&format!(
        "{indent}<codebox char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         frame_width=\"{width}\" frame_height=\"{height}\" width_in_pixels=\"{width_px}\" \
         syntax_highlighting=\"{syntax}\" highlight_brackets=\"{brackets}\" \
         show_line_numbers=\"{linenum}\">{text}</codebox>\n",
        justification = box_.justification.as_str(),
        width = box_.width,
        height = box_.height,
        width_px = bool_flag(box_.width_in_pixels),
        syntax = escape_attr(syntax),
        brackets = bool_flag(box_.highlight_brackets),
        linenum = bool_flag(box_.show_line_numbers),
        text = escape_text(&box_.text),
    ));
}

fn render_table(out: &mut String, indent: &str, table: &Table, raw_offset: usize, is_light: bool) {
    let col_widths = extract_col_widths(&table.text);
    let light_attr = if is_light { " is_light=\"1\"" } else { "" };
    out.push_str(&format!(
        "{indent}<table char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         col_min=\"{col_min}\" col_max=\"{col_max}\" col_widths=\"{col_widths}\"{light_attr}>{inner}</table>\n",
        justification = table.justification.as_str(),
        col_min = table.col_min,
        col_max = table.col_max,
        col_widths = escape_attr(&col_widths),
        inner = table_inner(&table.text),
    ));
}

fn render_png(out: &mut String, indent: &str, image: &ImagePng, raw_offset: usize) {
    let blob = BASE64_STANDARD.encode(&image.png);
    out.push_str(&format!(
        "{indent}<encoded_png char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         link=\"{link}\">{blob}</encoded_png>\n",
        justification = image.justification.as_str(),
        link = escape_attr(&image.link),
    ));
}

fn render_anchor(out: &mut String, indent: &str, anchor: &ImageAnchor, raw_offset: usize) {
    let state = match anchor.state {
        ct_core::AnchorExpandedState::Collapsed => " state=\"coll\"",
        _ => "",
    };
    out.push_str(&format!(
        "{indent}<encoded_png char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         anchor=\"{anchor_name}\"{state}/>\n",
        justification = anchor.justification.as_str(),
        anchor_name = escape_attr(&anchor.anchor_name),
    ));
}

fn render_latex(out: &mut String, indent: &str, latex: &ImageLatex, raw_offset: usize) {
    out.push_str(&format!(
        "{indent}<encoded_png char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         filename=\"{filename}\">{source}</encoded_png>\n",
        justification = latex.justification.as_str(),
        filename = escape_attr(LATEX_SPECIAL_FILENAME),
        source = escape_text(&latex.latex),
    ));
}

fn render_embfile(out: &mut String, indent: &str, file: &EmbeddedFile, raw_offset: usize) {
    let blob = BASE64_STANDARD.encode(&file.blob);
    out.push_str(&format!(
        "{indent}<encoded_png char_offset=\"{raw_offset}\" justification=\"{justification}\" \
         filename=\"{name}\" time=\"{time}\">{blob}</encoded_png>\n",
        justification = file.justification.as_str(),
        name = escape_attr(&file.file_name),
        time = file.time,
    ));
}

/// Extract the `col_widths` CSV from the retained snippet's original open tag.
fn extract_col_widths(snippet: &str) -> String {
    let head = snippet
        .find('>')
        .map(|end| &snippet[..end])
        .unwrap_or(snippet);
    let needle = "col_widths=\"";
    let Some(start) = head.find(needle) else {
        return String::new();
    };
    let start = start + needle.len();
    let end = head[start..]
        .find('"')
        .map(|offset| start + offset)
        .unwrap_or(head.len());
    head[start..end].to_owned()
}

/// Verbatim inner content of the retained `<table>` snippet (between its open
/// tag and closing `</table>`).
fn table_inner(snippet: &str) -> &str {
    let open_end = snippet.find('>').map(|index| index + 1).unwrap_or(0);
    let close_start = snippet.rfind("</table>").unwrap_or(snippet.len());
    &snippet[open_end..close_start]
}

fn bool_flag(value: bool) -> &'static str {
    if value { "1" } else { "0" }
}
