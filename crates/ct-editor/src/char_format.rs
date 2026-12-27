//! Character-format editing service (T5.4).
//!
//! Pure logic layer over [`ct_core::NodeContent`]: character-level bold, italic,
//! underline, strikethrough, foreground/background color, scale, monospace family
//! and link formatting, plus the clear-formatting action.
//!
//! Spec: `docs/rust/spec/char-format-edit.md` v1.0. This module deliberately
//! keeps no GPUI view, no transaction internals and no text buffer:
//!
//! * Selection model, caret/affinity and scalar↔byte offset conversion reuse the
//!   T5.3 text layer (not implemented here); ranges are scalar character offsets
//!   over `plain_text()` reading order.
//! * Undo/redo grouping (`Atomic` for every explicit format action,
//!   `break_coalescing()` before the action, empty-change dedup) is owned by the
//!   T5.2 transaction layer; this module only reports whether a change happened.
//!   `[T5.2-ALIGN]`
//! * The bridge (`bridge.rs`) owns core ↔ rich mapping; this module never
//!   constructs a gpui-rich document. `[T5.1-ALIGN]`
//!
//! Colors and links are stored as raw attribute strings; no normalization,
//! truncation or color parsing happens here. Empty/whitespace values inherit the
//! default (`None`), matching spec §4.5 / §5.4.

use ct_core::{Block, FontFamily, NodeContent, SpanStyle, TextScale, TextSpan, Weight};
use ct_format::LinkTarget;

// ---------------------------------------------------------------------------
// Range, operations and state
// ---------------------------------------------------------------------------

/// A scalar character range `[start, end)` over the node's plain text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocRange {
    /// First included scalar offset.
    pub start: usize,
    /// First excluded scalar offset.
    pub end: usize,
}

impl DocRange {
    /// Create a range; callers must keep `start <= end`.
    #[must_use]
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// Whether the range covers no character (collapsed caret).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

/// Character-format action applied to a selection (spec §7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CharFormatOp {
    /// Toggle bold (`weight="heavy"`).
    ToggleWeight,
    /// Toggle italic (`style="italic"`).
    ToggleItalic,
    /// Toggle underline (`underline="single"`).
    ToggleUnderline,
    /// Toggle strikethrough (`strikethrough="true"`).
    ToggleStrikethrough,
    /// Foreground color. `None` / empty raw clears the attribute.
    Foreground(Option<String>),
    /// Background color. `None` / empty raw clears the attribute.
    Background(Option<String>),
    /// Scale level. `None` clears the attribute; a level replaces any old scale.
    Scale(Option<TextScale>),
    /// Toggle monospace family (`family="monospace"`).
    ToggleMonospace,
    /// Link target. `None` / empty raw clears the link; known targets are
    /// round-tripped through [`LinkTarget`], unknown values keep the raw string.
    Link(Option<String>),
    /// Clear formatting. `dismiss_link = true` clears only the link; otherwise
    /// every non-link character attribute is cleared (spec §5.3).
    ClearFormatting { dismiss_link: bool },
}

/// Selection state of one attribute, for menu enablement / button highlight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatState {
    /// Every selected non-newline character carries the attribute.
    On,
    /// No selected character carries the attribute.
    Off,
    /// Mixed selection: some characters carry it, others do not.
    Mixed,
}

/// Attribute queried by [`CharFormatEditor::format_state`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatProp {
    Weight,
    Italic,
    Underline,
    Strikethrough,
    Foreground,
    Background,
    Scale,
    Family,
    Link,
}

/// Failure outcome of a character-format action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharFormatError {
    /// The node is read-only; the action is refused.
    ReadOnly,
    /// The node is a syntax-highlighting node (non `custom-colors`); format
    /// actions are refused.
    Highlighted,
    /// The range is outside the node text or otherwise invalid.
    InvalidRange,
}

impl std::fmt::Display for CharFormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::ReadOnly => "character format refused: node is read-only",
            Self::Highlighted => "character format refused: syntax-highlighting node",
            Self::InvalidRange => "character format: selection range is invalid",
        };
        f.write_str(message)
    }
}

impl std::error::Error for CharFormatError {}

// ---------------------------------------------------------------------------
// Service
// ---------------------------------------------------------------------------

/// Character-format service bound to one node's read-only / highlighting gate.
///
/// The service mutates [`NodeContent`] in place; transaction grouping, dirty
/// marking and view refresh are applied by the T5.2/action layer.
#[derive(Debug, Clone, Copy, Default)]
pub struct CharFormatService {
    readonly: bool,
    highlighted: bool,
}

