//! Anchored objects embedded in a node at Unicode scalar offsets.

/// Inline or block-wide justification from upstream `justification`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Justification {
    /// Left aligned (default for empty/missing justification).
    #[default]
    Left,
    /// Center aligned.
    Center,
    /// Right aligned.
    Right,
    /// Fill/justify aligned.
    Fill,
}

impl Justification {
    /// Storage token (`left`, `center`, `right`, `fill`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
            Self::Fill => "fill",
        }
    }

    /// Parse a storage token; empty or unknown values return `None`.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "left" => Some(Self::Left),
            "center" => Some(Self::Center),
            "right" => Some(Self::Right),
            "fill" => Some(Self::Fill),
            _ => None,
        }
    }
}

/// The eight widget/anchor kinds of upstream `CtAnchWidgType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnchorKind {
    /// Code box (`codebox` table / XML `<codebox>`).
    CodeBox,
    /// Heavy table (`grid` table without `is_light`, XML `<table>`).
    TableHeavy,
    /// Light table (`grid` table with `is_light="1"`, XML `<table is_light="1">`).
    TableLight,
    /// Embedded PNG image (`image` row with `anchor`/`filename` empty).
    ImagePng,
    /// Header anchor (`image` row with non-empty `anchor`).
    ImageAnchor,
    /// LaTeX formula (`image` row with `filename == "__ct_special.tex"`).
    ImageLatex,
    /// Embedded file (`image` row with non-empty `filename` other than LaTeX).
    ImageEmbFile,
    /// Link classification; links are stored in [`crate::SpanStyle::link`], not in
    /// the `image`/`grid`/`codebox` tables.
    Link,
}

impl AnchorKind {
    /// Stable diagnostic token for the kind.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CodeBox => "codebox",
            Self::TableHeavy => "table_heavy",
            Self::TableLight => "table_light",
            Self::ImagePng => "image_png",
            Self::ImageAnchor => "image_anchor",
            Self::ImageLatex => "image_latex",
            Self::ImageEmbFile => "image_emb_file",
            Self::Link => "link",
        }
    }
}

/// Expansion state of a header anchor (`CtAnchorExpCollState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AnchorExpandedState {
    /// Not a header anchor / state not applicable.
    #[default]
    None,
    /// Header anchor expanded (SQLite: empty `link`).
    Expanded,
    /// Header anchor collapsed (SQLite: `link = "state:coll"`; XML `state="coll"`).
    Collapsed,
}

/// A code box anchored at a character offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBox {
    /// Offset in Unicode scalar values into the node's concatenated text.
    pub char_offset: usize,
    /// Horizontal justification.
    pub justification: Justification,
    /// Code box contents (`codebox.txt` / XML text node).
    pub text: String,
    /// Syntax highlighting language (`codebox.syntax` / XML `syntax_highlighting`).
    pub syntax: String,
    /// Frame width (`codebox.width` / XML `frame_width`).
    pub width: i32,
    /// Frame height (`codebox.height` / XML `frame_height`).
    pub height: i32,
    /// Whether `width` is in pixels (`codebox.is_width_pix` / XML `width_in_pixels`).
    pub width_in_pixels: bool,
    /// Highlight brackets (`codebox.do_highl_bra` / XML `highlight_brackets`).
    pub highlight_brackets: bool,
    /// Show line numbers (`codebox.do_show_linenum` / XML `show_line_numbers`).
    pub show_line_numbers: bool,
}

/// Table payload shared by heavy and light table variants.
///
/// Heavy vs light is carried by the enclosing [`AnchoredObject`] variant, which
/// maps to the absence/presence of `is_light` in the upstream table markup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// Offset in Unicode scalar values into the node's concatenated text.
    pub char_offset: usize,
    /// Horizontal justification.
    pub justification: Justification,
    /// Raw grid payload (`grid.txt`): the complete `<table ...>` XML snippet.
    ///
    /// Keeping the storage markup here preserves exact round-trip/compare
    /// semantics; structured cell accessors belong to a later format task.
    pub text: String,
    /// Minimum column width (`grid.col_min` / XML `col_min`).
    pub col_min: i32,
    /// Maximum/default column width (`grid.col_max` / XML `col_max`).
    pub col_max: i32,
}

/// Embedded PNG image payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagePng {
    /// Offset in Unicode scalar values into the node's concatenated text.
    pub char_offset: usize,
    /// Horizontal justification.
    pub justification: Justification,
    /// Raw PNG bytes (`image.png`).
    pub png: Vec<u8>,
    /// Optional link string (`image.link`, e.g. `webs http://...`).
    pub link: String,
}

/// Header anchor payload (non-visual expand/collapse anchor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAnchor {
    /// Offset in Unicode scalar values into the node's concatenated text.
    pub char_offset: usize,
    /// Horizontal justification.
    pub justification: Justification,
    /// Anchor name (`image.anchor` / XML `anchor`).
    pub anchor_name: String,
    /// Expansion state.
    pub state: AnchorExpandedState,
}

