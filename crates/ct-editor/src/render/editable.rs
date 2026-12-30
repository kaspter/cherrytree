//! GPUI-facing editable pane wrapping a [`RichDocumentView`] with a real
//! [`InteractionPolicy::editable`] (or `viewer`) policy.
//!
//! This is the T9.3 editable counterpart of [`super::pane::ReadonlyPane`]. It
//! owns one view entity and exposes node switching, policy gating, command
//! dispatch, find/replace navigation, and the content/selection/link event
//! exits the shell (T9.5) wires back to the core document and status bar.
//!
//! Policy is enforced by gpui-rich itself: every command is dispatched through
//! [`dispatch_command`](RichDocumentView::dispatch_command) (user gated); the
//! programmatic dispatcher is intentionally never used here, so a read-only
//! node genuinely rejects edits, format, delete and paste commands instead of
//! being masked by a viewer that pretends to be editable.
//!
//! Clipboard: only the gpui-rich built-in Copy/Cut/Paste path and the
//! process-internal GPUI clipboard are used. No extra clipboard crate is pulled
//! in (B2 system clipboard stays `NOT VERIFIED`).

use ct_core::{Document as CoreDocument, NodeContent, NodeId};
use ct_format::LinkTarget as CoreLinkTarget;
use gpui_rich::gpui::view::ActiveTableContext;
use gpui_rich::gpui::view::{
    ActiveSearchState, ConfigChange, RichDocumentEvent, RichDocumentView, ThemeSource, ViewConfig,
    ViewConfigPatch,
};
use gpui_rich::gpui_kit::{App, AppContext, Context, Entity, Focusable, Subscription, Window};
use gpui_rich::model::block::{BlockId, ColumnSpec, Document as RichDocument, ListKind};
use gpui_rich::model::command::{
    CommandOutcome, InteractionPolicy, MarkKind, MoveDirection, MoveUnit, RichCommand,
};
use gpui_rich::model::inline::InlineObjectId;
use gpui_rich::model::navigation::{NavigationCommand, SearchOptions, SearchState};
use gpui_rich::model::selection::DocumentSelection;
use gpui_rich::model::style::{InlineStyle, LinkTarget, TextAlign};

use super::builder::build_document;
use crate::bridge::rich_to_core;

/// Closure invoked when the hosted document mutates.
///
/// Receives the current node id, the reconstructed [`NodeContent`], and the
/// pane context so the shell can write the content back to the core document
/// and mark it dirty.
type ContentHandler = Box<dyn FnMut(NodeId, NodeContent, &mut Context<EditablePane>) + 'static>;

/// Closure invoked when the caret/selection changes.
///
/// The tuple is a 1-based `(line, column)` projection, or `None` when the
/// selection is a table-cell grid that cannot be projected to a text caret.
type SelectionHandler =
    Box<dyn FnMut(Option<(usize, usize)>, &mut Context<EditablePane>) + 'static>;

/// Resolve the interaction policy for an editable flag.
///
/// `true` maps to the full editor preset; `false` maps to the read-only viewer
/// preset, which keeps selection/copy/links available but gates every edit.
fn policy_for(editable: bool) -> InteractionPolicy {
    if editable {
        InteractionPolicy::editable()
    } else {
        InteractionPolicy::viewer()
    }
}

/// Project a gpui-rich caret/selection onto a 1-based `(line, column)`.
///
/// Line is the 1-based top-level block index; column is the 1-based scalar
/// character column inside that block's inline text. Nested/table-cell
/// selections and positions that cannot be resolved return `None` rather than
/// panicking.
#[must_use]
fn project_selection(
    document: &RichDocument,
    selection: Option<&DocumentSelection>,
) -> Option<(usize, usize)> {
    let selection = selection?;
    let focus = match selection {
        DocumentSelection::Text { focus, .. } => focus,
        DocumentSelection::TableCells { .. } => return None,
    };
    let block_id = focus.top_level_block_id()?;
    let line = document.top_level_index(block_id)?;
    let block = document.find_block(block_id)?;
    let inline = block.kind().inline_content()?;
    let offset = focus.offset.min(inline.text.len());
    let column = inline.text[..offset].chars().count();
    Some((line + 1, column + 1))
}

