//! Node rich-text markup ↔ `ct-core` content conversion.
//!
//! The accepted input is a single node's storage markup: a full `node.txt`
//! document (`<?xml …?><node>…</node>`), a bare `<node>` element, a
//! `<root><slot>…</slot></root>` wrapper, or a plain `<rich_text>…</rich_text>`
//! fragment. Non-text slots (`codebox`, `table`, `encoded_png`, …) are skipped
//! together with their whole subtree, so rich text nested inside them is never
//! collected.

use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use ct_core::{
    Block, FontFamily, Justification, NodeContent, SpanStyle, TextScale, TextSpan, Weight,
};

use crate::error::FormatError;

/// Element names whose whole subtree is ignored: anchored widgets and any
/// nested `<node>` (the outermost wrapper node is exempted when it is the
/// document root).
const SKIP_NAMES: &[&str] = &[
    "codebox",
    "table",
    "encoded_png",
    "row",
    "cell",
    "grid",
    "image",
    "node",
];

/// Stack frame for the minimal element walk.
enum Frame {
    /// Document wrapper (`node`, `root`, `slot`): descendants are collected.
    Wrapper,
    /// Inside a `<rich_text>` slot.
    RichText,
    /// Inside an ignored non-text subtree.
    Skip,
}

/// Accumulator for one `<rich_text>` slot while its events stream in.
struct SlotAccum {
    style: SpanStyle,
    justification: Option<Justification>,
    text: String,
}

/// Parse a node's rich-text markup into normalized [`NodeContent`].
///
/// All `<rich_text>` slots in document order are projected into blocks/spans;
/// the returned `anchors` list is always empty (anchored objects are owned by
/// the storage layer). Malformed XML returns [`FormatError::Xml`] instead of
/// panicking.
pub fn parse_node_markup(xml: &str) -> Result<NodeContent, FormatError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut frames: Vec<Frame> = Vec::new();
    // Depth inside an ignored non-text subtree (0 means "collect text").
    let mut skip_depth: u32 = 0;
    let mut root_wrapper_seen = false;
    let mut accum: Option<SlotAccum> = None;

    let mut blocks: Vec<Block> = Vec::new();
    let mut spans: Vec<TextSpan> = Vec::new();
    let mut justification: Option<Justification> = None;

    loop {
        let before = reader.buffer_position();
        let event = reader
            .read_event()
            .map_err(|err| FormatError::Xml(format!("at byte {before}: {err}")))?;
        match event {
            Event::Start(start) => {
                let name = element_name(&start)?;
                let frame = if name == "rich_text" && skip_depth == 0 {
                    let attrs = parse_attributes(&start)?;
                    accum = Some(SlotAccum {
                        style: parse_span_style(&attrs),
                        justification: attr_value(&attrs, "justification")
                            .and_then(Justification::parse),
                        text: String::new(),
                    });
                    Frame::RichText
                } else if skip_depth == 0 && name == "node" && !root_wrapper_seen {
                    root_wrapper_seen = true;
                    Frame::Wrapper
                } else if skip_depth == 0 && !SKIP_NAMES.contains(&name.as_str()) {
                    Frame::Wrapper
                } else {
                    skip_depth += 1;
                    Frame::Skip
                };
                frames.push(frame);
            }
            Event::Empty(start) => {
                let _ = element_name(&start)?;
                // Self-closing element carries no text; an empty slot is skipped.
            }
            Event::End(end) => {
                let name = end.name().into_inner().to_owned();
                let popped = frames
                    .pop()
                    .ok_or_else(|| FormatError::Xml(format!("unexpected closing tag </{name}>")))?;
                if matches!(popped, Frame::Skip) && skip_depth > 0 {
                    skip_depth -= 1;
                }
                if matches!(popped, Frame::RichText)
                    && let Some(slot) = accum.take()
                {
                    commit_slot(&slot, &mut blocks, &mut spans, &mut justification);
                }
            }
            Event::Text(text) => {
                push_text(&mut accum, skip_depth, text.xml10_content().as_ref());
            }
            Event::CData(data) => {
                push_text(&mut accum, skip_depth, data.xml10_content().as_ref());
            }
            Event::GeneralRef(reference) => {
                let resolved = reference.resolve_char_ref().map_err(|err| {
                    FormatError::Xml(format!("invalid character reference: {err}"))
                })?;
                let ch = match resolved {
                    Some(ch) => ch,
                    None => named_entity(reference.as_ref()).ok_or_else(|| {
                        FormatError::Xml("unsupported entity reference".to_owned())
                    })?,
                };
                push_text(&mut accum, skip_depth, &ch.to_string());
            }
            Event::Decl(_) | Event::Comment(_) | Event::PI(_) | Event::DocType(_) => {}
            Event::Eof => break,
        }
    }

    if !frames.is_empty() {
        return Err(FormatError::Xml(format!(
            "unclosed element(s) at end of document: {} frame(s)",
            frames.len()
        )));
    }
    finish_block(&mut blocks, &mut spans, &mut justification);

    for block in &mut blocks {
        merge_adjacent_spans(block);
    }

    Ok(NodeContent {
        blocks,
        anchors: Vec::new(),
    })
}

