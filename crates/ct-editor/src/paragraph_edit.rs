//! Paragraph break / continuation callbacks (T5.5).
//!
//! Pure logic layer for the Enter and Shift+Enter continuations listed in
//! spec §6. The actual keystroke routing, caret placement and IME are owned
//! by the T5.3 input layer; this module provides the list-aware continuation
//! semantics called from that path. `[T5.3-ALIGN]`
//!
//! * Enter on a non-empty list item continues the same list at the same level;
//!   a numbered item's sequence increments.
//! * Enter on an empty list item exits the list (level 0) or demotes one
//!   level; the following numbered siblings are renumbered.
//! * Shift+Enter inserts an indented continuation line without a new marker.
//!
//! The transaction boundary is owned by T5.2; these methods only produce the
//! change against [`NodeContent`]. `[T5.2-ALIGN]`

use ct_core::{NodeContent, TextSpan};

use crate::list_edit::{
    Line, ListEditError, ListType, compose, first_style, flatten, parse_list_info, rebuild,
    render_prefix, renumber, strip_body_runs, strip_prefix,
};

/// Paragraph break service bound to one node's read-only gate.
#[derive(Debug, Clone, Copy, Default)]
pub struct ParagraphEditService {
    readonly: bool,
}

impl ParagraphEditService {
    /// Create the service. `readonly` comes from the bridge/node state.
    #[must_use]
    pub fn new(readonly: bool) -> Self {
        Self { readonly }
    }

    /// Enter pressed on the line at `index` (spec §6.1).
    ///
    /// Returns the index of the newly inserted continuation line, or `Ok(None)`
    /// when the line is a plain paragraph (non-list indentation inheritance
    /// follows `auto_indent`, deferred to T5.3 / OBS-01).
    pub fn on_enter(
        &self,
        content: &mut NodeContent,
        index: usize,
    ) -> Result<Option<usize>, ListEditError> {
        if self.readonly {
            return Err(ListEditError::ReadOnly);
        }
        let (mut lines, mut block_of_line) = flatten(content);
        let Some(line) = lines.get_mut(index) else {
            return Err(ListEditError::OutOfRange);
        };
        let text = line.text();
        let info = parse_list_info(&text);
        let body = strip_prefix(&text, &info);
        let style = first_style(&line.runs);

        match info.r#type {
            ListType::None => Ok(None),
            ListType::Bullet | ListType::Todo => {
                if body.is_empty() {
                    // Empty item exit (ct_text_view.cc:649-661): keep the
                    // paragraph. Level 0 strips the marker to a plain line; a
                    // nested item demotes one level before marker removal.
                    let body_runs = strip_body_runs(line, &info);
                    let demoted = info.level.saturating_sub(1);
                    let prefix = "   ".repeat(demoted as usize);
                    line.runs = compose(prefix, body_runs);
                    *content = rebuild(&lines, &block_of_line, content);
                    Ok(None)
                } else {
                    let prefix = render_prefix(info.r#type, info.level, -1, info.aux);
                    lines.insert(
                        index + 1,
                        Line {
                            runs: vec![TextSpan::new(prefix, style.clone())],
                        },
                    );
                    block_of_line.insert(index + 1, block_of_line.get(index).copied().unwrap_or(0));
                    *content = rebuild(&lines, &block_of_line, content);
                    Ok(Some(index + 1))
                }
            }
            ListType::Number => {
                if body.is_empty() {
                    // Empty numbered item exit: keep the paragraph, demote a
                    // nested item, then renumber following siblings at the
                    // original level (spec §6.1).
                    let body_runs = strip_body_runs(line, &info);
                    let demoted = info.level.saturating_sub(1);
                    let prefix = "   ".repeat(demoted as usize);
                    line.runs = compose(prefix, body_runs);
                    renumber(&mut lines, index + 1, info.num_seq, info.level);
                    *content = rebuild(&lines, &block_of_line, content);
                    Ok(None)
                } else {
                    let new_num = info.num_seq + 1;
                    let prefix = render_prefix(ListType::Number, info.level, new_num, info.aux);
                    lines.insert(
                        index + 1,
                        Line {
                            runs: vec![TextSpan::new(prefix, style.clone())],
                        },
                    );
                    block_of_line.insert(index + 1, block_of_line.get(index).copied().unwrap_or(0));
                    renumber(&mut lines, index + 2, new_num + 1, info.level);
                    *content = rebuild(&lines, &block_of_line, content);
                    Ok(Some(index + 1))
                }
            }
        }
    }

    /// Shift+Enter on the line at `index` (spec §6.2): an indented continuation
    /// line with no list marker. Returns the new continuation line index.
    pub fn on_soft_break(
        &self,
        content: &mut NodeContent,
        index: usize,
    ) -> Result<Option<usize>, ListEditError> {
        if self.readonly {
            return Err(ListEditError::ReadOnly);
        }
        let (mut lines, mut block_of_line) = flatten(content);
        let Some(line) = lines.get(index) else {
            return Err(ListEditError::OutOfRange);
        };
        let info = parse_list_info(&line.text());
        let continuation = "   ".repeat(info.level as usize + 1);
        let style = first_style(&line.runs);
        lines.insert(
            index + 1,
            Line {
                runs: vec![TextSpan::new(continuation, style)],
            },
        );
        block_of_line.insert(index + 1, block_of_line.get(index).copied().unwrap_or(0));
        *content = rebuild(&lines, &block_of_line, content);
        Ok(Some(index + 1))
    }
}