/// Host pane that renders one CherryTree node as an editable rich document.
///
/// The underlying view is swapped wholesale via
/// [`replace_document`](RichDocumentView::replace_document) when the selected
/// node changes; the pane itself is not rebuilt.
pub struct EditablePane {
    view: Entity<RichDocumentView>,
    current_node: Option<NodeId>,
    editable: bool,
    content_handler: Option<ContentHandler>,
    selection_handler: Option<SelectionHandler>,
    content_subscription: Option<Subscription>,
    selection_subscription: Option<Subscription>,
    link_subscription: Option<Subscription>,
}

impl EditablePane {
    /// Build the pane for `node_id`; returns `None` when the node id does not
    /// exist in `document`.
    ///
    /// `editable` selects the initial policy: `true` builds an editor,
    /// `false` builds a read-only viewer. The policy can be switched later with
    /// [`Self::set_editable`].
    pub fn new(
        document: &CoreDocument,
        node_id: NodeId,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> Option<Self> {
        let snapshot = build_document(document, node_id)?;
        let view = cx.new(|cx| {
            let mut config = ViewConfig::default()
                .with_policy(policy_for(editable))
                .with_theme(ThemeSource::FollowApp);
            config.open_external_links = false;
            RichDocumentView::new_with_config(snapshot, config, cx)
        });
        Some(Self {
            view,
            current_node: Some(node_id),
            editable,
            content_handler: None,
            selection_handler: None,
            content_subscription: None,
            selection_subscription: None,
            link_subscription: None,
        })
    }

    /// Switch the hosted snapshot to another node.
    ///
    /// Returns `false` (and keeps the previous snapshot) when the node id is
    /// absent from the document. The active policy is re-applied to match the
    /// new node's editable state; stale callback crosstalk is prevented by
    /// gating content callbacks on the current node id.
    pub fn show_node(
        &mut self,
        document: &CoreDocument,
        node_id: NodeId,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(snapshot) = build_document(document, node_id) else {
            return false;
        };
        self.view
            .update(cx, |view, cx| view.replace_document(snapshot, cx));
        self.current_node = Some(node_id);
        self.set_editable(editable, cx);
        true
    }

    /// Switch the policy between editor and read-only viewer.
    ///
    /// A `viewer()` policy genuinely rejects edits, format, delete and paste;
    /// the host must not route around it through the programmatic dispatcher.
    pub fn set_editable(&mut self, editable: bool, cx: &mut Context<Self>) {
        if self.editable == editable {
            return;
        }
        self.editable = editable;
        let patch = ViewConfigPatch::new().with_policy(ConfigChange::Set(policy_for(editable)));
        self.view.update(cx, |view, cx| {
            view.configure(patch, cx);
        });
    }

    /// Whether the pane currently runs the editor policy.
    #[must_use]
    pub fn is_editable(&self) -> bool {
        self.editable
    }

    /// Give the underlying editor view keyboard focus.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.view.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    }

    /// Borrow the underlying rich document view.
    pub fn view(&self) -> &Entity<RichDocumentView> {
        &self.view
    }

    /// Dispatch a user-initiated [`RichCommand`] through gpui-rich middleware,
    /// policy checks and events.
    ///
    /// The programmatic dispatcher is never invoked here: a read-only policy
    /// must be a real permission boundary for this pane.
    pub fn dispatch_rich(
        &mut self,
        command: RichCommand,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.view
            .update(cx, |view, cx| view.dispatch_command(command, cx))
    }

    /// Dispatch a find/replace or navigation command.
    pub fn dispatch_navigation(
        &mut self,
        command: NavigationCommand,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.dispatch_rich(RichCommand::Navigation(command), cx)
    }

    /// Snapshot of the active search state (`query`, options, matches, active).
    #[must_use]
    pub fn search_state(&self, cx: &App) -> SearchState {
        self.view.read(cx).query(ActiveSearchState)
    }

    /// Compact `(active_index, match_count)` status for the find bar.
    ///
    /// `active_index` is the 0-based index reported by gpui-rich; `None` means
    /// no match is currently selected.
    #[must_use]
    pub fn search_status(&self, cx: &App) -> (Option<usize>, usize) {
        let state = self.search_state(cx);
        (state.active, state.matches.len())
    }

    /// Run a new find. The first match is selected in the requested direction;
    /// a backward search lands on the last match.
    pub fn find(
        &mut self,
        query: &str,
        case_sensitive: bool,
        regex: bool,
        backward: bool,
        cx: &mut Context<Self>,
    ) -> SearchState {
        let options = SearchOptions {
            case_sensitive,
            regex,
            visible_only: true,
        };
        self.dispatch_navigation(
            NavigationCommand::Find {
                query: query.to_owned(),
                options,
            },
            cx,
        );
        if backward {
            self.dispatch_navigation(NavigationCommand::FindPrevious, cx);
        }
        self.search_state(cx)
    }

    /// Advance to the next (or previous) match in the active search.
    pub fn find_next(&mut self, backward: bool, cx: &mut Context<Self>) -> SearchState {
        let command = if backward {
            NavigationCommand::FindPrevious
        } else {
            NavigationCommand::FindNext
        };
        self.dispatch_navigation(command, cx);
        self.search_state(cx)
    }

    /// Replace the currently active match.
    pub fn replace_current(&mut self, replacement: &str, cx: &mut Context<Self>) -> SearchState {
        self.dispatch_navigation(
            NavigationCommand::Replace {
                replacement: replacement.to_owned(),
            },
            cx,
        );
        self.search_state(cx)
    }

    /// Replace every match in the current document.
    pub fn replace_all(&mut self, replacement: &str, cx: &mut Context<Self>) -> SearchState {
        self.dispatch_navigation(
            NavigationCommand::ReplaceAll {
                replacement: replacement.to_owned(),
            },
            cx,
        );
        self.search_state(cx)
    }

    // --- Character format wrappers -----------------------------------------

    /// Toggle bold on the active selection/caret.
    pub fn format_bold(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ToggleMark(MarkKind::Bold), cx)
    }

