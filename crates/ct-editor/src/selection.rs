//! Selection model: caret / range / cross-block mixed selection (spec §2.1).
//!
//! Positions address a block by its index in [`NodeContent::blocks`] plus a
//! block-local scalar offset. The anchor and focus are kept separate; a
//! collapsed selection is a caret. Mixed (cross-block) selections are marked
//! by [`TextSelection::is_cross_block`]; uniform single-block selections stay
//! in one block.

use ct_core::NodeContent;

/// Visual caret placement at a soft line-wrap or block boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Affinity {
    /// Belongs to the line/block above.
    Upstream,
    /// Belongs to the line/block below (default).
    #[default]
    Downstream,
}

/// A logical position inside the node content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocPos {
    /// Block index into [`NodeContent::blocks`].
    pub block: usize,
    /// Scalar offset within the block.
    pub offset: usize,
}

impl DocPos {
    /// Create a position.
    #[must_use]
    pub fn new(block: usize, offset: usize) -> Self {
        Self { block, offset }
    }
}

/// Active text selection: anchor (fixed end) and focus (moving end) with affinity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSelection {
    /// Fixed selection end.
    pub anchor: DocPos,
    /// Moving selection end.
    pub focus: DocPos,
    /// Boundary affinity at wrap/block edges.
    pub affinity: Affinity,
}

impl TextSelection {
    /// Build a collapsed caret at `pos`.
    #[must_use]
    pub fn caret(pos: DocPos, affinity: Affinity) -> Self {
        Self {
            anchor: pos,
            focus: pos,
            affinity,
        }
    }

    /// Build a range between two positions; anchor/focus are stored as given.
    #[must_use]
    pub fn range(anchor: DocPos, focus: DocPos, affinity: Affinity) -> Self {
        Self {
            anchor,
            focus,
            affinity,
        }
    }

    /// Whether the selection covers no character (caret).
    #[must_use]
    pub fn is_collapsed(&self) -> bool {
        self.anchor == self.focus
    }

    /// Whether the selection spans more than one block (mixed selection).
    #[must_use]
    pub fn is_cross_block(&self) -> bool {
        self.anchor.block != self.focus.block
    }

    /// The earlier position in block/offset order.
    #[must_use]
    pub fn min_pos(&self) -> DocPos {
        if self.anchor.block < self.focus.block
            || (self.anchor.block == self.focus.block && self.anchor.offset <= self.focus.offset)
        {
            self.anchor
        } else {
            self.focus
        }
    }

    /// The later position in block/offset order.
    #[must_use]
    pub fn max_pos(&self) -> DocPos {
        if self.anchor.block > self.focus.block
            || (self.anchor.block == self.focus.block && self.anchor.offset >= self.focus.offset)
        {
            self.anchor
        } else {
            self.focus
        }
    }

    /// Whether `pos` lies inside the selection bounds (endpoints included).
    #[must_use]
    pub fn contains(&self, pos: DocPos) -> bool {
        let min = self.min_pos();
        let max = self.max_pos();
        (pos.block > min.block || (pos.block == min.block && pos.offset >= min.offset))
            && (pos.block < max.block || (pos.block == max.block && pos.offset <= max.offset))
    }
}

/// Resolve a global scalar offset to a block-local position.
///
/// Returns `None` when the offset exceeds the node text length or the node has
/// no blocks. An offset at the very end maps to the last block's end.
#[must_use]
pub fn resolve_pos(content: &NodeContent, global: usize) -> Option<DocPos> {
    let mut seen = 0usize;
    for (block_idx, block) in content.blocks.iter().enumerate() {
        let len = block.plain_text().chars().count();
        if global < seen + len || (block_idx + 1 == content.blocks.len() && global == seen + len) {
            return Some(DocPos::new(block_idx, global.saturating_sub(seen)));
        }
        seen += len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{Block, NodeContent, TextSpan};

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
    fn caret_is_collapsed_and_uniform() {
        let sel = TextSelection::caret(DocPos::new(0, 3), Affinity::Downstream);
        assert!(sel.is_collapsed());
        assert!(!sel.is_cross_block());
        assert_eq!(sel.min_pos(), sel.focus);
    }

    #[test]
    fn range_keeps_anchor_focus_and_marks_mixed() {
        let anchor = DocPos::new(1, 2);
        let focus = DocPos::new(0, 4);
        let sel = TextSelection::range(anchor, focus, Affinity::Upstream);
        assert!(!sel.is_collapsed());
        assert!(sel.is_cross_block());
        assert_eq!(sel.min_pos(), focus);
        assert_eq!(sel.max_pos(), anchor);
        assert_eq!(sel.anchor, anchor);
        assert_eq!(sel.focus, focus);
    }

    #[test]
    fn resolve_pos_finds_block_and_local_offset() {
        let content = two_blocks("alpha", "beta");
        assert_eq!(resolve_pos(&content, 0), Some(DocPos::new(0, 0)));
        assert_eq!(resolve_pos(&content, 5), Some(DocPos::new(1, 0)));
        assert_eq!(resolve_pos(&content, 8), Some(DocPos::new(1, 3)));
        assert_eq!(resolve_pos(&content, 9), Some(DocPos::new(1, 4)));
        assert_eq!(resolve_pos(&content, 10), None);
    }
}
