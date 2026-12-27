//! Plain-text rendering of a node's IR content (spec §3, §4).
//!
//! Slots are spliced by anchored-object `char_offset`; styled text is reduced to
//! its characters; links keep only the display text. Tables, code boxes and
//! LaTeX formulas render per the upstream `get_table_plain` / `get_codebox_plain`
//! / `get_latex_plain` rules.

use ct_core::{AnchoredObject, Document, NodeContent, NodeId};
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

/// Upstream `CtConst::HORIZONTAL_RULE_DEFAULT` (33 tildes; config override is
/// out of scope for T3.2, spec §4.4).
const HORIZONTAL_RULE: &str = "~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~";

/// Render one node: optional heading line, body slots and the trailing double
/// newline. Shared nodes keep their own name/id for the title but render the
/// master node's body and anchors (spec §3.5).
pub(crate) fn render_node(doc: &Document, id: NodeId, depth: usize, include_name: bool) -> String {
    let Some(entry) = doc.node(id) else {
        return String::new();
    };
    let master = entry
        .shared_master_id
        .and_then(|master_id| doc.node(master_id))
        .unwrap_or(entry);

    let mut out = String::new();
    if include_name {
        out.push_str(&"#".repeat(depth + 1));
        out.push(' ');
        out.push_str(&entry.data.name);
        out.push('\n');
    }
    out.push_str(&render_content(&master.content));
    out.push_str("\n\n");
    out
}

/// Whether the node has no visible text and no anchored object (upstream
/// `_is_node_empty`).
pub(crate) fn node_is_empty(content: &NodeContent) -> bool {
    content.plain_text().trim().is_empty() && content.anchors.is_empty()
}

/// Concatenate all span text inside one character range.
fn slice_chars(text: &str, start: usize, end: usize) -> String {
    text.chars()
        .skip(start)
        .take(end.saturating_sub(start))
        .collect()
}

/// Render the node body: plain-text slots spliced around anchored objects.
fn render_content(content: &NodeContent) -> String {
    let plain = content.plain_text();
    let total = plain.chars().count();

    let mut anchors: Vec<&AnchoredObject> = content.anchors.iter().collect();
    anchors.sort_by_key(|anchor| anchor.char_offset());

    let mut out = String::new();
    let mut start = 0usize;
    for anchor in anchors {
        let end = anchor.char_offset();
        out.push_str(&slice_chars(&plain, start, end));
        out.push_str(&render_anchor(anchor));
        start = end;
    }
    out.push_str(&slice_chars(&plain, start, total));
    out
}

/// Render a single anchored object; images, anchors and embedded files are
/// silent (spec §4).
fn render_anchor(anchor: &AnchoredObject) -> String {
    match anchor {
        AnchoredObject::CodeBox(box_code) => {
            format!(
                "\n{HORIZONTAL_RULE}\n{}\n{HORIZONTAL_RULE}\n",
                box_code.text
            )
        }
        AnchoredObject::TableHeavy(table) | AnchoredObject::TableLight(table) => {
            format!("\n{}", render_table_matrix(&table.text))
        }
        AnchoredObject::ImageLatex(latex) => {
            format!(
                "\n{HORIZONTAL_RULE}\n{}\n{HORIZONTAL_RULE}\n",
                strip_document_wrapper(&latex.latex)
            )
        }
        AnchoredObject::ImagePng(_)
        | AnchoredObject::ImageAnchor(_)
        | AnchoredObject::ImageEmbFile(_)
        | AnchoredObject::Link(_) => String::new(),
    }
}