    /// Toggle italic on the active selection/caret.
    pub fn format_italic(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ToggleMark(MarkKind::Italic), cx)
    }

    /// Toggle underline on the active selection/caret.
    pub fn format_underline(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ToggleMark(MarkKind::Underline), cx)
    }

    /// Toggle strikethrough on the active selection/caret.
    pub fn format_strikethrough(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ToggleMark(MarkKind::Strikethrough), cx)
    }

    /// Toggle inline code on the active selection/caret.
    pub fn format_inline_code(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ToggleMark(MarkKind::InlineCode), cx)
    }

    /// Clear all inline formatting on the active selection.
    pub fn clear_formatting(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ClearFormatting, cx)
    }

    /// Adjust the font size by `delta` (positive grows, negative shrinks).
    pub fn adjust_font_size(&mut self, delta: f32, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::AdjustFontSize(delta), cx)
    }

    // --- Table wrappers (M10) ----------------------------------------------

    /// Build the command for inserting a new table. Pure helper kept beside the
    /// dispatching wrapper so headless tests can assert the variant/fields.
    #[must_use]
    pub fn table_insert_command(rows: usize, columns: usize, with_header: bool) -> RichCommand {
        RichCommand::InsertTable {
            rows,
            columns,
            with_header,
        }
    }

    /// Insert a new `rows × columns` table; `with_header` adds a header row.
    ///
    /// Boundary values (zero rows/columns) are passed through to gpui-rich,
    /// which rejects or no-ops them; this layer never fabricates an `Executed`.
    pub fn table_insert(
        &mut self,
        rows: usize,
        columns: usize,
        with_header: bool,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.dispatch_rich(Self::table_insert_command(rows, columns, with_header), cx)
    }

    /// Block-level alias for [`Self::table_insert`].
    pub fn insert_table(
        &mut self,
        rows: usize,
        columns: usize,
        with_header: bool,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.table_insert(rows, columns, with_header, cx)
    }

    /// Insert a row after (`after = true`) or before (`false`) the active row.
    pub fn table_insert_row(&mut self, after: bool, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::InsertTableRow { after }, cx)
    }

    /// Delete the active row.
    pub fn table_delete_row(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::DeleteTableRow, cx)
    }

    /// Insert a column after (`after = true`) or before (`false`) the active column.
    pub fn table_insert_column(&mut self, after: bool, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::InsertTableColumn { after }, cx)
    }

    /// Delete the active column.
    pub fn table_delete_column(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::DeleteTableColumn, cx)
    }

    /// Replace the column width specs of the table identified by `table_id`.
    pub fn table_set_columns(
        &mut self,
        table_id: BlockId,
        columns: Vec<ColumnSpec>,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.dispatch_rich(RichCommand::SetTableColumns { table_id, columns }, cx)
    }

    /// Move the cell selection forward (`true`) or backward (`false`) in the grid.
    pub fn table_navigate_cell(&mut self, forward: bool, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::NavigateTableCell { forward }, cx)
    }

    /// Merge the selected rectangular range of cells.
    pub fn table_merge_cells(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::MergeTableCells, cx)
    }

    /// Split the active cell back into its constituent cells.
    pub fn table_split_cell(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::SplitTableCell, cx)
    }

    /// Read-only snapshot of the active table cell/grid selection, if any.
    #[must_use]
    pub fn active_table_context(&self, cx: &App) -> Option<ActiveTableContext> {
        self.view.read(cx).active_table_context()
    }

    // --- Code block wrappers (M10) -----------------------------------------

    /// Toggle a code block at the active block/caret.
    pub fn toggle_code_block(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ToggleCodeBlock, cx)
    }

    /// Set the language tag of the active code block; `None` clears it.
    pub fn set_code_block_language(
        &mut self,
        language: Option<&str>,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.dispatch_rich(
            RichCommand::SetCodeBlockLanguage(language.map(str::to_owned)),
            cx,
        )
    }

    /// Copy the contents of the code block identified by `block_id`.
    pub fn copy_code_block(&mut self, block_id: BlockId, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::CopyCodeBlock(block_id), cx)
    }

    /// Open the language picker for the code block identified by `block_id`.
    pub fn activate_code_block_language(
        &mut self,
        block_id: BlockId,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ActivateCodeBlockLanguage { block_id }, cx)
    }

    // --- List / checklist wrappers (M10) -----------------------------------

    /// Toggle the active block between plain paragraph and the given list kind.
    pub fn toggle_list(&mut self, kind: ListKind, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ToggleList(kind), cx)
    }

    /// Toggle the checklist box of the item identified by `block_id`.
    pub fn toggle_checklist_item(
        &mut self,
        block_id: BlockId,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ToggleChecklistItem(block_id), cx)
    }

    /// Increase the list/indent level of the active block.
    pub fn indent(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::Indent, cx)
    }

    /// Decrease the list/indent level of the active block.
    pub fn outdent(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::Outdent, cx)
    }

    // --- Object / link wrappers (M10) --------------------------------------

    /// Resize the inline image identified by `block_id`/`object_id` to the
    /// given point size dimensions.
    pub fn resize_inline_image(
        &mut self,
        block_id: BlockId,
        object_id: InlineObjectId,
        width_pt: f32,
        height_pt: f32,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.dispatch_rich(
            RichCommand::ResizeInlineImage {
                block_id,
                object_id,
                width_pt,
                height_pt,
            },
            cx,
        )
    }

    /// Attach a link to the active selection; `None` removes the link.
    pub fn set_link(
        &mut self,
        target: Option<LinkTarget>,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.dispatch_rich(RichCommand::SetLink(target), cx)
    }

    /// Open the given link href. External process dispatch remains gated by the
    /// shell; this only routes the activation through the user-gated command path.
    pub fn open_link(&mut self, url: String, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::OpenLink(url), cx)
    }

    /// Activate the smart chip identified by `block_id`/`object_id`.
    pub fn activate_smart_chip(
        &mut self,
        block_id: BlockId,
        object_id: InlineObjectId,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.dispatch_rich(
            RichCommand::ActivateSmartChip {
                block_id,
                object_id,
            },
            cx,
        )
    }

    // --- Block / paragraph wrappers (M10) ----------------------------------

    /// Set the active block's heading level; `None` demotes it to plain text.
    pub fn set_heading(&mut self, level: Option<u8>, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::SetHeading(level), cx)
    }

    /// Set the active paragraph's horizontal alignment.
    pub fn set_text_align(&mut self, align: TextAlign, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::SetTextAlign(align), cx)
    }

    /// Toggle the active block between blockquote and plain paragraph.
    pub fn toggle_blockquote(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ToggleBlockquote, cx)
    }

    /// Insert a soft line break at the caret without splitting the block.
    pub fn insert_soft_break(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::InsertSoftBreak, cx)
    }

    /// Split the active block at the caret into two sibling blocks.
    pub fn split_block(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::SplitBlock, cx)
    }

    /// Exit the current special block (list item, code block, quote, table cell)
    /// back to a plain paragraph.
    pub fn exit_block(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::ExitBlock, cx)
    }

    /// Insert a horizontal rule at the caret.
    pub fn insert_horizontal_rule(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::InsertHorizontalRule, cx)
    }

    /// Apply an inline style override to the active selection/caret.
    pub fn set_inline_style(
        &mut self,
        style: InlineStyle,
        cx: &mut Context<Self>,
    ) -> CommandOutcome {
        self.dispatch_rich(RichCommand::SetInlineStyle(style), cx)
    }

    /// Read-only count of top-level blocks in the hosted document.
    #[must_use]
    pub fn block_count(&self, cx: &App) -> usize {
        self.view.read(cx).document().blocks().len()
    }

    /// Read-only snapshot of the active interaction policy.
    #[must_use]
    pub fn policy(&self, cx: &App) -> InteractionPolicy {
        self.view.read(cx).policy()
    }

    // --- History / selection / clipboard wrappers ---------------------------

    /// Undo the last editor transaction.
    pub fn undo(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::Undo, cx)
    }

    /// Redo the last undone editor transaction.
    pub fn redo(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::Redo, cx)
    }

    /// Select the whole document body.
    pub fn select_all(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::SelectAll, cx)
    }

    /// Copy the active selection to the process-internal clipboard.
    pub fn copy(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.dispatch_rich(RichCommand::CopySelection, cx)
    }

    /// Cut the active selection: copy it, then delete the selection.
    ///
    /// Mirrors the gpui-rich built-in `Cut` action; a rejected/no-op copy
    /// leaves the selection untouched.
    pub fn cut(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        let outcome = self.copy(cx);
        if outcome == CommandOutcome::Executed {
            self.dispatch_rich(
                RichCommand::Delete {
                    direction: MoveDirection::Backward,
                    unit: MoveUnit::Grapheme,
                },
                cx,
            )
        } else {
            outcome
        }
    }

    /// Paste the process-internal clipboard at the caret.
    ///
    /// Reads the GPUI clipboard through the app context and routes the item
    /// through the gpui-rich paste command path. External-application clipboard
    /// round-trip stays `NOT VERIFIED` (B2).
    pub fn paste(&mut self, cx: &mut Context<Self>) -> CommandOutcome {
        self.view
            .update(cx, |view, cx| match cx.read_from_clipboard() {
                Some(item) => view.paste_clipboard_item(&item, false, cx),
                None => CommandOutcome::NoOp,
            })
    }

    // --- Event exits -------------------------------------------------------

    /// Register the content-changed callback.
    ///
    /// The handler fires only after a real mutation of the current editable
    /// node; read-only/viewer policy suppresses those mutations upstream. The
    /// reconstructed [`NodeContent`] is produced by [`rich_to_core`].
    pub fn on_content_changed<F>(&mut self, cx: &mut Context<Self>, handler: F)
    where
        F: FnMut(NodeId, NodeContent, &mut Context<Self>) + 'static,
    {
        self.content_handler = Some(Box::new(handler));
        let subscription = cx.subscribe(&self.view, |pane, _view, event, cx| {
            if let RichDocumentEvent::DocumentMutated { .. } = event {
                let Some(node_id) = pane.current_node else {
                    return;
                };
                let content = pane.view.read(cx).document();
                let content = rich_to_core(content);
                if let Some(handler) = pane.content_handler.as_mut() {
                    handler(node_id, content, cx);
                }
            }
        });
        self.content_subscription = Some(subscription);
    }

    /// Register the selection/caret-changed callback.
    ///
    /// The projected `(line, column)` is 1-based; `None` is reported for a
    /// table-cell selection that cannot be projected to a text caret.
    pub fn on_selection_changed<F>(&mut self, cx: &mut Context<Self>, handler: F)
    where
        F: FnMut(Option<(usize, usize)>, &mut Context<Self>) + 'static,
    {
        self.selection_handler = Some(Box::new(handler));
        let subscription = cx.subscribe(&self.view, |pane, _view, event, cx| {
            if let RichDocumentEvent::SelectionChanged { selection } = event {
                let document = pane.view.read(cx).document();
                let snapshot = project_selection(document, selection.as_deref());
                if let Some(handler) = pane.selection_handler.as_mut() {
                    handler(snapshot, cx);
                }
            }
        });
        self.selection_subscription = Some(subscription);
    }

    /// Register the link-activation callback.
    ///
    /// External links stay off (`open_external_links = false`); the raw href
    /// is parsed back into a structured [`CoreLinkTarget`] so the shell can
    /// dispatch webs / node / file / fold targets consistently with the
    /// read-only pane. Only the latest callback is held.
    pub fn on_link_activated<F>(&mut self, cx: &mut Context<Self>, mut handler: F)
    where
        F: FnMut(CoreLinkTarget, &mut Context<Self>) + 'static,
    {
        let subscription = cx.subscribe(&self.view, move |_pane, _view, event, cx| {
            if let RichDocumentEvent::LinkActivated { href } = event {
                let target = CoreLinkTarget::parse(href);
                handler(target, cx);
            }
        });
        self.link_subscription = Some(subscription);
    }
}

