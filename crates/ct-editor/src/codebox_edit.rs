//! Code box editing service (T5.6).
//!
//! Pure logic layer over [`ct_core::NodeContent`]: locate, insert, edit
//! properties, step-resize, delete and copy a code box anchored object.
//!
//! Spec: `docs/rust/spec/codebox-edit.md` v1.0. This module deliberately
//! keeps no GPUI view, no transaction internals and no text buffer:
//!
//! * Text cursor/selection/IME reuse the T5.3 text layer (not implemented
//!   here); the service identifies the code box by its anchor index.
//! * Undo/redo grouping (`Typing/Deleting` for typing, `Atomic` for property
//!   and resize actions) is owned by the T5.2 transaction layer; this module
//!   only produces the change request against `NodeContent`. `[T5.2-ALIGN]`
//! * The bridge (`bridge.rs`) owns core ↔ rich mapping; this module never
//!   constructs a gpui-rich document. `[T5.1-ALIGN]`
//!
//! v1 fallbacks (spec §5–§8): no syntax-highlighting engine; line-number
//! gutter and bracket matching are fields kept for round-trip but switched
//! off in the UI. No new third-party dependency is introduced.

use ct_core::{AnchoredObject, Block, CodeBox, Justification, NodeContent, TextSpan};

/// Upstream pixel width step (`ct_codebox.h:58`).
pub const PIXEL_WIDTH_STEP: i32 = 15;
/// Upstream percent width step (`ct_codebox.h:59`).
pub const PERCENT_WIDTH_STEP: i32 = 9;
/// Upstream pixel height step (`ct_codebox.h:58`).
pub const PIXEL_HEIGHT_STEP: i32 = 15;
/// Minimum width in pixels (`ct_codebox.h:60`).
pub const MIN_WIDTH: i32 = 40;
/// Minimum height in pixels (`ct_codebox.h:61`).
pub const MIN_HEIGHT: i32 = 30;
/// Percent width lower bound (`ct_actions_others.cc` width step dialog).
pub const PERCENT_MIN: i32 = 9;
/// Percent width upper bound.
pub const PERCENT_MAX: i32 = 100;
/// Dialog upper bound for width/height (`ct_dialogs_anch_widg.cc:406–470`).
const MAX_DIMENSION: i32 = 10_000;

/// Width unit interpretation for a resize delta (spec §7.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeUnit {
    /// Width/height values are pixels.
    Pixel,
    /// Width value is a percentage of the parent text width; height stays pixel.
    Percent,
}

/// Signed resize amounts applied to a code box (spec §10).
///
/// `width` and `height` are optional signed deltas; the four upstream step
/// actions pass `±PIXEL_WIDTH_STEP` / `±PERCENT_WIDTH_STEP` /
/// `±PIXEL_HEIGHT_STEP`. `unit` decides whether the width delta is applied
/// as pixels or percent; the height delta is always pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeDelta {
    /// Signed width delta in the unit chosen by [`SizeUnit`].
    pub width: Option<i32>,
    /// Signed height delta in pixels.
    pub height: Option<i32>,
    /// Width unit interpretation.
    pub unit: SizeUnit,
}

impl SizeDelta {
    /// A pure pixel resize delta.
    #[must_use]
    pub fn pixel(width: Option<i32>, height: Option<i32>) -> Self {
        Self {
            width,
            height,
            unit: SizeUnit::Pixel,
        }
    }

    /// A percent-width resize delta (height stays pixel).
    #[must_use]
    pub fn percent(width: Option<i32>, height: Option<i32>) -> Self {
        Self {
            width,
            height,
            unit: SizeUnit::Percent,
        }
    }
}

/// Upstream `codebox*` configuration defaults for a newly inserted box
/// (`ct_config.h:196–204`; spec §2.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBoxDefaults {
    /// Initial frame width.
    pub width: i32,
    /// Initial frame height.
    pub height: i32,
    /// Whether [`Self::width`] is pixels (`false` = percent).
    pub width_in_pixels: bool,
    /// Syntax language id (`plain-text` is a non-highlighting marker).
    pub syntax: String,
    /// Bracket matching highlight switch (field retained; UI off in v1).
    pub highlight_brackets: bool,
    /// Line-number gutter switch (field retained; UI off in v1).
    pub show_line_numbers: bool,
}

impl Default for CodeBoxDefaults {
    fn default() -> Self {
        Self {
            width: 500,
            height: 100,
            width_in_pixels: true,
            syntax: "plain-text".to_owned(),
            highlight_brackets: true,
            show_line_numbers: false,
        }
    }
}

