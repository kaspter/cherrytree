//! Node content: text blocks, styled character spans, and anchored objects.

use crate::anchor::Justification;
use crate::anchor::{AnchoredObject, EmbeddedFile, ImageAnchor, ImageLatex, ImagePng};

/// Node-level rich-text font weight token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    /// Bold/heavy weight (upstream `weight="heavy"`).
    Heavy,
}

/// Node-level rich-text size/scale token (`scale` attribute).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextScale {
    /// Heading level 1.
    H1,
    /// Heading level 2.
    H2,
    /// Heading level 3.
    H3,
    /// Heading level 4.
    H4,
    /// Heading level 5.
    H5,
    /// Heading level 6.
    H6,
    /// Small text.
    Small,
    /// Superscript.
    Sup,
    /// Subscript.
    Sub,
}

impl TextScale {
    /// Storage token (`h1`..`h6`, `small`, `sup`, `sub`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::H1 => "h1",
            Self::H2 => "h2",
            Self::H3 => "h3",
            Self::H4 => "h4",
            Self::H5 => "h5",
            Self::H6 => "h6",
            Self::Small => "small",
            Self::Sup => "sup",
            Self::Sub => "sub",
        }
    }

    /// Parse a storage token.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "h1" => Some(Self::H1),
            "h2" => Some(Self::H2),
            "h3" => Some(Self::H3),
            "h4" => Some(Self::H4),
            "h5" => Some(Self::H5),
            "h6" => Some(Self::H6),
            "small" => Some(Self::Small),
            "sup" => Some(Self::Sup),
            "sub" => Some(Self::Sub),
            _ => None,
        }
    }
}

/// Rich-text font family token (`family` attribute).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontFamily {
    /// Monospace family (upstream `family="monospace"`).
    Monospace,
}

impl FontFamily {
    /// Storage token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Monospace => "monospace",
        }
    }

    /// Parse a storage token.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "monospace" => Some(Self::Monospace),
            _ => None,
        }
    }
}

/// Character-level styling inside a [`TextSpan`].
///
/// Each flag corresponds to one upstream `TAG_PROPERTIES` attribute. Colors and
/// links are kept as raw attribute values so storage round-trips never lose
/// 12-hex-digit colors or base64-encoded link targets; normalization is owned
/// by `ct-format` (T1.4). Paragraph justification lives on [`Block`], not here.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpanStyle {
    /// `weight="heavy"`.
    pub weight: Option<Weight>,
    /// `style="italic"`.
    pub italic: bool,
    /// `underline="single"`.
    pub underline: bool,
    /// `strikethrough="true"`.
    pub strikethrough: bool,
    /// `scale="h1".."h6"|"small"|"sup"|"sub"`.
    pub scale: Option<TextScale>,
    /// `indent="1"|"2"|...`.
    pub indent: Option<u32>,
    /// `family="monospace"`.
    pub family: Option<FontFamily>,
    /// Raw `foreground` attribute (e.g. `#ffff00000000` or `#rrggbb`).
    pub foreground: Option<String>,
    /// Raw `background` attribute.
    pub background: Option<String>,
    /// `invisible="true"`.
    pub invisible: bool,
    /// Raw `link` attribute (`webs ...`, `node 4`, `fold <base64>`, `file <base64>`).
    pub link: Option<String>,
}

impl SpanStyle {
    /// Create the unstyled default span style.
    pub fn plain() -> Self {
        Self::default()
    }

    /// Whether no style attribute is set.
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// A contiguous run of text sharing one [`SpanStyle`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSpan {
    /// Text belonging to this span, in UTF-8.
    pub text: String,
    /// Style applying to every character of `text`.
    pub style: SpanStyle,
}

impl TextSpan {
    /// Create a span with explicit text and style.
    pub fn new(text: impl Into<String>, style: SpanStyle) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }

    /// Create an unstyled span.
    pub fn plain(text: impl Into<String>) -> Self {
        Self::new(text, SpanStyle::default())
    }
}

/// A paragraph/line-level block of styled text spans.
///
/// Anchored objects are not embedded inside blocks; they are stored in
/// [`NodeContent::anchors`] and address positions in the concatenated text of
/// all blocks' spans (Unicode scalar indices).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Block {
    /// Paragraph justification (`left`/`center`/`right`/`fill`); `None` means
    /// upstream default (`left`).
    pub justification: Option<Justification>,
    /// Ordered character spans of this block.
    pub spans: Vec<TextSpan>,
}