/// LaTeX formula payload (`filename == "__ct_special.tex"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageLatex {
    /// Offset in Unicode scalar values into the node's concatenated text.
    pub char_offset: usize,
    /// Horizontal justification.
    pub justification: Justification,
    /// LaTeX source text (SQLite blob bytes as UTF-8 text; XML text content).
    pub latex: String,
}

/// Embedded file payload (`image.filename` non-empty and not LaTeX).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedFile {
    /// Offset in Unicode scalar values into the node's concatenated text.
    pub char_offset: usize,
    /// Horizontal justification.
    pub justification: Justification,
    /// Embedded file name (`image.filename` / XML `filename`).
    pub file_name: String,
    /// Raw file bytes (`image.png` blob).
    pub blob: Vec<u8>,
    /// Modification time, Unix seconds (`image.time` / XML `time`).
    pub time: i64,
}

/// Transient link/anchor view.
///
/// Persistent links live in [`crate::SpanStyle::link`]; this payload mirrors
/// the upstream non-persisted `CtAnchWidgLink` used for anchor searches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkObject {
    /// Offset in Unicode scalar values into the node's concatenated text.
    pub char_offset: usize,
    /// Horizontal justification.
    pub justification: Justification,
    /// Raw link attribute string (`webs ...`, `node 4`, `fold <base64>`, `file <base64>`).
    pub target: String,
}

/// Anchored object embedded in node content.
///
/// The first seven variants are persisted by `.ctb`/`.ctd` storage; `Link` is
/// the transient search/anchor view described on [`LinkObject`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnchoredObject {
    /// Code box.
    CodeBox(CodeBox),
    /// Heavy table.
    TableHeavy(Table),
    /// Light table.
    TableLight(Table),
    /// Embedded PNG image.
    ImagePng(ImagePng),
    /// Header anchor.
    ImageAnchor(ImageAnchor),
    /// LaTeX formula.
    ImageLatex(ImageLatex),
    /// Embedded file.
    ImageEmbFile(EmbeddedFile),
    /// Transient link view (not persisted as an anchored widget).
    Link(LinkObject),
}

impl AnchoredObject {
    /// Classify the object as one of the eight upstream widget types.
    pub fn kind(&self) -> AnchorKind {
        match self {
            Self::CodeBox(_) => AnchorKind::CodeBox,
            Self::TableHeavy(_) => AnchorKind::TableHeavy,
            Self::TableLight(_) => AnchorKind::TableLight,
            Self::ImagePng(_) => AnchorKind::ImagePng,
            Self::ImageAnchor(_) => AnchorKind::ImageAnchor,
            Self::ImageLatex(_) => AnchorKind::ImageLatex,
            Self::ImageEmbFile(_) => AnchorKind::ImageEmbFile,
            Self::Link(_) => AnchorKind::Link,
        }
    }

    /// Character offset of the object.
    pub fn char_offset(&self) -> usize {
        match self {
            Self::CodeBox(o) => o.char_offset,
            Self::TableHeavy(o) | Self::TableLight(o) => o.char_offset,
            Self::ImagePng(o) => o.char_offset,
            Self::ImageAnchor(o) => o.char_offset,
            Self::ImageLatex(o) => o.char_offset,
            Self::ImageEmbFile(o) => o.char_offset,
            Self::Link(o) => o.char_offset,
        }
    }

    /// Justification of the object.
    pub fn justification(&self) -> Justification {
        match self {
            Self::CodeBox(o) => o.justification,
            Self::TableHeavy(o) | Self::TableLight(o) => o.justification,
            Self::ImagePng(o) => o.justification,
            Self::ImageAnchor(o) => o.justification,
            Self::ImageLatex(o) => o.justification,
            Self::ImageEmbFile(o) => o.justification,
            Self::Link(o) => o.justification,
        }
    }

    /// Update the character offset in place.
    pub fn set_char_offset(&mut self, offset: usize) {
        match self {
            Self::CodeBox(o) => o.char_offset = offset,
            Self::TableHeavy(o) | Self::TableLight(o) => o.char_offset = offset,
            Self::ImagePng(o) => o.char_offset = offset,
            Self::ImageAnchor(o) => o.char_offset = offset,
            Self::ImageLatex(o) => o.char_offset = offset,
            Self::ImageEmbFile(o) => o.char_offset = offset,
            Self::Link(o) => o.char_offset = offset,
        }
    }

    /// Update the justification in place.
    pub fn set_justification(&mut self, justification: Justification) {
        match self {
            Self::CodeBox(o) => o.justification = justification,
            Self::TableHeavy(o) | Self::TableLight(o) => o.justification = justification,
            Self::ImagePng(o) => o.justification = justification,
            Self::ImageAnchor(o) => o.justification = justification,
            Self::ImageLatex(o) => o.justification = justification,
            Self::ImageEmbFile(o) => o.justification = justification,
            Self::Link(o) => o.justification = justification,
        }
    }