/// Parse the raw `<table>` XML snippet into rows of cell strings.
///
/// Cell markup (`<rich_text>` spans, entities) is reduced to its text content;
/// empty cells still occupy one `|` slot.
fn parse_table_matrix(xml: &str) -> Vec<Vec<String>> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_cell = String::new();
    let mut in_cell = false;

    while let Ok(event) = reader.read_event() {
        match event {
            Event::Start(start) => {
                let name = element_name(&start);
                match name.as_str() {
                    "row" => current_row = Vec::new(),
                    "cell" => {
                        in_cell = true;
                        current_cell = String::new();
                    }
                    _ => {}
                }
            }
            Event::Empty(start) => {
                if element_name(&start) == "cell" {
                    current_row.push(String::new());
                }
            }
            Event::End(end) => {
                let name = end.name().into_inner().to_string();
                match name.as_str() {
                    "cell" => {
                        in_cell = false;
                        current_row.push(std::mem::take(&mut current_cell));
                    }
                    "row" => rows.push(std::mem::take(&mut current_row)),
                    _ => {}
                }
            }
            Event::Text(text) if in_cell => {
                current_cell.push_str(text.xml10_content().as_ref());
            }
            Event::CData(data) if in_cell => {
                current_cell.push_str(data.xml10_content().as_ref());
            }
            Event::Eof => break,
            _ => {}
        }
    }
    rows
}

fn element_name(start: &BytesStart<'_>) -> String {
    start.name().into_inner().to_string()
}

/// Render a table: the last stored row is the header and is promoted to the
/// front; each row is `| cell | cell |\n` (spec §4.1).
fn render_table_matrix(xml: &str) -> String {
    let mut rows = parse_table_matrix(xml);
    let Some(header) = rows.pop() else {
        return String::new();
    };
    rows.insert(0, header);

    let mut out = String::new();
    for row in rows {
        out.push('|');
        for cell in row {
            out.push(' ');
            out.push_str(&cell);
            out.push(' ');
            out.push('|');
        }
        out.push('\n');
    }
    out
}

/// Snap a byte position forward to the next UTF-8 scalar boundary.
fn snap_forward(text: &str, mut pos: usize) -> usize {
    let bytes = text.as_bytes();
    while pos < bytes.len() && (bytes[pos] & 0xC0) == 0x80 {
        pos += 1;
    }
    pos
}

/// Snap a byte position backward to the previous UTF-8 scalar boundary.
fn snap_backward(text: &str, mut pos: usize) -> usize {
    let bytes = text.as_bytes();
    while pos > 0 && (bytes[pos] & 0xC0) == 0x80 {
        pos -= 1;
    }
    pos
}