impl Block {
    /// Create a block from justification and spans.
    pub fn new(justification: Option<Justification>, spans: Vec<TextSpan>) -> Self {
        Self {
            justification,
            spans,
        }
    }

    /// Concatenate the text of all spans in this block.
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for span in &self.spans {
            out.push_str(&span.text);
        }
        out
    }
}

/// Full content of one node: blocks of styled spans plus anchored objects.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NodeContent {
    /// Ordered blocks of character spans.
    pub blocks: Vec<Block>,
    /// Anchored objects attached to this node, ordered by `char_offset`
    /// (stable order for objects sharing an offset).
    pub anchors: Vec<AnchoredObject>,
}

impl NodeContent {
    /// Create empty node content.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create content from explicit blocks and anchors.
    pub fn from_parts(blocks: Vec<Block>, anchors: Vec<AnchoredObject>) -> Self {
        Self { blocks, anchors }
    }

    /// Create content from plain text as one unstyled span.
    ///
    /// Empty text yields no blocks.
    pub fn from_plain_text(text: impl Into<String>) -> Self {
        let text = text.into();
        if text.is_empty() {
            return Self::default();
        }
        Self {
            blocks: vec![Block::new(None, vec![TextSpan::plain(text)])],
            anchors: Vec::new(),
        }
    }

    /// Concatenate all span text in block/span order.
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for block in &self.blocks {
            for span in &block.spans {
                out.push_str(&span.text);
            }
        }
        out
    }

    /// Length of the node's text in Unicode scalar values.
    pub fn char_len(&self) -> usize {
        self.plain_text().chars().count()
    }

    /// Whether this node contains any code box.
    pub fn has_codebox(&self) -> bool {
        self.anchors
            .iter()
            .any(|a| matches!(a, AnchoredObject::CodeBox(_)))
    }

    /// Whether this node contains any table (heavy or light).
    pub fn has_table(&self) -> bool {
        self.anchors.iter().any(|a| {
            matches!(
                a,
                AnchoredObject::TableHeavy(_) | AnchoredObject::TableLight(_)
            )
        })
    }

    /// Whether this node contains any persisted image/anchor/latex/embedded file.
    pub fn has_image(&self) -> bool {
        self.anchors.iter().any(|a| {
            matches!(
                a,
                AnchoredObject::ImagePng(ImagePng { .. })
                    | AnchoredObject::ImageAnchor(ImageAnchor { .. })
                    | AnchoredObject::ImageLatex(ImageLatex { .. })
                    | AnchoredObject::ImageEmbFile(EmbeddedFile { .. })
            )
        })
    }

    /// Iterate anchors at exactly `offset`, preserving their stored order.
    pub fn anchors_at(&self, offset: usize) -> impl Iterator<Item = &AnchoredObject> {
        self.anchors
            .iter()
            .filter(move |a| a.char_offset() == offset)
    }
}

#[cfg(test)]
mod tests {
    use super::{Block, FontFamily, NodeContent, SpanStyle, TextScale, TextSpan, Weight};
    use crate::anchor::{
        AnchorExpandedState, AnchoredObject, CodeBox, ImageAnchor, ImageLatex, ImagePng,
        Justification, LinkObject, Table,
    };

    #[test]
    fn plain_text_content_roundtrip_and_char_len() {
        let content = NodeContent::from_plain_text("hi йцу");
        assert_eq!(content.blocks.len(), 1);
        assert_eq!(content.plain_text(), "hi йцу");
        assert_eq!(content.char_len(), 6);
        assert!(content.anchors.is_empty());
        assert!(!content.has_codebox());
        assert!(!content.has_table());
        assert!(!content.has_image());

        let empty = NodeContent::from_plain_text("");
        assert!(empty.blocks.is_empty());
        assert_eq!(empty.plain_text(), "");
        assert_eq!(empty.char_len(), 0);
    }