/// Serialize normalized [`NodeContent`] back into canonical single-node markup.
///
/// Output starts with the XML declaration and `<node>` wrapper; empty content
/// renders as `<node></node>`. Attributes are emitted in [`crate::TAG_PROPERTIES`]
/// order, omitting every default value.
pub fn render_node_markup(content: &NodeContent) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<node>");
    for block in &content.blocks {
        for span in &block.spans {
            out.push_str(&render_slot(&span.style, block.justification, &span.text));
        }
    }
    out.push_str("</node>");
    out
}

fn element_name(start: &BytesStart<'_>) -> Result<String, FormatError> {
    Ok(start.name().into_inner().to_owned())
}

fn parse_attributes(start: &BytesStart<'_>) -> Result<Vec<(String, String)>, FormatError> {
    let mut attrs = Vec::new();
    for attribute in start.attributes() {
        let attribute =
            attribute.map_err(|err| FormatError::Xml(format!("malformed attribute: {err}")))?;
        let name = attribute.key.into_inner().to_owned();
        let value = attribute
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|err| FormatError::Xml(format!("malformed attribute '{name}': {err}")))?
            .into_owned();
        attrs.push((name, value));
    }
    Ok(attrs)
}

fn attr_value<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

fn named_entity(reference: &str) -> Option<char> {
    match reference {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    }
}

fn push_text(accum: &mut Option<SlotAccum>, skip_depth: u32, text: &str) {
    if skip_depth == 0
        && let Some(slot) = accum.as_mut()
    {
        slot.text.push_str(text);
    }
}

/// Whether an attribute value is truthy (`true`/`1`, case-insensitive).
fn is_true(value: &str) -> bool {
    value.eq_ignore_ascii_case("true") || value == "1"
}

