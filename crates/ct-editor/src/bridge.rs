//! Editor bridge: two-way mapping between [`ct_core::NodeContent`] and a gpui-rich
//! [`Document`](gpui_rich::model::block::Document).
//!
//! Spec: `docs/rust/spec/editor-bridge.md` v1.0. The bridge is a pure-function
//! layer: no GPUI view, no process, no network, no file access. gpui-rich types
//! never leak back into `ct-core` or `ct-format`.
//!
//! * [`core_to_rich`] projects a core node's content into a gpui-rich snapshot.
//! * [`rich_to_core`] reconstructs a [`NodeContent`] from a gpui-rich document.

#[path = "bridge_forward.rs"]
pub mod forward;
#[path = "bridge_reverse.rs"]
pub mod reverse;

use ct_core::{Justification, NodeContent};
use gpui_rich::model::block::Document as RichDocument;
use gpui_rich::model::style::TextAlign;

/// Body font size in pt, shared with the T4.3 render pipeline.
pub(crate) const BASE_FONT_PT: f32 = 11.0;
/// Small text scale factor relative to the base font size.
pub(crate) const SMALL_SCALE: f32 = 0.83;
/// Horizontal indent applied per indent level (pt), shared with the render layer.
pub(crate) const INDENT_PT_PER_LEVEL: f32 = 12.0;
/// Tolerance when an absolute pt size is approximated back to `TextScale::Small`.
const SMALL_PT_TOLERANCE: f32 = 0.5;

/// Block kind carrying a full LaTeX source block (spec §3.3).
pub(crate) const KIND_LATEX: &str = "ct:latex";
/// Block kind carrying an encoded embedded-file block (spec §3.3).
pub(crate) const KIND_EMB_FILE: &str = "ct:embfile";

/// Normalize an upstream code-box syntax tag to the gpui-rich optional
/// language tag. Empty / plain-text / custom-colors carry no language
/// (spec §2.3, CodeBox row); everything else is preserved verbatim.
#[must_use]
pub(crate) fn normalize_codebox_language(syntax: &str) -> Option<String> {
    match syntax {
        "" | "plain-text" | "custom-colors" => None,
        other => Some(other.to_owned()),
    }
}

/// SmartChip label prefix encoding a header anchor (spec §3.1).
const ANCHOR_PREFIX: &str = "ct:anchor|";
/// Embedded-file block text prefix (spec §3.2).
const EMBFILE_PREFIX: &str = "ct:embfile|";

/// Map upstream justification to the gpui-rich paragraph alignment.
#[must_use]
pub(crate) fn align_of(justification: Justification) -> TextAlign {
    match justification {
        Justification::Left => TextAlign::Left,
        Justification::Center => TextAlign::Center,
        Justification::Right => TextAlign::Right,
        Justification::Fill => TextAlign::Justify,
    }
}

/// Map gpui-rich paragraph alignment back to upstream justification.
#[must_use]
pub(crate) fn justification_of(align: TextAlign) -> Justification {
    match align {
        TextAlign::Left => Justification::Left,
        TextAlign::Center => Justification::Center,
        TextAlign::Right => Justification::Right,
        TextAlign::Justify => Justification::Fill,
    }
}

/// Round-trip reconstruction for the header anchor expansion state token.
#[must_use]
pub(crate) fn anchor_state_token(state: ct_core::AnchorExpandedState) -> &'static str {
    match state {
        ct_core::AnchorExpandedState::None => "none",
        ct_core::AnchorExpandedState::Expanded => "exp",
        ct_core::AnchorExpandedState::Collapsed => "col",
    }
}

/// Parse a state token produced by [`anchor_state_token`].
#[must_use]
pub(crate) fn parse_anchor_state(token: &str) -> Option<ct_core::AnchorExpandedState> {
    match token {
        "none" => Some(ct_core::AnchorExpandedState::None),
        "exp" => Some(ct_core::AnchorExpandedState::Expanded),
        "col" => Some(ct_core::AnchorExpandedState::Collapsed),
        _ => None,
    }
}

/// Encode an anchor chip label (spec §3.1).
#[must_use]
pub(crate) fn encode_anchor_label(state: ct_core::AnchorExpandedState, name: &str) -> String {
    format!("{ANCHOR_PREFIX}{}|{name}", anchor_state_token(state))
}

/// Decode an anchor chip label produced by [`encode_anchor_label`].
#[must_use]
pub(crate) fn decode_anchor_label(label: &str) -> Option<(ct_core::AnchorExpandedState, String)> {
    let body = label.strip_prefix(ANCHOR_PREFIX)?;
    let (token, name) = body.split_once('|')?;
    Some((parse_anchor_state(token)?, name.to_owned()))
}

/// Encode an embedded-file block text (spec §3.2).
#[must_use]
pub(crate) fn encode_emb_file(time: i64, file_name: &str, blob: &[u8]) -> String {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD as BASE64;
    let encoded = BASE64.encode(blob);
    format!("{EMBFILE_PREFIX}{time}|{file_name}\n{encoded}")
}