/// Editable properties written back by a property-dialog action (spec §10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBoxProps {
    /// Code box contents.
    pub text: String,
    /// Syntax language id.
    pub syntax: String,
    /// Frame width in the unit of [`Self::width_in_pixels`].
    pub width: i32,
    /// Frame height in pixels.
    pub height: i32,
    /// Whether [`Self::width`] is pixels.
    pub width_in_pixels: bool,
    /// Bracket matching highlight switch.
    pub highlight_brackets: bool,
    /// Line-number gutter switch.
    pub show_line_numbers: bool,
    /// Horizontal justification.
    pub justification: Justification,
}

/// Target resolving to one code box in [`NodeContent::anchors`].
///
/// The index follows the anchor order; a stable block/document id is a bridge
/// concern. `[T5.1-ALIGN]`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeBoxTarget(usize);

impl CodeBoxTarget {
    /// Create a target from an anchor index.
    #[must_use]
    pub fn new(index: usize) -> Self {
        Self(index)
    }

    /// Anchor index inside the owning node content.
    #[must_use]
    pub fn index(self) -> usize {
        self.0
    }
}

/// Failure outcome of a code box edit action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeBoxError {
    /// The node is read-only; insert/edit/resize/delete are refused.
    ReadOnly,
    /// Target index is outside the anchor list.
    NotFound,
    /// Target anchor is not a code box.
    NotCodeBox,
    /// A dimension is outside the accepted range.
    InvalidSize,
}

impl std::fmt::Display for CodeBoxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::ReadOnly => "code box edit refused: node is read-only",
            Self::NotFound => "code box target not found",
            Self::NotCodeBox => "target anchor is not a code box",
            Self::InvalidSize => "code box dimension out of range",
        };
        f.write_str(message)
    }
}

impl std::error::Error for CodeBoxError {}

/// Code box edit service bound to one node's read-only gate (spec §10).
///
/// The service mutates [`NodeContent`] in place; transaction grouping, dirty
/// marking and view refresh are applied by the T5.2/action layer.
/// `[T5.2-ALIGN]`
#[derive(Debug, Clone, Copy, Default)]
pub struct CodeBoxEditService {
    readonly: bool,
}

impl CodeBoxEditService {
    /// Create the service. `readonly` comes from the bridge/node state; this
    /// module does not query the node itself. `[T5.1-ALIGN]`
    #[must_use]
    pub fn new(readonly: bool) -> Self {
        Self { readonly }
    }

    /// Insert a code box at `caret` (Unicode scalar offset).
    ///
    /// The selected text becomes the box contents; `None` yields an empty
    /// box. Defaults come from [`CodeBoxDefaults`]. Returns the target of the
    /// newly inserted box.
    pub fn insert_at(
        &self,
        content: &mut NodeContent,
        caret: usize,
        selected_text: Option<&str>,
        defaults: &CodeBoxDefaults,
    ) -> Result<CodeBoxTarget, CodeBoxError> {
        self.check_writable()?;

        let text = selected_text.unwrap_or_default().to_owned();
        let codebox = CodeBox {
            char_offset: caret,
            justification: Justification::Left,
            text,
            syntax: defaults.syntax.clone(),
            width: defaults.width,
            height: defaults.height,
            width_in_pixels: defaults.width_in_pixels,
            highlight_brackets: defaults.highlight_brackets,
            show_line_numbers: defaults.show_line_numbers,
        };
        content.anchors.push(AnchoredObject::CodeBox(codebox));
        Ok(CodeBoxTarget::new(content.anchors.len() - 1))
    }

    /// Overwrite a code box's editable properties in one atomic step.
    pub fn edit_properties(
        &self,
        content: &mut NodeContent,
        target: CodeBoxTarget,
        props: &CodeBoxProps,
    ) -> Result<(), CodeBoxError> {
        self.check_writable()?;
        let inner = self.resolve_mut(content, target)?;
        validate_dimensions(props.width, props.height)?;

        inner.text = props.text.clone();
        inner.syntax = props.syntax.clone();
        inner.width = props.width;
        inner.height = props.height;
        inner.width_in_pixels = props.width_in_pixels;
        inner.highlight_brackets = props.highlight_brackets;
        inner.show_line_numbers = props.show_line_numbers;
        inner.justification = props.justification;
        Ok(())
    }