/// Pure formatting contract: apply an action to a selection, and query the
/// selection state of one attribute (spec §7).
pub trait CharFormatEditor {
    /// Apply `op` to the selection `range`. Returns `Ok(true)` when the content
    /// changed; `Ok(false)` for an equivalent empty change (which must not enter
    /// the undo stack).
    fn apply_format(
        &mut self,
        content: &mut NodeContent,
        range: DocRange,
        op: CharFormatOp,
    ) -> Result<bool, CharFormatError>;

    /// Query the selection state of `prop` without changing the document.
    fn format_state(&self, content: &NodeContent, range: DocRange, prop: FormatProp)
    -> FormatState;
}

impl CharFormatService {
    /// Create the service. `readonly` / `highlighted` come from the bridge/node
    /// state; this module does not query the node itself. `[T5.1-ALIGN]`
    #[must_use]
    pub fn new(readonly: bool, highlighted: bool) -> Self {
        Self {
            readonly,
            highlighted,
        }
    }
}

impl CharFormatEditor for CharFormatService {
    fn apply_format(
        &mut self,
        content: &mut NodeContent,
        range: DocRange,
        op: CharFormatOp,
    ) -> Result<bool, CharFormatError> {
        self.check_writable()?;
        validate_range(content, range)?;
        if range.is_empty() {
            // Automatic word-boundary expansion belongs to the T5.3/pane layer;
            // here a collapsed caret produces no change and no transaction.
            return Ok(false);
        }

        split_at(content, range.start);
        split_at(content, range.end);

        let before = covered_styles(content, range);
        let state = selection_state(content, range, prop_for_op(&op));
        let target_scale = match op {
            CharFormatOp::Scale(level) => level,
            _ => None,
        };
        let toggle_off = match target_scale {
            Some(level) => covered_styles(content, range)
                .iter()
                .all(|s| s.scale == Some(level)),
            None => state == FormatState::On,
        };

        for span in covered_spans_mut(content, range) {
            apply_op(&mut span.style, &op, toggle_off);
        }

        for block in &mut content.blocks {
            merge_adjacent(block);
        }

        let after = covered_styles(content, range);
        Ok(before != after)
    }

    fn format_state(
        &self,
        content: &NodeContent,
        range: DocRange,
        prop: FormatProp,
    ) -> FormatState {
        // State queries are read-only and must work even on read-only nodes.
        if validate_range(content, range).is_err() || range.is_empty() {
            return FormatState::Off;
        }
        selection_state(content, range, prop)
    }
}