/// `invisible` additionally accepts heading tokens `h1`..`h6` (collapsed
/// header anchors); other scale tokens are not accepted.
fn is_invisible(value: &str) -> bool {
    is_true(value) || matches!(value, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// Parse `indent`: an optional leading `+`, then a non-negative decimal
/// `u32`; negative, overflowing or non-numeric values yield `None`.
fn parse_indent(raw: &str) -> Option<u32> {
    let digits = raw.strip_prefix('+').unwrap_or(raw);
    let value: i64 = digits.parse().ok()?;
    u32::try_from(value).ok()
}

fn parse_span_style(attrs: &[(String, String)]) -> SpanStyle {
    let weight = attr_value(attrs, "weight")
        .filter(|v| *v == "heavy")
        .map(|_| Weight::Heavy);
    let italic = attr_value(attrs, "style") == Some("italic");
    let underline = attr_value(attrs, "underline") == Some("single");
    let strikethrough = attr_value(attrs, "strikethrough").is_some_and(is_true);
    let scale = attr_value(attrs, "scale").and_then(TextScale::parse);
    let indent = attr_value(attrs, "indent").and_then(parse_indent);
    let family = attr_value(attrs, "family").and_then(FontFamily::parse);
    let foreground = attr_value(attrs, "foreground")
        .filter(|v| !v.is_empty())
        .map(str::to_owned);
    let background = attr_value(attrs, "background")
        .filter(|v| !v.is_empty())
        .map(str::to_owned);
    let invisible = attr_value(attrs, "invisible").is_some_and(is_invisible);
    let link = attr_value(attrs, "link")
        .filter(|v| !v.is_empty())
        .map(str::to_owned);
    SpanStyle {
        weight,
        italic,
        underline,
        strikethrough,
        scale,
        indent,
        family,
        foreground,
        background,
        invisible,
        link,
    }
}

fn commit_slot(
    slot: &SlotAccum,
    blocks: &mut Vec<Block>,
    spans: &mut Vec<TextSpan>,
    justification: &mut Option<Justification>,
) {
    if slot.text.is_empty() {
        return;
    }
    for segment in slot.text.split_inclusive('\n') {
        if justification.is_none() {
            *justification = slot.justification;
        }
        spans.push(TextSpan::new(segment, slot.style.clone()));
        if segment.ends_with('\n') {
            finish_block(blocks, spans, justification);
        }
    }
}

fn finish_block(
    blocks: &mut Vec<Block>,
    spans: &mut Vec<TextSpan>,
    justification: &mut Option<Justification>,
) {
    if spans.is_empty() {
        *justification = None;
        return;
    }
    blocks.push(Block::new(justification.take(), std::mem::take(spans)));
}

/// Merge adjacent spans inside one block whose [`SpanStyle`] compares equal;
/// cross-block boundaries are preserved.
fn merge_adjacent_spans(block: &mut Block) {
    let mut merged: Vec<TextSpan> = Vec::new();
    for span in block.spans.drain(..) {
        if let Some(prev) = merged.last_mut()
            && prev.style == span.style
        {
            prev.text.push_str(&span.text);
            continue;
        }
        merged.push(span);
    }
    block.spans = merged;
}

fn render_slot(style: &SpanStyle, justification: Option<Justification>, text: &str) -> String {
    // Emit in TAG_PROPERTIES order; keep the list as (property, raw value).
    let mut attrs: Vec<(&str, String)> = Vec::new();
    if style.weight.is_some() {
        attrs.push(("weight", "heavy".to_owned()));
    }
    if let Some(foreground) = &style.foreground {
        attrs.push(("foreground", foreground.clone()));
    }
    if let Some(background) = &style.background {
        attrs.push(("background", background.clone()));
    }
    if style.italic {
        attrs.push(("style", "italic".to_owned()));
    }
    if style.underline {
        attrs.push(("underline", "single".to_owned()));
    }
    if style.strikethrough {
        attrs.push(("strikethrough", "true".to_owned()));
    }
    if let Some(scale) = style.scale {
        attrs.push(("scale", scale.as_str().to_owned()));
    }
    if style.invisible {
        attrs.push(("invisible", "true".to_owned()));
    }
    if let Some(family) = style.family {
        attrs.push(("family", family.as_str().to_owned()));
    }
    if let Some(justification) = justification {
        attrs.push(("justification", justification.as_str().to_owned()));
    }
    if let Some(link) = &style.link {
        attrs.push(("link", link.clone()));
    }
    if let Some(indent) = style.indent {
        attrs.push(("indent", indent.to_string()));
    }

    let mut out = String::from("<rich_text");
    for (key, value) in attrs {
        out.push_str(&format!(" {key}=\"{}\"", escape_attribute(&value)));
    }
    out.push('>');
    out.push_str(&escape_text(text));
    out.push_str("</rich_text>");
    out
}

/// Escape element text: `& < >`.
fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out
}

/// Escape an attribute value: `& < > "` plus `\n \r \t` as numeric references.
fn escape_attribute(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' => out.push_str("&#9;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{FontFamily, Justification, TextScale, Weight};

    fn parse(xml: &str) -> NodeContent {
        parse_node_markup(xml).expect("markup parses")
    }

    #[test]
    fn parses_plain_text_and_empty_content() {
        let content = parse("<node><rich_text>ciao plain\nйцукенгшщз</rich_text></node>");
        assert_eq!(content.plain_text(), "ciao plain\nйцукенгшщз");
        assert_eq!(content.blocks.len(), 2);
        assert!(content.anchors.is_empty());

        let empty = parse("<node></node>");
        assert!(empty.blocks.is_empty());
        assert_eq!(empty.plain_text(), "");
        assert_eq!(
            render_node_markup(&empty),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<node></node>"
        );
    }

    #[test]
    fn parses_each_property_into_its_field() {
        let xml = concat!(
            "<node><rich_text weight=\"heavy\" foreground=\"#ffff00000000\" ",
            "background=\"#e6e6e6e6fafa\" style=\"italic\" underline=\"single\" ",
            "strikethrough=\"true\" scale=\"h1\" invisible=\"true\" family=\"monospace\" ",
            "justification=\"center\" link=\"node 5 йцу\" indent=\"2\">x</rich_text></node>"
        );
        let content = parse(xml);
        let span = &content.blocks[0].spans[0];
        assert_eq!(span.style.weight, Some(Weight::Heavy));
        assert_eq!(span.style.foreground.as_deref(), Some("#ffff00000000"));
        assert_eq!(span.style.background.as_deref(), Some("#e6e6e6e6fafa"));
        assert!(span.style.italic);
        assert!(span.style.underline);
        assert!(span.style.strikethrough);
        assert_eq!(span.style.scale, Some(TextScale::H1));
        assert!(span.style.invisible);
        assert_eq!(span.style.family, Some(FontFamily::Monospace));
        assert_eq!(content.blocks[0].justification, Some(Justification::Center));
        assert_eq!(span.style.link.as_deref(), Some("node 5 йцу"));
        assert_eq!(span.style.indent, Some(2));
    }

    #[test]
    fn unknown_property_and_value_are_tolerated() {
        let xml = concat!(
            "<node><rich_text unknown_prop=\"1\" weight=\"light\" style=\"bold\" ",
            "underline=\"double\" scale=\"h7\" family=\"serif\" justification=\"justify\" ",
            "indent=\"abc\" foreground=\"\">y</rich_text></node>"
        );
        let content = parse(xml);
        let span = &content.blocks[0].spans[0];
        assert!(span.style.weight.is_none());
        assert!(!span.style.italic);
        assert!(!span.style.underline);
        assert!(span.style.scale.is_none());
        assert!(span.style.family.is_none());
        assert_eq!(content.blocks[0].justification, None);
        assert!(span.style.indent.is_none());
        assert!(span.style.foreground.is_none());
    }

    #[test]
    fn indent_boundaries() {
        let cases = [
            ("+2", Some(2u32)),
            ("2", Some(2)),
            ("0", Some(0)),
            ("-1", None),
            ("abc", None),
            ("", None),
        ];
        for (raw, expected) in cases {
            assert_eq!(parse_indent(raw), expected, "indent={raw}");
        }
        // Overflow beyond u32 yields None.
        assert_eq!(parse_indent("99999999999999999999"), None);

        let content = parse(
            "<node><rich_text indent=\"+2\">a</rich_text><rich_text indent=\"-1\">b</rich_text></node>",
        );
        assert_eq!(content.blocks[0].spans[0].style.indent, Some(2));
        assert_eq!(content.blocks[0].spans[1].style.indent, None);
    }

    #[test]
    fn strikethrough_and_invisible_truthy_values() {
        for truthy in ["true", "1", "TRUE", "True"] {
            let content = parse(&format!(
                "<node><rich_text strikethrough=\"{truthy}\">a</rich_text></node>"
            ));
            assert!(
                content.blocks[0].spans[0].style.strikethrough,
                "strikethrough={truthy}"
            );
        }
        for falsy in ["0", "false", "yes", ""] {
            let content = parse(&format!(
                "<node><rich_text strikethrough=\"{falsy}\">a</rich_text></node>"
            ));
            assert!(
                !content.blocks[0].spans[0].style.strikethrough,
                "strikethrough={falsy}"
            );
        }
        for heading in ["true", "1", "h1", "h6"] {
            let content = parse(&format!(
                "<node><rich_text invisible=\"{heading}\">a</rich_text></node>"
            ));
            assert!(
                content.blocks[0].spans[0].style.invisible,
                "invisible={heading}"
            );
        }
        for non_heading in ["small", "sup", "sub", "h7", "2", "false"] {
            let content = parse(&format!(
                "<node><rich_text invisible=\"{non_heading}\">a</rich_text></node>"
            ));
            assert!(
                !content.blocks[0].spans[0].style.invisible,
                "invisible={non_heading}"
            );
        }
    }

    #[test]
    fn justification_first_explicit_value_wins_per_block_and_resets_across_blocks() {
        let xml = concat!(
            "<node><rich_text justification=\"right\">a</rich_text>",
            "<rich_text justification=\"center\">b\n</rich_text>",
            "<rich_text>c</rich_text>",
            "<rich_text justification=\"fill\">d\n</rich_text>",
            "<rich_text>e</rich_text></node>"
        );
        let content = parse(xml);
        assert_eq!(content.blocks.len(), 3);
        // Block 0: first explicit right; later center slot does not override.
        assert_eq!(content.blocks[0].justification, Some(Justification::Right));
        // Block 1: fresh open block; its first explicit value is fill.
        assert_eq!(content.blocks[1].justification, Some(Justification::Fill));
        // Block 2: fresh open block, no explicit justification -> None.
        assert_eq!(content.blocks[2].justification, None);
    }

    #[test]
    fn inclusive_newline_splits_blocks_and_empty_slots_are_skipped() {
        let xml = concat!(
            "<node><rich_text>first\n</rich_text>",
            "<rich_text></rich_text>",
            "<rich_text>\n</rich_text>",
            "<rich_text>last</rich_text></node>"
        );
        let content = parse(xml);
        assert_eq!(content.plain_text(), "first\n\nlast");
        assert_eq!(content.blocks.len(), 3);
        assert_eq!(content.blocks[0].plain_text(), "first\n");
        assert_eq!(content.blocks[1].plain_text(), "\n");
        assert_eq!(content.blocks[2].plain_text(), "last");
    }

    #[test]
    fn adjacent_equal_style_spans_are_merged_within_block() {
        let xml = concat!(
            "<node><rich_text weight=\"heavy\">ab</rich_text>",
            "<rich_text weight=\"heavy\">cd</rich_text>",
            "<rich_text>ef</rich_text>",
            "<rich_text weight=\"heavy\">gh</rich_text></node>"
        );
        let content = parse(xml);
        let block = &content.blocks[0];
        assert_eq!(block.spans.len(), 3);
        assert_eq!(block.spans[0].text, "abcd");
        assert!(block.spans[0].style.weight.is_some());
        assert_eq!(block.spans[1].text, "ef");
        assert!(block.spans[1].style.weight.is_none());
        assert_eq!(block.spans[2].text, "gh");
    }

    #[test]
    fn entities_cdata_comments_and_wrappers_are_handled() {
        let xml = concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<root><slot>",
            "<!-- a comment -->",
            "<rich_text><![CDATA[x < y]]> &amp; &#x41;</rich_text>",
            "</slot></root>"
        );
        let content = parse(xml);
        assert_eq!(content.plain_text(), "x < y & A");
    }

    #[test]
    fn non_rich_text_subtrees_are_skipped_even_with_inner_rich_text() {
        let xml = concat!(
            "<node><rich_text>visible</rich_text>",
            "<codebox><rich_text>hidden</rich_text></codebox>",
            "<table><row><cell><rich_text>hidden2</rich_text></cell></row></table>",
            "<encoded_png><rich_text>hidden3</rich_text></encoded_png>",
            "<rich_text>visible2</rich_text></node>"
        );
        let content = parse(xml);
        assert_eq!(content.plain_text(), "visiblevisible2");
    }

    #[test]
    fn malformed_xml_errors_instead_of_panicking() {
        let cases = [
            "<node><rich_text>unclosed",
            "<node><rich_text>a</rich_text></bogus>",
            "<node><rich_text>&bogus;</rich_text></node>",
        ];
        for xml in cases {
            assert!(parse_node_markup(xml).is_err(), "expected error: {xml}");
        }
    }

    #[test]
    fn render_emits_attributes_in_property_order_and_escapes() {
        let style = SpanStyle {
            weight: Some(Weight::Heavy),
            foreground: Some("#ffff00000000".to_owned()),
            link: Some("node 5 a\"b".to_owned()),
            ..Default::default()
        };
        let content = NodeContent::from_parts(
            vec![Block::new(
                Some(Justification::Left),
                vec![TextSpan::new("a < b & \"c\"", style)],
            )],
            Vec::new(),
        );
        let rendered = render_node_markup(&content);
        assert_eq!(
            rendered,
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<node>",
                "<rich_text weight=\"heavy\" foreground=\"#ffff00000000\" justification=\"left\" ",
                "link=\"node 5 a&quot;b\">a &lt; b &amp; \"c\"</rich_text>",
                "</node>"
            )
        );
    }

    #[test]
    fn render_parse_round_trip_on_hand_samples() {
        let samples = [
            "<node><rich_text>plain</rich_text></node>",
            "<node><rich_text justification=\"fill\">ciao rich</rich_text><rich_text>\n</rich_text></node>",
            "<node><rich_text weight=\"heavy\">ab</rich_text><rich_text>cd</rich_text></node>",
            "<node><rich_text scale=\"sup\">super</rich_text><rich_text indent=\"2\" scale=\"sub\">sub</rich_text></node>",
        ];
        for sample in samples {
            let parsed = parse(sample);
            let rendered = render_node_markup(&parsed);
            let reparsed = parse(&rendered);
            assert_eq!(reparsed, parsed, "round trip failed for {sample}");
            assert_eq!(render_node_markup(&reparsed), rendered);
        }
    }
}
