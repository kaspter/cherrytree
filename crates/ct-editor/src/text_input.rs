//! Text input service: character entry, deletion, selection replacement, plain
//! paste and IME preedit lifecycle (spec §3, §4, §7.1).
//!
//! Pure logic layer over [`NodeContent`]. The service does not own a GPUI view,
//! the transaction stack or the text buffer:
//!
//! * Selection model and offset conversion live in [`super::selection`] /
//!   [`super::offsets`]; core addresses text by scalar offsets.
//! * Transaction grouping is reported through [`EditGroup`]; the T5.2 layer
//!   records each committed action (`break_coalescing()` before a non-typing
//!   step, empty changes deduplicated). `[T5.2-ALIGN]`
//! * The bridge/pane adapter maps this service to the hosted gpui-rich document
//!   and supplies selection/IME events. `[T5.1-ALIGN]`
//!
//! Preedit state is kept separate from the document and from History: a
//! preedit commit produces one recorded action; cancellation or a node
//! switch discards the uncommitted text without touching the document.

use ct_core::{Block, NodeContent, TextSpan};

// ---------------------------------------------------------------------------
// Policy, ranges and outcome
// ---------------------------------------------------------------------------

/// Interaction policy mirroring gpui-rich `InteractionPolicy` (spec §4.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EditPolicy {
    /// Full editing enabled.
    #[default]
    Editable,
    /// Reader: selection/copy allowed, writes refused.
    Viewer,
    /// Static preview: neither editing nor selection interaction.
    StaticPreview,
}

/// Failure outcome of a write path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextInputError {
    /// The node is read-only or the policy refuses input.
    ReadOnly,
    /// The range is outside the node text or otherwise invalid.
    InvalidRange,
}

impl std::fmt::Display for TextInputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::ReadOnly => "text input refused: policy is read-only",
            Self::InvalidRange => "text input: selection range is invalid",
        };
        f.write_str(message)
    }
}

impl std::error::Error for TextInputError {}

/// Global scalar range `[start, end)` over the node's plain text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputRange {
    /// First included scalar offset.
    pub start: usize,
    /// First excluded scalar offset.
    pub end: usize,
}

impl InputRange {
    /// Create a range; callers keep `start <= end`.
    #[must_use]
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// Whether the range covers no character.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

/// History merge-group hint handed to the T5.2 layer (spec §5 / T5.2 §5.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditGroup {
    /// Consecutive character typing; eligible for coalescing within the window.
    Typing,
    /// Consecutive deletion; eligible for coalescing within the window.
    Deleting,
    /// Explicit action (paste, preedit commit, programmatic replace); never
    /// coalesces with the previous entry.
    Atomic,
}

/// Result of one applied edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditOutcome {
    /// Whether the content actually changed.
    pub changed: bool,
    /// Range erased by the action (empty when nothing was erased).
    pub erased: InputRange,
    /// Text inserted by the action.
    pub inserted: String,
    /// Suggested History merge group.
    pub group: EditGroup,
}

/// Uncommitted IME preedit state (spec §3.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreeditState {
    /// Range the preedit replaces in the hosted document.
    pub range: InputRange,
    /// Preedit candidate text.
    pub text: String,
    /// Inner selection of the candidate, if the engine marks one.
    pub selected: Option<InputRange>,
}

// ---------------------------------------------------------------------------
// Service
// ---------------------------------------------------------------------------

/// Text-input service bound to one node's policy gate.
#[derive(Clone, Debug, Default)]
pub struct TextInputService {
    policy: EditPolicy,
    preedit: Option<PreeditState>,
}

impl TextInputService {
    /// Build a service for the given interaction policy.
    #[must_use]
    pub fn new(policy: EditPolicy) -> Self {
        Self {
            policy,
            preedit: None,
        }
    }

    /// Whether the hosted node accepts text input under this policy.
    #[must_use]
    pub fn accepts_input(&self) -> bool {
        self.policy == EditPolicy::Editable
    }