/// Register the gpui-rich default editor keybindings on the application keymap.
///
/// Binds arrow/selection, Home/End, Backspace/Delete/Enter/Tab,
/// Ctrl+A/C/X/V/Z/Y/B/I/E/U/Shift-X/`\\`, zoom and block-level commands under
/// the `"RichDocument"` key context. The host calls this once at startup;
/// `register_default_keybindings` re-registers the same bindings idempotently
/// per keymap context.
pub fn install_editor_keybindings(cx: &mut App) {
    gpui_rich::gpui::view::register_default_keybindings(cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::core_to_rich;
    use ct_core::{Block, NodeContent, TextSpan};
    use gpui_rich::model::selection::{Affinity, DocPos, DocumentSelection};

    fn two_paragraphs() -> RichDocument {
        let content = NodeContent::from_parts(
            vec![
                Block::new(None, vec![TextSpan::plain("hello")]),
                Block::new(None, vec![TextSpan::plain("world")]),
            ],
            Vec::new(),
        );
        core_to_rich(&content)
    }

    #[test]
    fn policy_matches_editable_flag() {
        assert!(policy_for(true).editing.enabled);
        assert!(!policy_for(false).editing.enabled);
    }

    #[test]
    fn projects_caret_to_one_based_line_column() {
        let doc = two_paragraphs();
        let first = doc.blocks()[0].id();
        let second = doc.blocks()[1].id();

        let caret = DocumentSelection::caret(DocPos::top_level(first, 2), Affinity::default());
        assert_eq!(project_selection(&doc, Some(&caret)), Some((1, 3)));

        let caret = DocumentSelection::caret(DocPos::top_level(second, 0), Affinity::default());
        assert_eq!(project_selection(&doc, Some(&caret)), Some((2, 1)));

        assert!(project_selection(&doc, None).is_none());
    }

    #[test]
    fn projection_never_panics_on_bad_offset() {
        let doc = two_paragraphs();
        let first = doc.blocks()[0].id();
        let caret = DocumentSelection::caret(DocPos::top_level(first, 999), Affinity::default());
        // Out-of-range offset clamps to the block end; no panic.
        let _ = project_selection(&doc, Some(&caret));
    }
}