    #[test]
    fn blocks_and_spans_concatenate_in_order() {
        let mut bold = SpanStyle::plain();
        bold.weight = Some(Weight::Heavy);
        bold.foreground = Some("#ffff00000000".to_owned());
        bold.link = Some("node 4".to_owned());

        let mut heading = SpanStyle::plain();
        heading.scale = Some(TextScale::H1);
        heading.indent = Some(2);
        heading.family = Some(FontFamily::Monospace);
        heading.italic = true;
        heading.underline = true;
        heading.strikethrough = true;
        heading.background = Some("#e6e6e6e6fafa".to_owned());
        heading.invisible = true;

        let content = NodeContent::from_parts(
            vec![
                Block::new(
                    Some(Justification::Center),
                    vec![
                        TextSpan::new("ab", bold.clone()),
                        TextSpan::new("cd", heading.clone()),
                    ],
                ),
                Block::new(Some(Justification::Fill), vec![TextSpan::plain("\nef")]),
            ],
            Vec::new(),
        );
        assert_eq!(content.plain_text(), "abcd\nef");
        assert_eq!(content.char_len(), 7);
        assert_eq!(content.blocks[0].plain_text(), "abcd");
        assert_eq!(content.blocks[1].plain_text(), "\nef");
        assert!(!bold.is_plain());
        assert!(!heading.is_plain());
        assert_eq!(
            TextScale::parse(heading.scale.unwrap().as_str()),
            Some(TextScale::H1)
        );
        assert_eq!(
            FontFamily::parse(heading.family.unwrap().as_str()),
            Some(FontFamily::Monospace)
        );
    }

    #[test]
    fn scale_tokens_cover_all_values() {
        for scale in [
            TextScale::H1,
            TextScale::H2,
            TextScale::H3,
            TextScale::H4,
            TextScale::H5,
            TextScale::H6,
            TextScale::Small,
            TextScale::Sup,
            TextScale::Sub,
        ] {
            assert_eq!(TextScale::parse(scale.as_str()), Some(scale));
        }
        assert_eq!(TextScale::parse("h7"), None);
        assert_eq!(TextScale::parse(""), None);
    }

    #[test]
    fn span_style_plain_default() {
        assert!(SpanStyle::plain().is_plain());
        assert_eq!(SpanStyle::default(), SpanStyle::plain());
        assert_eq!(TextSpan::plain("x").text, "x");
        assert!(TextSpan::plain("x").style.is_plain());
    }

    #[test]
    fn anchor_flags_and_anchor_lookup() {
        let content = NodeContent::from_parts(
            vec![Block::new(
                None,
                vec![TextSpan::plain("anchored widgets:\n\ncodebox:\nbody")],
            )],
            vec![
                AnchoredObject::CodeBox(CodeBox {
                    char_offset: 28,
                    justification: Justification::Left,
                    text: "box".to_owned(),
                    syntax: "plain-text".to_owned(),
                    width: 100,
                    height: 50,
                    width_in_pixels: true,
                    highlight_brackets: false,
                    show_line_numbers: false,
                }),
                AnchoredObject::ImageAnchor(ImageAnchor {
                    char_offset: 28,
                    justification: Justification::Left,
                    anchor_name: "hdr".to_owned(),
                    state: AnchorExpandedState::Collapsed,
                }),
                AnchoredObject::Link(LinkObject {
                    char_offset: 28,
                    justification: Justification::Left,
                    target: "node 4".to_owned(),
                }),
                AnchoredObject::TableHeavy(Table {
                    char_offset: 4,
                    justification: Justification::Left,
                    text: "<table/>".to_owned(),
                    col_min: 40,
                    col_max: 105,
                }),
                AnchoredObject::ImagePng(ImagePng {
                    char_offset: 1,
                    justification: Justification::Left,
                    png: vec![1, 2, 3],
                    link: String::new(),
                }),
                AnchoredObject::ImageLatex(ImageLatex {
                    char_offset: 2,
                    justification: Justification::Left,
                    latex: "x".to_owned(),
                }),
            ],
        );

        assert!(content.has_codebox());
        assert!(content.has_table());
        assert!(content.has_image());
        assert_eq!(content.anchors_at(28).count(), 3);
        assert_eq!(content.anchors_at(999).count(), 0);

        let only_link = NodeContent::from_parts(
            Vec::new(),
            vec![AnchoredObject::Link(LinkObject {
                char_offset: 0,
                justification: Justification::Left,
                target: "webs http://x".to_owned(),
            })],
        );
        assert!(!only_link.has_codebox());
        assert!(!only_link.has_table());
        assert!(!only_link.has_image());
    }
}