    /// Whether selection/copy interaction is allowed. Reader policies keep it;
    /// static preview closes it (spec §4.2).
    #[must_use]
    pub fn allows_selection(&self) -> bool {
        self.policy != EditPolicy::StaticPreview
    }

    /// Current uncommitted preedit range, if any.
    #[must_use]
    pub fn marked_text_range(&self) -> Option<InputRange> {
        self.preedit.as_ref().map(|p| p.range)
    }

    // -- write paths -------------------------------------------------------

    /// Replace `range` with `text`. A collapsed range inserts at the caret; a
    /// non-empty range overwrites the selection. Newline characters split the
    /// target paragraph into blocks.
    pub fn replace_text_in_range(
        &mut self,
        content: &mut NodeContent,
        range: InputRange,
        text: &str,
        group: EditGroup,
    ) -> Result<EditOutcome, TextInputError> {
        self.check_writable()?;
        validate(content, range)?;

        let changed = !range.is_empty() || !text.is_empty();
        if !changed {
            return Ok(EditOutcome {
                changed: false,
                erased: range,
                inserted: String::new(),
                group,
            });
        }

        erase_range(content, range);
        insert_text_at(content, range.start, text);

        Ok(EditOutcome {
            changed: true,
            erased: range,
            inserted: text.to_owned(),
            group,
        })
    }

    /// Plain-text paste: one `Atomic` step; rich/format transfer belongs to
    /// T5.9.
    pub fn paste_plain(
        &mut self,
        content: &mut NodeContent,
        range: InputRange,
        text: &str,
    ) -> Result<EditOutcome, TextInputError> {
        self.replace_text_in_range(content, range, text, EditGroup::Atomic)
    }

    /// Delete around a collapsed caret: `backspace` erases the preceding
    /// character; otherwise the following character. Crossing a block boundary
    /// merges the two paragraphs.
    pub fn delete_at(
        &mut self,
        content: &mut NodeContent,
        caret: usize,
        backspace: bool,
    ) -> Result<EditOutcome, TextInputError> {
        self.check_writable()?;
        let len = content.char_len();
        if caret > len {
            return Err(TextInputError::InvalidRange);
        }

        let range = if backspace {
            if caret == 0 {
                return Ok(EditOutcome {
                    changed: false,
                    erased: InputRange::new(0, 0),
                    inserted: String::new(),
                    group: EditGroup::Deleting,
                });
            }
            InputRange::new(caret - 1, caret)
        } else {
            if caret == len {
                return Ok(EditOutcome {
                    changed: false,
                    erased: InputRange::new(len, len),
                    inserted: String::new(),
                    group: EditGroup::Deleting,
                });
            }
            InputRange::new(caret, caret + 1)
        };

        // Backspace at the start of a non-first block merges into the previous.
        if backspace
            && let Some((block_idx, local)) = locate(content, caret)
            && local == 0
            && block_idx > 0
        {
            merge_block_into_previous(content, block_idx);
            return Ok(EditOutcome {
                changed: true,
                erased: range,
                inserted: String::new(),
                group: EditGroup::Deleting,
            });
        }

        erase_range(content, range);
        Ok(EditOutcome {
            changed: true,
            erased: range,
            inserted: String::new(),
            group: EditGroup::Deleting,
        })
    }

    // -- IME preedit -------------------------------------------------------

    /// Begin / update a preedit: record the candidate range and text without
    /// mutating the document or History. The view layer owns the marked
    /// rendering; this service keeps the state for commit/cancel.
    pub fn replace_and_mark_text_in_range(
        &mut self,
        content: &NodeContent,
        range: InputRange,
        text: &str,
        selected: Option<InputRange>,
    ) -> Result<InputRange, TextInputError> {
        self.check_writable()?;
        validate(content, range)?;
        self.preedit = Some(PreeditState {
            range,
            text: text.to_owned(),
            selected,
        });
        Ok(range)
    }