impl CharFormatService {
    fn check_writable(&self) -> Result<(), CharFormatError> {
        if self.readonly {
            return Err(CharFormatError::ReadOnly);
        }
        if self.highlighted {
            return Err(CharFormatError::Highlighted);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Range and span helpers
// ---------------------------------------------------------------------------

fn validate_range(content: &NodeContent, range: DocRange) -> Result<(), CharFormatError> {
    if range.start > range.end || range.end > content.char_len() {
        return Err(CharFormatError::InvalidRange);
    }
    Ok(())
}

/// Locate the `(block, span, local_scalar)` position of a global scalar offset.
fn locate(content: &NodeContent, offset: usize) -> Option<(usize, usize, usize)> {
    let mut global = 0;
    for (block_idx, block) in content.blocks.iter().enumerate() {
        for (span_idx, span) in block.spans.iter().enumerate() {
            let span_len = span.text.chars().count();
            if offset < global + span_len {
                return Some((block_idx, span_idx, offset - global));
            }
            global += span_len;
        }
    }
    None
}

/// Split the span straddling `offset` so no span crosses a boundary.
fn split_at(content: &mut NodeContent, offset: usize) {
    let Some((block_idx, span_idx, local)) = locate(content, offset) else {
        return;
    };
    let Some(block) = content.blocks.get_mut(block_idx) else {
        return;
    };
    let Some(span) = block.spans.get(span_idx) else {
        return;
    };
    let span_len = span.text.chars().count();
    if local == 0 || local == span_len {
        return;
    }
    let (left, right) = split_text(&span.text, local);
    let style = span.style.clone();
    block.spans[span_idx] = TextSpan::new(left, style.clone());
    block
        .spans
        .insert(span_idx + 1, TextSpan::new(right, style));
}

fn split_text(text: &str, local: usize) -> (String, String) {
    let byte_pos = text
        .char_indices()
        .map(|(byte, _)| byte)
        .nth(local)
        .unwrap_or(text.len());
    (text[..byte_pos].to_owned(), text[byte_pos..].to_owned())
}

/// Iterator over spans intersecting `[start, end)`, with their global offset.
fn covered_spans_mut(
    content: &mut NodeContent,
    range: DocRange,
) -> impl Iterator<Item = &mut TextSpan> {
    let mut global = 0;
    content.blocks.iter_mut().flat_map(move |block| {
        let block_global = global;
        let mut span_global = block_global;
        let mut spans = Vec::new();
        for span in &mut block.spans {
            let span_len = span.text.chars().count();
            if span_global < range.end && span_global + span_len > range.start {
                spans.push(span);
            }
            span_global += span_len;
        }
        global = span_global;
        spans.into_iter()
    })
}

/// Snapshot the styles of every covered span, for change detection.
fn covered_styles(content: &NodeContent, range: DocRange) -> Vec<SpanStyle> {
    let mut global = 0;
    let mut out = Vec::new();
    for block in &content.blocks {
        let mut span_global = global;
        for span in &block.spans {
            let span_len = span.text.chars().count();
            if span_global < range.end && span_global + span_len > range.start {
                out.push(span.style.clone());
            }
            span_global += span_len;
        }
        global = span_global;
    }
    out
}

/// Merge adjacent spans whose style is equal inside one block (spec §5.5).
fn merge_adjacent(block: &mut Block) {
    let mut out: Vec<TextSpan> = Vec::new();
    for span in block.spans.drain(..) {
        if span.text.is_empty() {
            continue;
        }
        if let Some(prev) = out.last_mut() {
            if prev.style == span.style {
                prev.text.push_str(&span.text);
                continue;
            }
        }
        out.push(span);
    }
    block.spans = out;
}

// ---------------------------------------------------------------------------
// Property evaluation and application
// ---------------------------------------------------------------------------

fn prop_for_op(op: &CharFormatOp) -> FormatProp {
    match op {
        CharFormatOp::ToggleWeight => FormatProp::Weight,
        CharFormatOp::ToggleItalic => FormatProp::Italic,
        CharFormatOp::ToggleUnderline => FormatProp::Underline,
        CharFormatOp::ToggleStrikethrough => FormatProp::Strikethrough,
        CharFormatOp::Foreground(_) => FormatProp::Foreground,
        CharFormatOp::Background(_) => FormatProp::Background,
        CharFormatOp::Scale(_) => FormatProp::Scale,
        CharFormatOp::ToggleMonospace => FormatProp::Family,
        CharFormatOp::Link(_) => FormatProp::Link,
        CharFormatOp::ClearFormatting { .. } => FormatProp::Weight,
    }
}

fn has_prop(style: &SpanStyle, prop: FormatProp) -> bool {
    match prop {
        FormatProp::Weight => style.weight == Some(Weight::Heavy),
        FormatProp::Italic => style.italic,
        FormatProp::Underline => style.underline,
        FormatProp::Strikethrough => style.strikethrough,
        FormatProp::Foreground => style.foreground.is_some(),
        FormatProp::Background => style.background.is_some(),
        FormatProp::Scale => style.scale.is_some(),
        FormatProp::Family => style.family == Some(FontFamily::Monospace),
        FormatProp::Link => style.link.is_some(),
    }
}

/// Evaluate the selection state of `prop`, skipping `\n` / `\r` (spec §3.2).
fn selection_state(content: &NodeContent, range: DocRange, prop: FormatProp) -> FormatState {
    let mut global = 0;
    let mut on_count = 0;
    let mut check_count = 0;
    for block in &content.blocks {
        let mut span_global = global;
        for span in &block.spans {
            let span_len = span.text.chars().count();
            if span_global < range.end && span_global + span_len > range.start {
                let start = range.start.saturating_sub(span_global);
                let end = span_len.min(range.end - span_global);
                let on = has_prop(&span.style, prop);
                for ch in span
                    .text
                    .chars()
                    .skip(start)
                    .take(end.saturating_sub(start))
                {
                    if ch == '\n' || ch == '\r' {
                        continue;
                    }
                    check_count += 1;
                    if on {
                        on_count += 1;
                    }
                }
            }
            span_global += span_len;
        }
        global = span_global;
    }
    if check_count == 0 || on_count == 0 {
        FormatState::Off
    } else if on_count == check_count {
        FormatState::On
    } else {
        FormatState::Mixed
    }
}

fn clean_color(raw: &str) -> Option<String> {
    if raw.trim().is_empty() {
        None
    } else {
        Some(raw.to_owned())
    }
}

fn clean_link(raw: &str) -> Option<String> {
    let target = LinkTarget::parse(raw);
    let raw_out = target.to_raw();
    if raw_out.is_empty() {
        None
    } else {
        Some(raw_out)
    }
}

/// Apply one operation to a single covered span's style.
///
/// `toggle_off` is true when the selection already carries the target value, so
/// a toggleable attribute is cleared instead of re-applied (spec §3.2).
fn apply_op(style: &mut SpanStyle, op: &CharFormatOp, toggle_off: bool) {
    match op {
        CharFormatOp::ToggleWeight => {
            style.weight = if toggle_off {
                None
            } else {
                Some(Weight::Heavy)
            };
        }
        CharFormatOp::ToggleItalic => {
            style.italic = !toggle_off;
        }
        CharFormatOp::ToggleUnderline => {
            style.underline = !toggle_off;
        }
        CharFormatOp::ToggleStrikethrough => {
            style.strikethrough = !toggle_off;
        }
        CharFormatOp::Foreground(value) => {
            style.foreground = value.as_deref().and_then(clean_color);
        }
        CharFormatOp::Background(value) => {
            style.background = value.as_deref().and_then(clean_color);
        }
        CharFormatOp::Scale(target) => {
            style.scale = match target {
                Some(level) if !toggle_off => Some(*level),
                _ => None,
            };
        }
        CharFormatOp::ToggleMonospace => {
            style.family = if toggle_off {
                None
            } else {
                Some(FontFamily::Monospace)
            };
        }
        CharFormatOp::Link(value) => {
            style.link = value.as_deref().and_then(clean_link);
        }
        CharFormatOp::ClearFormatting { dismiss_link } => {
            if *dismiss_link {
                style.link = None;
            } else {
                style.weight = None;
                style.foreground = None;
                style.background = None;
                style.italic = false;
                style.underline = false;
                style.strikethrough = false;
                style.indent = None;
                style.scale = None;
                style.invisible = false;
                style.family = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content(text: &str) -> NodeContent {
        NodeContent::from_plain_text(text)
    }

    fn styles(content: &NodeContent) -> Vec<SpanStyle> {
        content
            .blocks
            .iter()
            .flat_map(|b| b.spans.iter().map(|s| s.style.clone()))
            .collect()
    }

    #[test]
    fn weight_toggle_on_off_round_trips() {
        let mut c = content("abc");
        let mut svc = CharFormatService::new(false, false);
        let range = DocRange::new(0, 3);

        assert!(
            svc.apply_format(&mut c, range, CharFormatOp::ToggleWeight)
                .unwrap()
        );
        assert_eq!(styles(&c)[0].weight, Some(Weight::Heavy));
        assert_eq!(
            svc.format_state(&c, range, FormatProp::Weight),
            FormatState::On
        );

        assert!(
            svc.apply_format(&mut c, range, CharFormatOp::ToggleWeight)
                .unwrap()
        );
        assert_eq!(styles(&c)[0].weight, None);
        assert_eq!(
            svc.format_state(&c, range, FormatProp::Weight),
            FormatState::Off
        );
    }

    #[test]
    fn mixed_selection_does_not_invert() {
        let mut c = content("ab");
        let mut svc = CharFormatService::new(false, false);
        // First half already bold.
        let _ = svc.apply_format(&mut c, DocRange::new(0, 1), CharFormatOp::ToggleWeight);
        assert_eq!(
            svc.format_state(&c, DocRange::new(0, 2), FormatProp::Weight),
            FormatState::Mixed
        );
        // Apply target value: the plain half goes bold, the bold half stays.
        assert!(
            svc.apply_format(&mut c, DocRange::new(0, 2), CharFormatOp::ToggleWeight)
                .unwrap()
        );
        assert_eq!(
            svc.format_state(&c, DocRange::new(0, 2), FormatProp::Weight),
            FormatState::On
        );
    }

    #[test]
    fn read_only_and_highlighted_gates_refuse() {
        let mut c = content("ab");
        let mut ro = CharFormatService::new(true, false);
        assert_eq!(
            ro.apply_format(&mut c, DocRange::new(0, 2), CharFormatOp::ToggleItalic),
            Err(CharFormatError::ReadOnly)
        );
        let mut hl = CharFormatService::new(false, true);
        assert_eq!(
            hl.apply_format(&mut c, DocRange::new(0, 2), CharFormatOp::ToggleItalic),
            Err(CharFormatError::Highlighted)
        );
        assert_eq!(styles(&c)[0].italic, false);
    }

    #[test]
    fn empty_range_produces_no_change() {
        let mut c = content("ab");
        let mut svc = CharFormatService::new(false, false);
        assert!(
            !svc.apply_format(&mut c, DocRange::new(1, 1), CharFormatOp::ToggleItalic)
                .unwrap()
        );
        assert_eq!(styles(&c)[0].italic, false);
    }

    #[test]
    fn invalid_range_rejected() {
        let mut c = content("ab");
        let mut svc = CharFormatService::new(false, false);
        assert!(matches!(
            svc.apply_format(&mut c, DocRange::new(3, 4), CharFormatOp::ToggleItalic),
            Err(CharFormatError::InvalidRange)
        ));
        assert!(matches!(
            svc.apply_format(&mut c, DocRange::new(2, 1), CharFormatOp::ToggleItalic),
            Err(CharFormatError::InvalidRange)
        ));
    }
}