    /// Apply a step resize. Pixel and percent widths are clamped to their
    /// bounds; a step that would drop below a minimum is refused.
    pub fn resize(
        &self,
        content: &mut NodeContent,
        target: CodeBoxTarget,
        delta: &SizeDelta,
    ) -> Result<(), CodeBoxError> {
        self.check_writable()?;
        let inner = self.resolve_mut(content, target)?;

        if let Some(width_delta) = delta.width {
            let next = match delta.unit {
                SizeUnit::Pixel => inner.width + width_delta,
                SizeUnit::Percent => inner.width + width_delta,
            };
            match delta.unit {
                SizeUnit::Pixel => {
                    if next < MIN_WIDTH {
                        return Err(CodeBoxError::InvalidSize);
                    }
                    inner.width = next.min(MAX_DIMENSION);
                }
                SizeUnit::Percent => {
                    if next < PERCENT_MIN {
                        return Err(CodeBoxError::InvalidSize);
                    }
                    inner.width = next.clamp(PERCENT_MIN, PERCENT_MAX);
                }
            }
        }

        if let Some(height_delta) = delta.height {
            let next_height = inner.height + height_delta;
            if next_height < MIN_HEIGHT {
                return Err(CodeBoxError::InvalidSize);
            }
            inner.height = next_height.min(MAX_DIMENSION);
        }

        Ok(())
    }

    /// Remove the code box. When `keep_text` is true the box text is returned
    /// to the main text stream at the box offset (upstream
    /// `codebox_delete_keeping_text`); otherwise only the object is removed.
    pub fn delete(
        &self,
        content: &mut NodeContent,
        target: CodeBoxTarget,
        keep_text: bool,
    ) -> Result<(), CodeBoxError> {
        self.check_writable()?;
        let index = target.index();
        let Some(object) = content.anchors.get(index).cloned() else {
            return Err(CodeBoxError::NotFound);
        };
        let AnchoredObject::CodeBox(inner) = object else {
            return Err(CodeBoxError::NotCodeBox);
        };

        content.anchors.remove(index);
        if keep_text {
            reinsert_text(content, inner.char_offset, &inner.text);
        }
        Ok(())
    }

    /// Return the box text as plain text for the clipboard layer (T5.9).
    pub fn copy_content(
        &self,
        content: &NodeContent,
        target: CodeBoxTarget,
    ) -> Result<String, CodeBoxError> {
        let inner = self.resolve(content, target)?;
        Ok(inner.text.clone())
    }

    fn check_writable(&self) -> Result<(), CodeBoxError> {
        if self.readonly {
            Err(CodeBoxError::ReadOnly)
        } else {
            Ok(())
        }
    }

    fn resolve<'a>(
        &self,
        content: &'a NodeContent,
        target: CodeBoxTarget,
    ) -> Result<&'a CodeBox, CodeBoxError> {
        match content.anchors.get(target.index()) {
            Some(AnchoredObject::CodeBox(inner)) => Ok(inner),
            Some(_) => Err(CodeBoxError::NotCodeBox),
            None => Err(CodeBoxError::NotFound),
        }
    }

    fn resolve_mut<'a>(
        &self,
        content: &'a mut NodeContent,
        target: CodeBoxTarget,
    ) -> Result<&'a mut CodeBox, CodeBoxError> {
        match content.anchors.get_mut(target.index()) {
            Some(AnchoredObject::CodeBox(inner)) => Ok(inner),
            Some(_) => Err(CodeBoxError::NotCodeBox),
            None => Err(CodeBoxError::NotFound),
        }
    }
}

/// Reinsert plain text into the main block stream at `offset`.
///
/// v1 conservative placement: the text lands in the block covering the
/// offset; block splitting at newlines is a bridge/layout concern.
/// `[T5.1-ALIGN]`
fn reinsert_text(content: &mut NodeContent, offset: usize, text: &str) {
    if text.is_empty() {
        return;
    }
    if content.blocks.is_empty() {
        content
            .blocks
            .push(Block::new(None, vec![TextSpan::plain(text.to_owned())]));
        return;
    }

    let mut cursor = 0usize;
    let block_index = content
        .blocks
        .iter()
        .position(|block| {
            let block_len = block.plain_text().chars().count();
            let covers = cursor + block_len > offset;
            cursor += block_len;
            covers
        })
        .unwrap_or(content.blocks.len() - 1);

    let block = &mut content.blocks[block_index];
    match block.spans.last_mut() {
        Some(span) => span.text.push_str(text),
        None => block.spans.push(TextSpan::plain(text.to_owned())),
    }
}