    /// Commit the current preedit: one `Atomic` step, then drop the preedit
    /// state. A second commit without a new preedit reports no change.
    pub fn commit_preedit(
        &mut self,
        content: &mut NodeContent,
    ) -> Result<EditOutcome, TextInputError> {
        self.check_writable()?;
        let Some(preedit) = self.preedit.take() else {
            return Ok(EditOutcome {
                changed: false,
                erased: InputRange::new(0, 0),
                inserted: String::new(),
                group: EditGroup::Atomic,
            });
        };
        validate(content, preedit.range)?;

        erase_range(content, preedit.range);
        insert_text_at(content, preedit.range.start, &preedit.text);
        Ok(EditOutcome {
            changed: true,
            erased: preedit.range,
            inserted: preedit.text,
            group: EditGroup::Atomic,
        })
    }

    /// Cancel the preedit: discard the uncommitted text without touching the
    /// document or History.
    pub fn cancel_preedit(&mut self) {
        self.preedit = None;
    }

    /// Discard the preedit on node switch / document replacement (spec §3.3).
    pub fn discard_preedit(&mut self) {
        self.preedit = None;
    }

    // -- internal ----------------------------------------------------------

    fn check_writable(&self) -> Result<(), TextInputError> {
        if !self.accepts_input() {
            return Err(TextInputError::ReadOnly);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Pure text surgery helpers
// ---------------------------------------------------------------------------

fn validate(content: &NodeContent, range: InputRange) -> Result<(), TextInputError> {
    if range.start > range.end || range.end > content.char_len() {
        return Err(TextInputError::InvalidRange);
    }
    Ok(())
}

fn block_text(block: &Block) -> String {
    block.plain_text()
}

/// Locate a global scalar offset; returns `(block index, block-local scalar)`.
fn locate(content: &NodeContent, global: usize) -> Option<(usize, usize)> {
    let mut seen = 0usize;
    for (idx, block) in content.blocks.iter().enumerate() {
        let len = block.plain_text().chars().count();
        if global < seen + len || (idx + 1 == content.blocks.len() && global == seen + len) {
            return Some((idx, global.saturating_sub(seen)));
        }
        seen += len;
    }
    None
}

fn erase_range(content: &mut NodeContent, range: InputRange) {
    if range.is_empty() {
        return;
    }
    let Some((start_block, start_local)) = locate(content, range.start) else {
        return;
    };
    let Some((end_block, end_local)) = locate(content, range.end) else {
        return;
    };

    let texts: Vec<String> = content.blocks.iter().map(block_text).collect();

    if start_block == end_block {
        let kept: String = texts[start_block]
            .chars()
            .take(start_local)
            .chain(texts[start_block].chars().skip(end_local))
            .collect();
        set_block_text(&mut content.blocks[start_block], kept);
    } else {
        let head: String = texts[start_block].chars().take(start_local).collect();
        let tail: String = texts[end_block].chars().skip(end_local).collect();
        let mut rebuilt: Vec<Block> = content.blocks[..start_block].to_vec();
        rebuilt.push(plain_block(head));
        rebuilt.push(plain_block(tail));
        rebuilt.extend(content.blocks[end_block + 1..].iter().cloned());
        content.blocks = rebuilt;
    }

    drop_empty_blocks(content);
}

fn insert_text_at(content: &mut NodeContent, global: usize, text: &str) {
    if text.is_empty() {
        return;
    }
    if content.blocks.is_empty() {
        content.blocks.push(plain_block(text.to_owned()));
        return;
    }

    let Some((block_idx, local)) = locate(content, global) else {
        // Append to the last block when past the end.
        let last = content.blocks.len() - 1;
        let existing = block_text(&content.blocks[last]);
        set_block_text(&mut content.blocks[last], format!("{existing}{text}"));
        return;
    };

    let texts: Vec<String> = content.blocks.iter().map(block_text).collect();
    let prefix: String = texts[block_idx].chars().take(local).collect();
    let suffix: String = texts[block_idx].chars().skip(local).collect();
    let segments: Vec<&str> = text.split('\n').collect();

    let mut rebuilt: Vec<Block> = Vec::new();
    for (idx, block) in content.blocks.iter().enumerate() {
        if idx < block_idx {
            rebuilt.push(block.clone());
        } else if idx == block_idx {
            let head = format!("{prefix}{}", segments[0]);
            rebuilt.push(plain_block(head));
            for seg in segments.iter().skip(1) {
                rebuilt.push(plain_block((*seg).to_owned()));
            }
            if !suffix.is_empty() {
                let last = rebuilt.len() - 1;
                let existing = block_text(&rebuilt[last]);
                set_block_text(&mut rebuilt[last], format!("{existing}{suffix}"));
            }
        } else {
            rebuilt.push(block.clone());
        }
    }
    content.blocks = rebuilt;
}

fn merge_block_into_previous(content: &mut NodeContent, block_idx: usize) {
    if block_idx == 0 || block_idx >= content.blocks.len() {
        return;
    }
    let current = block_text(&content.blocks[block_idx]);
    let prev = block_text(&content.blocks[block_idx - 1]);
    set_block_text(
        &mut content.blocks[block_idx - 1],
        format!("{prev}{current}"),
    );
    content.blocks.remove(block_idx);
}

fn plain_block(text: String) -> Block {
    Block::new(None, vec![TextSpan::plain(text)])
}

fn set_block_text(block: &mut Block, text: String) {
    block.spans = vec![TextSpan::plain(text)];
    block.justification = None;
}

fn drop_empty_blocks(content: &mut NodeContent) {
    content.blocks.retain(|block| !block_text(block).is_empty());
    if content.blocks.is_empty() {
        content.blocks.push(plain_block(String::new()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::Block;

    fn two_blocks(first: &str, second: &str) -> NodeContent {
        NodeContent::from_parts(
            vec![
                Block::new(None, vec![TextSpan::plain(first)]),
                Block::new(None, vec![TextSpan::plain(second)]),
            ],
            Vec::new(),
        )
    }

    #[test]
    fn collapsed_caret_inserts_text() {
        let mut svc = TextInputService::new(EditPolicy::Editable);
        let mut content = NodeContent::from_plain_text("hello");
        let outcome = svc
            .replace_text_in_range(
                &mut content,
                InputRange::new(5, 5),
                " world",
                EditGroup::Typing,
            )
            .unwrap();
        assert!(outcome.changed);
        assert_eq!(content.plain_text(), "hello world");
    }

    #[test]
    fn newline_splits_paragraph() {
        let mut svc = TextInputService::new(EditPolicy::Editable);
        let mut content = NodeContent::from_plain_text("ab");
        let _ = svc
            .replace_text_in_range(
                &mut content,
                InputRange::new(1, 1),
                "x\ny",
                EditGroup::Typing,
            )
            .unwrap();
        assert_eq!(content.blocks.len(), 2);
        assert_eq!(content.blocks[0].plain_text(), "ax");
        assert_eq!(content.blocks[1].plain_text(), "yb");
    }

    #[test]
    fn non_empty_range_overwrites_selection() {
        let mut svc = TextInputService::new(EditPolicy::Editable);
        let mut content = NodeContent::from_plain_text("hello world");
        let outcome = svc
            .replace_text_in_range(&mut content, InputRange::new(0, 5), "hi", EditGroup::Atomic)
            .unwrap();
        assert!(outcome.changed);
        assert_eq!(content.plain_text(), "hi world");
    }

    #[test]
    fn backspace_merges_block_at_start() {
        let mut svc = TextInputService::new(EditPolicy::Editable);
        let mut content = two_blocks("abc", "def");
        let outcome = svc.delete_at(&mut content, 3, true).unwrap();
        assert!(outcome.changed);
        assert_eq!(content.blocks.len(), 1);
        assert_eq!(content.plain_text(), "abcdef");
    }
}