    /// Whether this object is persisted as an anchored widget by storage.
    pub fn is_persisted(&self) -> bool {
        !matches!(self, Self::Link(_))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AnchorExpandedState, AnchorKind, AnchoredObject, CodeBox, EmbeddedFile, ImageAnchor,
        ImageLatex, ImagePng, Justification, LinkObject, Table,
    };

    fn sample_objects() -> Vec<AnchoredObject> {
        vec![
            AnchoredObject::CodeBox(CodeBox {
                char_offset: 10,
                justification: Justification::Left,
                text: "print(1)".to_owned(),
                syntax: "python".to_owned(),
                width: 300,
                height: 120,
                width_in_pixels: true,
                highlight_brackets: true,
                show_line_numbers: false,
            }),
            AnchoredObject::TableHeavy(Table {
                char_offset: 20,
                justification: Justification::Center,
                text: "<table/>".to_owned(),
                col_min: 40,
                col_max: 105,
            }),
            AnchoredObject::TableLight(Table {
                char_offset: 30,
                justification: Justification::Fill,
                text: "<table is_light=\"1\"/>".to_owned(),
                col_min: 40,
                col_max: 105,
            }),
            AnchoredObject::ImagePng(ImagePng {
                char_offset: 40,
                justification: Justification::Right,
                png: vec![0x89, 0x50, 0x4E, 0x47],
                link: "webs http://example.com".to_owned(),
            }),
            AnchoredObject::ImageAnchor(ImageAnchor {
                char_offset: 50,
                justification: Justification::Left,
                anchor_name: "header".to_owned(),
                state: AnchorExpandedState::Collapsed,
            }),
            AnchoredObject::ImageLatex(ImageLatex {
                char_offset: 60,
                justification: Justification::Left,
                latex: "x^2".to_owned(),
            }),
            AnchoredObject::ImageEmbFile(EmbeddedFile {
                char_offset: 70,
                justification: Justification::Left,
                file_name: "a.txt".to_owned(),
                blob: b"hello".to_vec(),
                time: 1_234,
            }),
            AnchoredObject::Link(LinkObject {
                char_offset: 80,
                justification: Justification::Left,
                target: "node 4".to_owned(),
            }),
        ]
    }

    #[test]
    fn all_eight_anchor_kinds_are_classified() {
        let objects = sample_objects();
        let kinds: Vec<AnchorKind> = objects.iter().map(AnchoredObject::kind).collect();
        assert_eq!(
            kinds,
            vec![
                AnchorKind::CodeBox,
                AnchorKind::TableHeavy,
                AnchorKind::TableLight,
                AnchorKind::ImagePng,
                AnchorKind::ImageAnchor,
                AnchorKind::ImageLatex,
                AnchorKind::ImageEmbFile,
                AnchorKind::Link,
            ]
        );
        assert_eq!(AnchorKind::CodeBox.as_str(), "codebox");
        assert_eq!(AnchorKind::ImageEmbFile.as_str(), "image_emb_file");
        assert_eq!(AnchorKind::Link.as_str(), "link");
    }

    #[test]
    fn offsets_and_justifications_are_projected_and_mutable() {
        let mut objects = sample_objects();
        for (idx, object) in objects.iter().enumerate() {
            assert_eq!(object.char_offset(), (idx + 1) * 10);
        }
        assert_eq!(objects[1].justification(), Justification::Center);
        assert_eq!(objects[2].justification(), Justification::Fill);
        assert_eq!(objects[3].justification(), Justification::Right);

        let original_kind = objects[4].kind();
        objects[4].set_char_offset(500);
        objects[4].set_justification(Justification::Right);
        assert_eq!(objects[4].kind(), original_kind);
        assert_eq!(objects[4].char_offset(), 500);
        assert_eq!(objects[4].justification(), Justification::Right);
    }

    #[test]
    fn only_link_is_not_persisted() {
        let objects = sample_objects();
        assert!(objects[..7].iter().all(AnchoredObject::is_persisted));
        assert!(!objects[7].is_persisted());
    }

    #[test]
    fn justification_tokens_roundtrip() {
        for j in [
            Justification::Left,
            Justification::Center,
            Justification::Right,
            Justification::Fill,
        ] {
            assert_eq!(Justification::parse(j.as_str()), Some(j));
        }
        assert_eq!(Justification::default(), Justification::Left);
        assert_eq!(Justification::parse(""), None);
        assert_eq!(Justification::parse("justify"), None);
    }

    #[test]
    fn anchor_state_defaults_to_none() {
        assert_eq!(AnchorExpandedState::default(), AnchorExpandedState::None);
        assert_ne!(
            AnchorExpandedState::Expanded,
            AnchorExpandedState::Collapsed
        );
    }
}