fn validate_dimensions(width: i32, height: i32) -> Result<(), CodeBoxError> {
    if width < 0 || height < 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        Err(CodeBoxError::InvalidSize)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content_with_box() -> (NodeContent, CodeBoxTarget) {
        let mut content = NodeContent::default();
        let service = CodeBoxEditService::new(false);
        let target = service
            .insert_at(
                &mut content,
                0,
                Some("print(\"hi\")"),
                &CodeBoxDefaults::default(),
            )
            .expect("insert");
        (content, target)
    }

    #[test]
    fn insert_empty_and_with_selection() {
        let mut empty = NodeContent::default();
        let service = CodeBoxEditService::new(false);
        let target = service
            .insert_at(&mut empty, 0, None, &CodeBoxDefaults::default())
            .expect("insert empty");
        let boxed = service.copy_content(&empty, target).expect("copy");
        assert_eq!(boxed, "");

        let (content, target) = content_with_box();
        let boxed = service.copy_content(&content, target).expect("copy");
        assert_eq!(boxed, "print(\"hi\")");
        let AnchoredObject::CodeBox(inner) = &content.anchors[target.index()] else {
            panic!("expected code box");
        };
        assert_eq!(inner.char_offset, 0);
        assert_eq!(inner.justification, Justification::Left);
        assert_eq!(inner.width, 500);
        assert_eq!(inner.height, 100);
        assert!(inner.width_in_pixels);
        assert!(!inner.show_line_numbers);
        assert!(inner.highlight_brackets);
        assert_eq!(inner.syntax, "plain-text");
    }

    #[test]
    fn edit_properties_roundtrip_fields() {
        let (mut content, target) = content_with_box();
        let service = CodeBoxEditService::new(false);
        let props = CodeBoxProps {
            text: "println!(\"x\");".to_owned(),
            syntax: "rust".to_owned(),
            width: 320,
            height: 90,
            width_in_pixels: false,
            highlight_brackets: false,
            show_line_numbers: true,
            justification: Justification::Right,
        };
        service
            .edit_properties(&mut content, target, &props)
            .expect("edit");
        let AnchoredObject::CodeBox(inner) = &content.anchors[target.index()] else {
            panic!("expected code box");
        };
        assert_eq!(inner.text, "println!(\"x\");");
        assert_eq!(inner.syntax, "rust");
        assert_eq!(inner.width, 320);
        assert_eq!(inner.height, 90);
        assert!(!inner.width_in_pixels);
        assert!(!inner.highlight_brackets);
        assert!(inner.show_line_numbers);
        assert_eq!(inner.justification, Justification::Right);
    }

    #[test]
    fn pixel_width_step_clamps_to_minimum() {
        let (mut content, target) = content_with_box();
        let service = CodeBoxEditService::new(false);

        let up = SizeDelta::pixel(Some(PIXEL_WIDTH_STEP), None);
        service.resize(&mut content, target, &up).expect("grow");
        let AnchoredObject::CodeBox(inner) = &content.anchors[target.index()] else {
            panic!("expected code box");
        };
        assert_eq!(inner.width, 515);

        let down = SizeDelta::pixel(Some(-PIXEL_WIDTH_STEP), None);
        service.resize(&mut content, target, &down).expect("shrink");
        let AnchoredObject::CodeBox(inner) = &content.anchors[target.index()] else {
            panic!("expected code box");
        };
        assert_eq!(inner.width, 500);

        let below_min = SizeDelta::pixel(Some(-480), None);
        let err = service
            .resize(&mut content, target, &below_min)
            .expect_err("below minimum refused");
        assert_eq!(err, CodeBoxError::InvalidSize);
    }

    #[test]
    fn percent_width_step_bounds() {
        let mut content = NodeContent::default();
        let service = CodeBoxEditService::new(false);
        let defaults = CodeBoxDefaults {
            width_in_pixels: false,
            width: 50,
            ..CodeBoxDefaults::default()
        };
        let target = service
            .insert_at(&mut content, 0, None, &defaults)
            .expect("insert");

        let up = SizeDelta::percent(Some(PERCENT_WIDTH_STEP), None);
        service.resize(&mut content, target, &up).expect("grow");
        let AnchoredObject::CodeBox(inner) = &content.anchors[target.index()] else {
            panic!("expected code box");
        };
        assert_eq!(inner.width, 59);

        let below_min = SizeDelta::percent(Some(-60), None);
        let err = service
            .resize(&mut content, target, &below_min)
            .expect_err("below minimum refused");
        assert_eq!(err, CodeBoxError::InvalidSize);
    }

    #[test]
    fn height_step_clamps_to_minimum() {
        let (mut content, target) = content_with_box();
        let service = CodeBoxEditService::new(false);

        let up = SizeDelta::pixel(None, Some(PIXEL_HEIGHT_STEP));
        service.resize(&mut content, target, &up).expect("grow");
        let AnchoredObject::CodeBox(inner) = &content.anchors[target.index()] else {
            panic!("expected code box");
        };
        assert_eq!(inner.height, 115);

        let below_min = SizeDelta::pixel(None, Some(-120));
        let err = service
            .resize(&mut content, target, &below_min)
            .expect_err("below minimum refused");
        assert_eq!(err, CodeBoxError::InvalidSize);
    }

    #[test]
    fn delete_without_kept_text_removes_object() {
        let (mut content, target) = content_with_box();
        let service = CodeBoxEditService::new(false);
        service.delete(&mut content, target, false).expect("delete");
        assert!(content.anchors.is_empty());
        assert_eq!(content.plain_text(), "");
    }

    #[test]
    fn delete_keeping_text_returns_text_to_stream() {
        let mut content = NodeContent::default();
        content
            .blocks
            .push(Block::new(None, vec![TextSpan::plain("before")]));
        let service = CodeBoxEditService::new(false);
        let target = service
            .insert_at(
                &mut content,
                6,
                Some("boxed line"),
                &CodeBoxDefaults::default(),
            )
            .expect("insert");
        service
            .delete(&mut content, target, true)
            .expect("delete keeping text");
        assert!(content.anchors.is_empty());
        assert_eq!(content.plain_text(), "beforeboxed line");
    }

    #[test]
    fn read_only_refuses_write_actions() {
        let mut content = NodeContent::default();
        let readonly = CodeBoxEditService::new(true);
        let err = readonly
            .insert_at(&mut content, 0, None, &CodeBoxDefaults::default())
            .expect_err("insert refused");
        assert_eq!(err, CodeBoxError::ReadOnly);
        assert!(content.anchors.is_empty());

        let writable = CodeBoxEditService::new(false);
        let target = writable
            .insert_at(&mut content, 0, None, &CodeBoxDefaults::default())
            .expect("insert");
        let err = readonly
            .edit_properties(
                &mut content,
                target,
                &CodeBoxProps {
                    text: String::new(),
                    syntax: String::new(),
                    width: 1,
                    height: 1,
                    width_in_pixels: true,
                    highlight_brackets: false,
                    show_line_numbers: false,
                    justification: Justification::Left,
                },
            )
            .expect_err("edit refused");
        assert_eq!(err, CodeBoxError::ReadOnly);
        let err = readonly
            .resize(&mut content, target, &SizeDelta::pixel(Some(1), None))
            .expect_err("resize refused");
        assert_eq!(err, CodeBoxError::ReadOnly);
        let err = readonly
            .delete(&mut content, target, false)
            .expect_err("delete refused");
        assert_eq!(err, CodeBoxError::ReadOnly);

        let copied = readonly
            .copy_content(&content, target)
            .expect("copy allowed");
        assert_eq!(copied, "");
    }

    #[test]
    fn target_must_exist_and_be_code_box() {
        let mut content = NodeContent::default();
        let service = CodeBoxEditService::new(false);
        let missing = CodeBoxTarget::new(0);
        let err = service
            .copy_content(&content, missing)
            .expect_err("missing");
        assert_eq!(err, CodeBoxError::NotFound);

        content
            .anchors
            .push(AnchoredObject::ImageLatex(ct_core::ImageLatex {
                char_offset: 0,
                justification: Justification::Left,
                latex: "x".to_owned(),
            }));
        let err = service
            .copy_content(&content, CodeBoxTarget::new(0))
            .expect_err("not a code box");
        assert_eq!(err, CodeBoxError::NotCodeBox);
    }

    #[test]
    fn non_highlight_language_id_preserved() {
        let mut content = NodeContent::default();
        let service = CodeBoxEditService::new(false);
        let target = service
            .insert_at(&mut content, 0, None, &CodeBoxDefaults::default())
            .expect("insert");
        let AnchoredObject::CodeBox(inner) = &content.anchors[target.index()] else {
            panic!("expected code box");
        };
        assert_eq!(inner.syntax, "plain-text");
        // Non-highlighting ids are stored verbatim; no color branch is taken.
        let props = CodeBoxProps {
            text: String::new(),
            syntax: "custom-colors".to_owned(),
            width: 500,
            height: 100,
            width_in_pixels: true,
            highlight_brackets: false,
            show_line_numbers: false,
            justification: Justification::Left,
        };
        service
            .edit_properties(&mut content, target, &props)
            .expect("edit");
        let AnchoredObject::CodeBox(inner) = &content.anchors[target.index()] else {
            panic!("expected code box");
        };
        assert_eq!(inner.syntax, "custom-colors");
    }
}
