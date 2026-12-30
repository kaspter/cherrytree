//! Style mapping from [`ct_core`] attributes to gpui-rich inline/block styles.
//!
//! The gpui-rich model types are plain Rust structs (no runtime dependency on
//! the GPUI view layer), so the parsers here are still headless-unit-testable.
//! Spec: `docs/rust/spec/readonly-render.md` §3.

use std::sync::Arc;

use ct_core::{FontFamily, Justification, NodeData, SpanStyle, TextScale};
use ct_format::LinkTarget as CoreLinkTarget;
use gpui_rich::model::style::{
    BaselineShift, BlockStyle, FontWeight, InlineStyle, LinkTarget as RichLinkTarget, RgbaColor,
    StyleId, TextAlign, UnderlineKind,
};

/// Body font size in pt used when the node/style does not override it.
const BASE_FONT_PT: f32 = 11.0;
/// Small text scale factor relative to the base font size.
const SMALL_SCALE: f32 = 0.83;
/// Horizontal indent applied per indent level (pt). Upstream uses a 50 device
/// px margin; the pt equivalent is tunable and recorded in KD-RO-09.
const INDENT_PT_PER_LEVEL: f32 = 12.0;

/// Parse a raw upstream color string to an RGBA color.
///
/// Accepts `#rgb`, `#rrggbb`, `#rrggbbaa`, `#rrrrggggbbbb` and
/// `#rrrrggggbbbbaaaa`; 12/16-digit forms truncate each channel to its high
/// byte. Invalid input returns `None` without panicking (spec §3.2).
#[must_use]
pub fn parse_color(raw: &str) -> Option<RgbaColor> {
    let hex = raw.trim().strip_prefix('#')?;
    if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel =
        |start: usize, end: usize| -> Option<u8> { u8::from_str_radix(&hex[start..end], 16).ok() };
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            Some(RgbaColor::rgb(r, g, b))
        }
        6 => Some(RgbaColor::rgb(
            channel(0, 2)?,
            channel(2, 4)?,
            channel(4, 6)?,
        )),
        8 => Some(RgbaColor::rgba(
            channel(0, 2)?,
            channel(2, 4)?,
            channel(4, 6)?,
            channel(6, 8)?,
        )),
        12 => Some(RgbaColor::rgb(
            channel(0, 2)?,
            channel(4, 6)?,
            channel(8, 10)?,
        )),
        16 => Some(RgbaColor::rgba(
            channel(0, 2)?,
            channel(4, 6)?,
            channel(8, 10)?,
            channel(12, 14)?,
        )),
        _ => None,
    }
}

/// Node-level base inline style, applied to every span unless the span overrides.
///
/// Plain-text nodes project an empty base so their text keeps the theme default.
#[must_use]
pub fn base_inline(data: &NodeData) -> InlineStyle {
    if !data.is_rich_text() {
        return InlineStyle::default();
    }
    let fg = data.foreground_rgb24.map(|rgb| {
        let v = rgb.value();
        (
            ((v >> 16) & 0xff) as u8,
            ((v >> 8) & 0xff) as u8,
            (v & 0xff) as u8,
        )
    });
    base_from_base(&super::model::BaseStyle {
        bold: data.is_bold,
        italic: data.is_italic,
        underline: data.is_underline,
        strikethrough: data.is_strikethrough,
        foreground: fg,
    })
}

/// Project the render model's base style onto the gpui-rich inline style.
#[must_use]
pub fn base_from_base(base: &super::model::BaseStyle) -> InlineStyle {
    let mut style = InlineStyle::default();
    if base.bold {
        style.weight = Some(FontWeight::BOLD);
    }
    if base.italic {
        style.italic = Some(true);
    }
    if base.underline {
        style.underline = Some(UnderlineKind::Solid);
    }
    if base.strikethrough {
        style.strikethrough = Some(true);
    }
    if let Some((r, g, b)) = base.foreground {
        style.color = Some(RgbaColor::rgb(r, g, b));
    }
    style
}