/// Decode an embedded-file block text produced by [`encode_emb_file`].
#[must_use]
pub(crate) fn decode_emb_file(text: &str) -> Option<(i64, String, Vec<u8>)> {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD as BASE64;
    let (header, body) = text.split_once('\n')?;
    let body = body
        .chars()
        .filter(|ch| !ch.is_ascii_whitespace())
        .collect::<String>();
    let after_prefix = header.strip_prefix(EMBFILE_PREFIX)?;
    // The first `|` separates the timestamp; every later `|` belongs to the
    // file name (names may themselves contain `|`).
    let (time, file_name) = after_prefix.split_once('|')?;
    let time = time.parse::<i64>().ok()?;
    let blob = BASE64.decode(body.as_bytes()).ok()?;
    Some((time, file_name.to_owned(), blob))
}

/// Project a core node's content into a gpui-rich document snapshot.
#[must_use]
pub fn core_to_rich(content: &NodeContent) -> RichDocument {
    forward::core_to_rich(content)
}

/// Reconstruct core node content from a gpui-rich document snapshot.
#[must_use]
pub fn rich_to_core(document: &RichDocument) -> NodeContent {
    reverse::rich_to_core(document)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{
        AnchorExpandedState, AnchoredObject, Block, CodeBox, EmbeddedFile, FontFamily, ImageAnchor,
        ImageLatex, ImagePng, Justification, NodeContent, SpanStyle, Table, TextSpan,
    };

    fn span(text: &str, style: SpanStyle) -> TextSpan {
        TextSpan::new(text, style)
    }

    fn block(justification: Option<Justification>, spans: Vec<TextSpan>) -> Block {
        Block::new(justification, spans)
    }

    fn one_block(spans: Vec<TextSpan>) -> NodeContent {
        NodeContent::from_parts(vec![block(None, spans)], Vec::new())
    }

    #[test]
    fn plain_text_roundtrips_unchanged() {
        let src = one_block(vec![
            span("привет ", SpanStyle::plain()),
            span("мир", SpanStyle::plain()),
        ]);
        let back = rich_to_core(&core_to_rich(&src));
        assert_eq!(back.plain_text(), src.plain_text());
        assert_eq!(back.blocks.len(), 1);
    }

    #[test]
    fn inline_style_roundtrips() {
        let mut style = SpanStyle::plain();
        style.weight = Some(ct_core::Weight::Heavy);
        style.italic = true;
        style.underline = true;
        style.strikethrough = true;
        style.family = Some(FontFamily::Monospace);
        style.foreground = Some("#ff0000".to_owned());
        style.background = Some("#00ff00".to_owned());
        style.link = Some("webs https://example.com".to_owned());
        let src = one_block(vec![span("styled", style)]);

        let back = rich_to_core(&core_to_rich(&src));
        let restored = &back.blocks[0].spans[0].style;
        assert_eq!(restored.weight, Some(ct_core::Weight::Heavy));
        assert!(restored.italic);
        assert!(restored.underline);
        assert!(restored.strikethrough);
        assert_eq!(restored.family, Some(FontFamily::Monospace));
        assert_eq!(restored.foreground.as_deref(), Some("#ff0000"));
        assert_eq!(restored.background.as_deref(), Some("#00ff00"));
        assert_eq!(restored.link.as_deref(), Some("webs https://example.com"));
    }

    #[test]
    fn heading_indent_and_justify_roundtrip() {
        let mut h = SpanStyle::plain();
        h.scale = Some(ct_core::TextScale::H3);
        h.indent = Some(2);
        let src = NodeContent::from_parts(
            vec![block(Some(Justification::Center), vec![span("title", h)])],
            Vec::new(),
        );
        let back = rich_to_core(&core_to_rich(&src));
        let restored = &back.blocks[0].spans[0].style;
        assert_eq!(restored.scale, Some(ct_core::TextScale::H3));
        assert_eq!(restored.indent, Some(2));
        assert_eq!(back.blocks[0].justification, Some(Justification::Center));
    }

    #[test]
    fn super_sub_roundtrip() {
        let mut sup = SpanStyle::plain();
        sup.scale = Some(ct_core::TextScale::Sup);
        let mut sub = SpanStyle::plain();
        sub.scale = Some(ct_core::TextScale::Sub);
        let src = one_block(vec![span("a", sup), span("b", sub)]);
        let back = rich_to_core(&core_to_rich(&src));
        assert_eq!(
            back.blocks[0].spans[0].style.scale,
            Some(ct_core::TextScale::Sup)
        );
        assert_eq!(
            back.blocks[0].spans[1].style.scale,
            Some(ct_core::TextScale::Sub)
        );
    }

    #[test]
    fn codebox_roundtrips_text_syntax() {
        let src = NodeContent::from_parts(
            Vec::new(),
            vec![AnchoredObject::CodeBox(CodeBox {
                char_offset: 0,
                justification: Justification::Right,
                text: "println!(\"x\");".to_owned(),
                syntax: "rust".to_owned(),
                width: 300,
                height: 120,
                width_in_pixels: true,
                highlight_brackets: true,
                show_line_numbers: false,
            })],
        );
        let back = rich_to_core(&core_to_rich(&src));
        let AnchoredObject::CodeBox(restored) = &back.anchors[0] else {
            panic!("expected codebox");
        };
        assert_eq!(restored.text, "println!(\"x\");");
        assert_eq!(restored.syntax, "rust");
        assert_eq!(restored.justification, Justification::Right);
    }

    #[test]
    fn table_roundtrips_cells_and_light_flag() {
        let snippet = concat!(
            "<table char_offset=\"49\" justification=\"center\" col_min=\"60\" col_max=\"60\" col_widths=\"105,75\">",
            "<row><cell>йцукенгшщз</cell><cell>2</cell></row>",
            "<row><cell>3</cell><cell>4</cell></row>",
            "</table>"
        );
        let src = NodeContent::from_parts(
            Vec::new(),
            vec![AnchoredObject::TableLight(Table {
                char_offset: 0,
                justification: Justification::Left,
                text: snippet.to_owned(),
                col_min: 60,
                col_max: 60,
            })],
        );
        let back = rich_to_core(&core_to_rich(&src));
        let AnchoredObject::TableLight(restored) = &back.anchors[0] else {
            panic!("expected light table");
        };
        let grid = crate::render::table_grid::parse_table(
            &restored.text,
            restored.col_min,
            restored.col_max,
        );
        assert_eq!(
            grid.rows,
            vec![
                vec!["йцукенгшщз".to_owned(), "2".to_owned()],
                vec!["3".to_owned(), "4".to_owned()],
            ]
        );
    }

    #[test]
    fn png_roundtrips_bytes_and_link() {
        let png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A];
        let src = NodeContent::from_parts(
            vec![block(None, vec![span("before", SpanStyle::plain())])],
            vec![AnchoredObject::ImagePng(ImagePng {
                char_offset: 6,
                justification: Justification::Left,
                png: png.clone(),
                link: "node 12 anchor".to_owned(),
            })],
        );
        let back = rich_to_core(&core_to_rich(&src));
        let AnchoredObject::ImagePng(restored) = &back.anchors[0] else {
            panic!("expected png");
        };
        assert_eq!(restored.png, png);
        assert_eq!(restored.link, "node 12 anchor");
    }

    #[test]
    fn anchor_roundtrips_name_and_state() {
        let src = NodeContent::from_parts(
            vec![block(None, vec![span("a", SpanStyle::plain())])],
            vec![AnchoredObject::ImageAnchor(ImageAnchor {
                char_offset: 0,
                justification: Justification::Left,
                anchor_name: "h1-3".to_owned(),
                state: AnchorExpandedState::Collapsed,
            })],
        );
        let back = rich_to_core(&core_to_rich(&src));
        let AnchoredObject::ImageAnchor(restored) = &back.anchors[0] else {
            panic!("expected anchor");
        };
        assert_eq!(restored.anchor_name, "h1-3");
        assert_eq!(restored.state, AnchorExpandedState::Collapsed);
    }

    #[test]
    fn latex_roundtrips_full_source() {
        let src = NodeContent::from_parts(
            Vec::new(),
            vec![AnchoredObject::ImageLatex(ImageLatex {
                char_offset: 0,
                justification: Justification::Center,
                latex: r"\frac{a}{b} + x^2".to_owned(),
            })],
        );
        let back = rich_to_core(&core_to_rich(&src));
        let AnchoredObject::ImageLatex(restored) = &back.anchors[0] else {
            panic!("expected latex");
        };
        assert_eq!(restored.latex, r"\frac{a}{b} + x^2");
        assert_eq!(restored.justification, Justification::Center);
    }

    #[test]
    fn embedded_file_roundtrips_name_blob_time() {
        let blob = b"binary \x00\x01 payload".to_vec();
        let src = NodeContent::from_parts(
            Vec::new(),
            vec![AnchoredObject::ImageEmbFile(EmbeddedFile {
                char_offset: 0,
                justification: Justification::Left,
                file_name: "report.txt".to_owned(),
                blob: blob.clone(),
                time: 1_700_000_000,
            })],
        );
        let back = rich_to_core(&core_to_rich(&src));
        let AnchoredObject::ImageEmbFile(restored) = &back.anchors[0] else {
            panic!("expected embedded file");
        };
        assert_eq!(restored.file_name, "report.txt");
        assert_eq!(restored.blob, blob);
        assert_eq!(restored.time, 1_700_000_000);
    }

    #[test]
    fn empty_content_roundtrips() {
        let src = NodeContent::default();
        let back = rich_to_core(&core_to_rich(&src));
        assert_eq!(back.plain_text(), "");
        assert!(back.anchors.is_empty());
    }
}