/// Strip the `\begin{document} … \end{document}` wrapper when both markers are
/// present; otherwise keep the LaTeX source verbatim (spec §4.3).
///
/// Upstream `get_latex_plain` advances `begin_doc2 = begin_doc + 17`: the marker
/// itself is 16 chars, so the extra step also drops the newline that follows
/// `\begin{document}`; the char before `\end{document}` (the trailing newline) is
/// excluded by `end_doc - 1`. Byte positions are snapped to scalar boundaries
/// before slicing so multibyte text abutting a marker cannot split a scalar.
fn strip_document_wrapper(latex: &str) -> String {
    const BEGIN: &str = "\\begin{document}";
    const END: &str = "\\end{document}";
    let Some(begin) = latex.find(BEGIN) else {
        return latex.to_owned();
    };
    let Some(end) = latex.rfind(END) else {
        return latex.to_owned();
    };
    if end <= begin {
        return latex.to_owned();
    }
    let body_start = snap_forward(latex, begin + BEGIN.len() + 1);
    let body_end = snap_backward(latex, end - 1);
    if body_end <= body_start {
        return String::new();
    }
    latex[body_start..body_end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{Block, CodeBox, ImageLatex, Justification, Table, TextSpan};

    fn plain(text: &str) -> NodeContent {
        NodeContent::from_plain_text(text)
    }

    #[test]
    fn heading_and_trailing_double_newline() {
        let content = plain("body");
        let mut doc = Document::new();
        let id = doc
            .create_node(NodeId::ROOT, ct_core::NodeData::new("n"), content)
            .expect("node");
        let rendered = render_node(&doc, id, 0, true);
        assert_eq!(rendered, "# n\nbody\n\n");
    }

    #[test]
    fn empty_node_is_heading_plus_double_newline() {
        let mut doc = Document::new();
        let id = doc
            .create_node(
                NodeId::ROOT,
                ct_core::NodeData::new("empty"),
                NodeContent::new(),
            )
            .expect("node");
        let rendered = render_node(&doc, id, 2, true);
        assert_eq!(rendered, "### empty\n\n\n");
    }

    #[test]
    fn shared_node_keeps_title_but_renders_master_body() {
        let mut doc = Document::new();
        let master = doc
            .create_node(
                NodeId::ROOT,
                ct_core::NodeData::new("master"),
                plain("master body"),
            )
            .expect("master");
        let shared = doc
            .create_node(
                NodeId::ROOT,
                ct_core::NodeData::new("alias"),
                plain("shared placeholder"),
            )
            .expect("shared");
        doc.node_mut(shared).expect("entry").shared_master_id = Some(master);

        let rendered = render_node(&doc, shared, 0, true);
        assert_eq!(rendered, "# alias\nmaster body\n\n");
    }

    #[test]
    fn codebox_renders_rule_around_text() {
        let content = NodeContent::from_parts(
            vec![Block::new(None, vec![TextSpan::plain("code:\n")])],
            vec![AnchoredObject::CodeBox(CodeBox {
                char_offset: 6,
                justification: Justification::Left,
                text: "print(1)".to_owned(),
                syntax: "python".to_owned(),
                width: 100,
                height: 50,
                width_in_pixels: true,
                highlight_brackets: false,
                show_line_numbers: false,
            })],
        );
        let rendered = render_content(&content);
        assert_eq!(
            rendered,
            "code:\n\n~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~\nprint(1)\n~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~\n"
        );
    }

    #[test]
    fn table_promotes_last_row_to_header_and_preserves_empty_cells() {
        let xml = concat!(
            "<table>",
            "<row><cell>йцук</cell><cell>2</cell></row>",
            "<row><cell>3</cell><cell></cell></row>",
            "<row><cell>h1</cell><cell>h2</cell></row>",
            "</table>"
        );
        let rendered = render_table_matrix(xml);
        assert_eq!(rendered, "| h1 | h2 |\n| йцук | 2 |\n| 3 |  |\n");
    }

    #[test]
    fn latex_wrapper_is_stripped() {
        let wrapped = "\\documentclass{article}\n\\begin{document}\n$a^2+b^2=c^2$\n\\end{document}";
        assert_eq!(strip_document_wrapper(wrapped), "$a^2+b^2=c^2$");
        let bare = "$a^2+b^2=c^2$";
        assert_eq!(strip_document_wrapper(bare), bare);
    }

    #[test]
    fn latex_wrapper_survives_multibyte_body() {
        let wrapped = "\\begin{document}\n中文字体公式$a^2$\n\\end{document}";
        assert_eq!(strip_document_wrapper(wrapped), "中文字体公式$a^2$");
        // A multibyte scalar right before the end marker must not split a
        // continuation byte when snapping the tail boundary backward.
        let tail_multibyte = "\\begin{document}\n中文\\end{document}";
        let stripped = strip_document_wrapper(tail_multibyte);
        assert!(std::str::from_utf8(stripped.as_bytes()).is_ok());
    }

    #[test]
    fn images_anchors_and_files_are_silent() {
        let content = NodeContent::from_parts(
            vec![Block::new(None, vec![TextSpan::plain("x")])],
            vec![
                AnchoredObject::ImageAnchor(ct_core::ImageAnchor {
                    char_offset: 1,
                    justification: Justification::Left,
                    anchor_name: "h".to_owned(),
                    state: ct_core::AnchorExpandedState::None,
                }),
                AnchoredObject::ImageLatex(ImageLatex {
                    char_offset: 1,
                    justification: Justification::Left,
                    latex: "x".to_owned(),
                }),
            ],
        );
        let rendered = render_content(&content);
        assert!(rendered.contains("x"));
        assert!(!rendered.contains("h"));
        assert!(rendered.contains(HORIZONTAL_RULE));
    }

    #[test]
    fn empty_content_is_not_empty_when_anchors_present() {
        let content = NodeContent::from_parts(
            Vec::new(),
            vec![AnchoredObject::TableHeavy(Table {
                char_offset: 0,
                justification: Justification::Left,
                text: "<table/>".to_owned(),
                col_min: 40,
                col_max: 105,
            })],
        );
        assert!(!node_is_empty(&content));
        assert!(node_is_empty(&NodeContent::new()));
    }
}