/// Map one span's style onto the node base style.
#[must_use]
pub fn map_span(base: &InlineStyle, span: &SpanStyle) -> InlineStyle {
    let mut out = base.clone();

    if span.weight.is_some() {
        out.weight = Some(FontWeight::BOLD);
    }
    if span.italic {
        out.italic = Some(true);
    }
    if span.underline {
        out.underline = Some(UnderlineKind::Solid);
    }
    if span.strikethrough {
        out.strikethrough = Some(true);
    }

    match span.scale {
        Some(TextScale::Small) => out.font_size_pt = Some(BASE_FONT_PT * SMALL_SCALE),
        Some(TextScale::Sup) => out.baseline_shift = Some(BaselineShift::Superscript),
        Some(TextScale::Sub) => out.baseline_shift = Some(BaselineShift::Subscript),
        // h1..h6 are expressed at block level; see [`block_style`].
        Some(
            TextScale::H1
            | TextScale::H2
            | TextScale::H3
            | TextScale::H4
            | TextScale::H5
            | TextScale::H6,
        ) => {}
        None => {}
    }

    if let Some(FontFamily::Monospace) = span.family {
        out.font_family = Some(Arc::from("monospace"));
    }
    if let Some(color) = span.foreground.as_deref().and_then(parse_color) {
        out.color = Some(color);
    }
    if let Some(color) = span.background.as_deref().and_then(parse_color) {
        out.background = Some(color);
    }

    if let Some(raw) = &span.link {
        let target = CoreLinkTarget::parse(raw);
        if out.color.is_none() {
            out.color = link_color(&target);
        }
        out.link = Some(RichLinkTarget {
            href: target.to_raw(),
            title: None,
        });
    }

    out
}

/// Inline style carrying an object's optional raw link target.
///
/// Images can wrap themselves in a link; the raw target is preserved and the
/// matching four-type color is applied when the target is recognized.
#[must_use]
pub fn object_link_style(raw: &str) -> InlineStyle {
    let mut out = InlineStyle::default();
    if raw.trim().is_empty() {
        return out;
    }
    let target = CoreLinkTarget::parse(raw);
    out.color = link_color(&target);
    out.link = Some(RichLinkTarget {
        href: target.to_raw(),
        title: None,
    });
    out
}

/// Monospace inline style for code-block contents and degraded LaTeX placeholders.
///
/// The code-block named style already supplies the code background/frame; this
/// inline style keeps the body text in a monospace family and marks it as
/// inline code so theme rules apply consistently.
#[must_use]
pub fn monospace_inline() -> InlineStyle {
    let mut style = InlineStyle::default();
    style.font_family = Some(Arc::from("monospace"));
    style.inline_code = Some(true);
    style
}

/// Header-row background for heavy tables (theme-neutral light gray).
///
/// Upstream `CtTableHeavy` emphasizes the first row; light tables render without
/// a header row, so this background is only applied to heavy-table header cells.
#[must_use]
pub fn table_header_background() -> RgbaColor {
    RgbaColor::rgb(0xec, 0xef, 0xf2)
}

/// Upstream four-type link colors, 48-bit constants truncated to 24-bit.
///
/// `Webs #00008989ffff`, `Node #071c838e071c`, `File #8b8b69691414`,
/// `Fold #7f7f7f7f7f7f7f` (spec §6.2). Unknown targets keep the theme link color.
#[must_use]
pub fn link_color(target: &CoreLinkTarget) -> Option<RgbaColor> {
    match target {
        CoreLinkTarget::Webs { .. } => Some(RgbaColor::rgb(0x00, 0x89, 0xff)),
        CoreLinkTarget::Node { .. } => Some(RgbaColor::rgb(0x07, 0x83, 0x1c)),
        CoreLinkTarget::File { .. } => Some(RgbaColor::rgb(0x8b, 0x69, 0x14)),
        CoreLinkTarget::Fold { .. } => Some(RgbaColor::rgb(0x7f, 0x7f, 0x7f)),
        CoreLinkTarget::Unknown(_) => None,
    }
}

/// Heading level (1..=6) carried by the block, or `None` when it is a plain paragraph.
#[must_use]
pub fn heading_level(spans: &[ct_core::TextSpan]) -> Option<u8> {
    spans
        .iter()
        .filter_map(|span| match span.style.scale {
            Some(TextScale::H1) => Some(1),
            Some(TextScale::H2) => Some(2),
            Some(TextScale::H3) => Some(3),
            Some(TextScale::H4) => Some(4),
            Some(TextScale::H5) => Some(5),
            Some(TextScale::H6) => Some(6),
            _ => None,
        })
        .min()
}

/// Maximum indent level carried by any span in the block.
fn max_indent(spans: &[ct_core::TextSpan]) -> u32 {
    spans
        .iter()
        .filter_map(|span| span.style.indent)
        .max()
        .unwrap_or(0)
}

/// Map a render block to its gpui-rich block style.
#[must_use]
pub fn block_style(
    justification: Option<Justification>,
    spans: &[ct_core::TextSpan],
) -> BlockStyle {
    let mut style = BlockStyle::default();
    style.align = match justification.unwrap_or_default() {
        Justification::Left => TextAlign::Left,
        Justification::Center => TextAlign::Center,
        Justification::Right => TextAlign::Right,
        Justification::Fill => TextAlign::Justify,
    };
    if let Some(level) = heading_level(spans) {
        style.named_style = Some(StyleId::heading(level));
    }
    let indent = max_indent(spans);
    if indent > 0 {
        style.indent_start_pt = indent as f32 * INDENT_PT_PER_LEVEL;
    }
    style
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::SpanStyle;

    #[test]
    fn parses_24bit_and_48bit_colors() {
        assert_eq!(
            parse_color("#ff0000"),
            Some(RgbaColor::rgb(0xff, 0x00, 0x00))
        );
        // 48-bit: each channel takes its high byte.
        assert_eq!(
            parse_color("#00008989ffff"),
            Some(RgbaColor::rgb(0x00, 0x89, 0xff))
        );
        assert_eq!(parse_color("#f00"), Some(RgbaColor::rgb(0xff, 0x00, 0x00)));
    }

    #[test]
    fn invalid_colors_are_none() {
        assert_eq!(parse_color(""), None);
        assert_eq!(parse_color("red"), None);
        assert_eq!(parse_color("#12"), None);
        assert_eq!(parse_color("#zz0000"), None);
        assert_eq!(parse_color("#12345"), None);
    }

    #[test]
    fn plain_text_node_has_empty_base() {
        let mut data = NodeData::new("n");
        data.syntax = ct_core::PLAIN_TEXT_SYNTAX.to_string();
        let base = base_inline(&data);
        assert!(base.weight.is_none());
        assert!(base.color.is_none());
    }

    #[test]
    fn rich_node_base_carries_flags() {
        let mut data = NodeData::new("n");
        data.syntax = ct_core::RICH_TEXT_SYNTAX.to_string();
        data.is_bold = true;
        data.is_italic = true;
        let base = base_inline(&data);
        assert_eq!(base.weight, Some(FontWeight::BOLD));
        assert_eq!(base.italic, Some(true));
    }

    #[test]
    fn span_overrides_base_and_link_color_applies() {
        let base = InlineStyle::default();
        let mut span = SpanStyle::plain();
        span.italic = true;
        span.link = Some("webs https://example.com".to_string());
        let mapped = map_span(&base, &span);
        assert_eq!(mapped.italic, Some(true));
        assert_eq!(mapped.color, Some(RgbaColor::rgb(0x00, 0x89, 0xff)));
        let rich_link = mapped.link.expect("link mapped");
        assert_eq!(rich_link.href, "webs https://example.com");
    }

    #[test]
    fn object_link_style_maps_and_ignores_empty() {
        let empty = object_link_style("  ");
        assert!(empty.link.is_none());
        assert!(empty.color.is_none());
        let linked = object_link_style("webs http://www.ansa.it");
        assert_eq!(linked.color, Some(RgbaColor::rgb(0x00, 0x89, 0xff)));
        assert_eq!(
            linked.link.expect("image link mapped").href,
            "webs http://www.ansa.it"
        );
    }

    #[test]
    fn heading_level_picks_minimum() {
        let h3 = SpanStyle {
            scale: Some(TextScale::H3),
            ..SpanStyle::default()
        };
        let h1 = SpanStyle {
            scale: Some(TextScale::H1),
            ..SpanStyle::default()
        };
        let spans = vec![
            ct_core::TextSpan::new("a", h3),
            ct_core::TextSpan::new("b", h1),
        ];
        assert_eq!(heading_level(&spans), Some(1));
    }
}
