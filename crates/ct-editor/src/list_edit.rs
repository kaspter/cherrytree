//! List editing service (T5.5).
//!
//! Pure logic layer over [`ct_core::NodeContent`] for the three persisted list
//! kinds — bullet, numbered, todo — plus level indentation and number
//! renumbering, following the upstream plain-text prefix model (`ct_list.cc`).
//!
//! Spec: `docs/rust/spec/paragraph-list-edit.md` v1.0. This module deliberately
//! keeps no GPUI view, no transaction internals and no text buffer:
//!
//! * Selection, caret/IME and the click hit-test on the todo glyph belong to
//!   the T5.3 view layer; the service addresses lines by index.
//! * Undo/redo grouping (`Atomic` for list/indent/renumber/todo actions) and
//!   dirty marking are owned by the T5.2 transaction layer; this module only
//!   produces the change against [`NodeContent`]. `[T5.2-ALIGN]`
//! * The bridge owns core ↔ rich mapping; this module never constructs a
//!   gpui-rich document. `[T5.1-ALIGN]`
//!
//! v1 follows upstream: the list type/level/number are encoded in the line-head
//! text prefix; the IR stores no explicit list block type (spec §2.1, OBS-04).

use std::ops::Range;

use ct_core::{Block, NodeContent, SpanStyle, TextSpan};

/// Bullet glyph set (`ct_const.h:92` `charsListbul`).
pub const BULLET_CHARS: [char; 6] = ['•', '◇', '▪', '-', '→', '⇒'];
/// Todo glyph set (`ct_const.h:94` `charsTodo`), three-state cycle.
pub const TODO_CHARS: [char; 3] = ['☐', '☑', '☒'];
/// Number separator set (`ct_const.h:201` `CHARS_LISTNUM`).
pub const NUM_SEPARATORS: [char; 4] = ['.', ')', '-', '>'];
/// Leading spaces per indentation level (`ct_list.cc:151–156`).
pub const SPACES_PER_LEVEL: usize = 3;

/// Persisted list kind (upstream `CtListType`, `ct_types.h:65`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListType {
    /// Plain paragraph, no list prefix.
    None,
    /// Checkbox / todo item.
    Todo,
    /// Bulleted item.
    Bullet,
    /// Numbered item.
    Number,
}

/// Parsed list information for one paragraph (upstream `CtListInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListInfo {
    /// Resolved list kind.
    pub r#type: ListType,
    /// Sequence number; `-1` for bullet/todo (upstream convention).
    pub num_seq: i32,
    /// Indentation level, 0-based.
    pub level: u32,
    /// Index into the glyph/separator set; `-1` when not applicable.
    pub aux: i32,
    /// Paragraph start offset inside the owning node text (0 in the line
    /// model; retained for the bridge view layer).
    pub startoffs: usize,
}

impl ListInfo {
    /// A plain paragraph with no list prefix.
    #[must_use]
    pub fn none() -> Self {
        Self {
            r#type: ListType::None,
            num_seq: -1,
            level: 0,
            aux: -1,
            startoffs: 0,
        }
    }
}

/// Non-list line indentation configuration (spec §2.3, OBS-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndentConfig {
    /// Indent with spaces instead of a Tab (`spaces_instead_tabs`).
    pub spaces_instead_tabs: bool,
    /// Space count when `spaces_instead_tabs` is true (`tabs_width`).
    pub tabs_width: u32,
}

impl Default for IndentConfig {
    fn default() -> Self {
        Self {
            spaces_instead_tabs: false,
            tabs_width: 4,
        }
    }
}

impl IndentConfig {
    /// The indentation string inserted/removed on non-list lines.
    #[must_use]
    pub fn indent_str(&self) -> String {
        if self.spaces_instead_tabs {
            " ".repeat(self.tabs_width.max(1) as usize)
        } else {
            "\t".to_owned()
        }
    }
}

/// Failure outcome of a list edit action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListEditError {
    /// The node is read-only; insert/adjust/rotate/indent are refused.
    ReadOnly,
    /// A line index is outside the paragraph range.
    OutOfRange,
    /// Target line is not the list kind required by the action.
    InvalidList,
}

impl std::fmt::Display for ListEditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::ReadOnly => "list edit refused: node is read-only",
            Self::OutOfRange => "line index out of range",
            Self::InvalidList => "target line is not the required list kind",
        };
        f.write_str(message)
    }
}

impl std::error::Error for ListEditError {}

// ----------------------------------------------------------------------
// Line model (flatten / rebuild)
// ----------------------------------------------------------------------

/// One paragraph line: ordered styled runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) runs: Vec<TextSpan>,
}

impl Line {
    pub(crate) fn text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }
}

/// Flatten node content into ordered lines with their owning block index.
pub(crate) fn flatten(content: &NodeContent) -> (Vec<Line>, Vec<usize>) {
    let mut lines: Vec<Line> = Vec::new();
    let mut block_of_line: Vec<usize> = Vec::new();
    let mut current: Vec<TextSpan> = Vec::new();

    for (block_idx, block) in content.blocks.iter().enumerate() {
        for span in &block.spans {
            for (piece_idx, piece) in span.text.split('\n').enumerate() {
                if piece_idx > 0 {
                    lines.push(Line {
                        runs: std::mem::take(&mut current),
                    });
                    block_of_line.push(block_idx);
                }
                if !piece.is_empty() {
                    current.push(TextSpan::new(piece, span.style.clone()));
                }
            }
        }
        // Block boundary closes the current line.
        lines.push(Line {
            runs: std::mem::take(&mut current),
        });
        block_of_line.push(block_idx);
    }

    // Drop a trailing empty line produced by an empty final block, matching
    // upstream buffer semantics where a trailing newline is not a paragraph.
    if let Some(last) = lines.last()
        && last.runs.is_empty()
    {
        lines.pop();
        block_of_line.pop();
    }
    (lines, block_of_line)
}

/// Rebuild node content from lines, preserving block boundaries and styles.
pub(crate) fn rebuild(
    lines: &[Line],
    block_of_line: &[usize],
    content: &NodeContent,
) -> NodeContent {
    let mut blocks: Vec<Block> = Vec::new();
    let mut block_idx = 0;
    let mut block_runs: Vec<TextSpan> = Vec::new();
    let mut first_line = true;
    let referenced: std::collections::HashSet<usize> = block_of_line.iter().copied().collect();

    for (line_idx, line) in lines.iter().enumerate() {
        let target_block = block_of_line.get(line_idx).copied().unwrap_or(block_idx);
        while block_idx < target_block {
            if referenced.contains(&block_idx) {
                blocks.push(Block::new(
                    content.blocks.get(block_idx).and_then(|b| b.justification),
                    std::mem::take(&mut block_runs),
                ));
            }
            block_idx += 1;
            first_line = true;
        }
        if !first_line {
            // Newline separator between lines inside the same block.
            block_runs.push(TextSpan::new("\n", SpanStyle::default()));
        }
        block_runs.extend(line.runs.iter().cloned());
        first_line = false;
    }
    while block_idx < content.blocks.len() {
        if referenced.contains(&block_idx) {
            blocks.push(Block::new(
                content.blocks.get(block_idx).and_then(|b| b.justification),
                std::mem::take(&mut block_runs),
            ));
        }
        block_idx += 1;
    }
    if !block_runs.is_empty() {
        blocks.push(Block::new(
            content.blocks.last().and_then(|b| b.justification),
            block_runs,
        ));
    }

    NodeContent {
        blocks,
        anchors: content.anchors.clone(),
    }
}

// ----------------------------------------------------------------------
// Pure prefix parsing and rendering
// ----------------------------------------------------------------------

/// Plain paragraph info carrying the accumulated indent level (used for
/// multiline continuation lines that belong to a preceding list item).
fn plain_info(level: u32) -> ListInfo {
    ListInfo {
        r#type: ListType::None,
        num_seq: -1,
        level,
        aux: -1,
        startoffs: 0,
    }
}

/// Parse the list prefix of a plain line text (`list_get_number_n_level`).
#[must_use]
pub fn parse_list_info(text: &str) -> ListInfo {
    let mut chars = text.chars().peekable();
    let mut level: u32 = 0;

    while let Some(ch) = chars.peek().copied() {
        if let Some(idx) = BULLET_CHARS.iter().position(|b| *b == ch) {
            chars.next();
            if chars.next() == Some(' ') {
                return ListInfo {
                    r#type: ListType::Bullet,
                    num_seq: -1,
                    level,
                    aux: idx as i32,
                    startoffs: 0,
                };
            }
            return plain_info(level);
        }
        if let Some(idx) = TODO_CHARS.iter().position(|t| *t == ch) {
            chars.next();
            if chars.next() == Some(' ') {
                return ListInfo {
                    r#type: ListType::Todo,
                    num_seq: -1,
                    level,
                    aux: idx as i32,
                    startoffs: 0,
                };
            }
            return plain_info(level);
        }
        if ch == ' ' {
            let ahead: String = chars.by_ref().take(SPACES_PER_LEVEL).collect();
            if ahead.len() == SPACES_PER_LEVEL && ahead.chars().all(|c| c == ' ') {
                level += 1;
                continue;
            }
            return plain_info(level);
        }
        if ch.is_ascii_digit() && ch != '0' {
            let mut digits = String::new();
            digits.push(ch);
            chars.next();
            while let Some(d) = chars.peek().copied() {
                if d.is_ascii_digit() {
                    digits.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            let Some(sep) = chars.peek().copied() else {
                return plain_info(level);
            };
            let Some(aux) = NUM_SEPARATORS.iter().position(|s| *s == sep) else {
                return plain_info(level);
            };
            chars.next();
            if chars.next() == Some(' ') {
                let num_seq = digits.parse::<i32>().unwrap_or(-1);
                return ListInfo {
                    r#type: ListType::Number,
                    num_seq,
                    level,
                    aux: aux as i32,
                    startoffs: 0,
                };
            }
            return plain_info(level);
        }
        return plain_info(level);
    }
    plain_info(level)
}

/// Leading prefix character count for a parsed item (`get_leading_chars_num`).
#[must_use]
pub fn leading_chars_num(r#type: ListType, num_seq: i32) -> usize {
    match r#type {
        ListType::Number => num_seq.to_string().chars().count() + 2,
        ListType::Bullet | ListType::Todo => 2,
        ListType::None => 0,
    }
}

/// Bullet glyph for a level, recomputed from the old glyph offset
/// (`list_change_level` bullet branch).
fn bullet_aux(old_aux: i32, old_level: u32, new_level: u32) -> usize {
    let offset = old_aux - (old_level as i32).rem_euclid(BULLET_CHARS.len() as i32);
    let next = (new_level as i32 + offset).rem_euclid(BULLET_CHARS.len() as i32);
    next as usize
}

/// Number separator index for a level, recomputed from the old separator.
fn separator_aux(old_aux: i32, old_level: u32, new_level: u32) -> usize {
    let offset = old_aux - (old_level as i32).rem_euclid(NUM_SEPARATORS.len() as i32);
    let next = (new_level as i32 + offset).rem_euclid(NUM_SEPARATORS.len() as i32);
    next as usize
}

/// Render a numbered prefix for `num` at `level` with separator `aux`.
fn number_prefix(num: i32, aux: usize) -> String {
    format!("{}{} ", num, NUM_SEPARATORS[aux % NUM_SEPARATORS.len()])
}

/// Remove the list prefix (level spaces + marker) from a plain line text.
pub(crate) fn strip_prefix(text: &str, info: &ListInfo) -> String {
    let mut rest = text;
    for _ in 0..info.level {
        rest = rest.strip_prefix("   ").unwrap_or(rest);
    }
    let marker = leading_chars_num(info.r#type, info.num_seq);
    rest.chars().skip(marker).collect()
}

/// Strip the list prefix from a line's styled runs, preserving the remaining
/// body runs and their character formatting (spec §3.2, L-01).
pub(crate) fn strip_body_runs(line: &Line, info: &ListInfo) -> Vec<TextSpan> {
    let mut drop =
        info.level as usize * SPACES_PER_LEVEL + leading_chars_num(info.r#type, info.num_seq);
    let mut body: Vec<TextSpan> = Vec::new();
    for run in &line.runs {
        if drop == 0 {
            body.push(run.clone());
            continue;
        }
        let run_len = run.text.chars().count();
        if run_len <= drop {
            drop -= run_len;
        } else {
            let rest: String = run.text.chars().skip(drop).collect();
            body.push(TextSpan::new(rest, run.style.clone()));
            drop = 0;
        }
    }
    body
}

/// Compose a new prefix span with the kept body runs.
pub(crate) fn compose(prefix: String, body: Vec<TextSpan>) -> Vec<TextSpan> {
    let mut runs = Vec::new();
    if !prefix.is_empty() {
        let style = body
            .first()
            .map(|run| run.style.clone())
            .unwrap_or_default();
        runs.push(TextSpan::new(prefix, style));
    }
    runs.extend(body);
    runs
}

/// Render the full line-head prefix (level spaces + marker) for a new item.
pub(crate) fn render_prefix(r#type: ListType, level: u32, num_seq: i32, aux: i32) -> String {
    let spaces = "   ".repeat(level as usize);
    let marker = match r#type {
        ListType::Bullet => {
            let idx = (aux.rem_euclid(BULLET_CHARS.len() as i32)) as usize;
            format!("{} ", BULLET_CHARS[idx])
        }
        ListType::Todo => {
            let idx = (aux.rem_euclid(TODO_CHARS.len() as i32)) as usize;
            format!("{} ", TODO_CHARS[idx])
        }
        ListType::Number => number_prefix(num_seq, aux as usize),
        ListType::None => String::new(),
    };
    format!("{spaces}{marker}")
}

// ----------------------------------------------------------------------
// Service
// ----------------------------------------------------------------------

/// List / paragraph indentation edit service bound to one node's read-only
/// gate (spec §10). The service mutates [`NodeContent`] in place; transaction
/// grouping, dirty marking and view refresh are applied by the T5.2/action
/// layer. `[T5.2-ALIGN]`
#[derive(Debug, Clone, Copy)]
pub struct ListEditService {
    readonly: bool,
    config: IndentConfig,
}

impl Default for ListEditService {
    fn default() -> Self {
        Self::new(false, IndentConfig::default())
    }
}

impl ListEditService {
    /// Create the service. `readonly` comes from the bridge/node state; this
    /// module does not query the node itself. `config` carries the non-list
    /// indentation preference. `[T5.1-ALIGN]`
    #[must_use]
    pub fn new(readonly: bool, config: IndentConfig) -> Self {
        Self { readonly, config }
    }

    /// Parse the list info of the line at `index`.
    #[must_use]
    pub fn list_info_at(&self, content: &NodeContent, index: usize) -> Option<ListInfo> {
        let (lines, _) = flatten(content);
        let line = lines.get(index)?;
        Some(parse_list_info(&line.text()))
    }

    /// Toggle the paragraphs in `range` to `target` (spec §3.1).
    ///
    /// Re-triggering the same kind removes the prefix (exits the list); a
    /// different kind replaces the old prefix; plain paragraphs receive the
    /// new prefix at level 0. Returns `Ok(true)` when anything changed.
    pub fn toggle_list(
        &self,
        content: &mut NodeContent,
        range: Range<usize>,
        target: ListType,
    ) -> Result<bool, ListEditError> {
        self.check_writable()?;
        let (mut lines, block_of_line) = flatten(content);
        self.require_range(&lines, &range)?;

        // Level → running counter for numbered items inside this toggle pass.
        let mut num_stack: Vec<(u32, i32)> = Vec::new();
        let mut changed = false;

        for index in range {
            let Some(line) = lines.get_mut(index) else {
                return Err(ListEditError::OutOfRange);
            };
            let text = line.text();
            let info = parse_list_info(&text);

            let body_runs = strip_body_runs(line, &info);
            if info.r#type == target {
                // Re-trigger: exit the list, keeping body runs and formatting.
                line.runs = body_runs;
                changed = true;
                continue;
            }

            let level = info.level;
            let prefix = match target {
                ListType::None => String::new(),
                ListType::Bullet => {
                    let aux = (level as usize).rem_euclid(BULLET_CHARS.len());
                    render_prefix(ListType::Bullet, level, -1, aux as i32)
                }
                ListType::Todo => render_prefix(ListType::Todo, level, -1, 0),
                ListType::Number => {
                    let num = next_number(&mut num_stack, level);
                    let aux = if info.r#type == ListType::Number {
                        info.aux
                    } else {
                        0
                    };
                    render_prefix(ListType::Number, level, num, aux)
                }
            };
            line.runs = compose(prefix, body_runs);
            changed = true;
        }

        if changed {
            *content = rebuild(&lines, &block_of_line, content);
        }
        Ok(changed)
    }

    /// Indent / outdent the selected paragraphs (spec §4).
    ///
    /// List items change level and renumber; non-list lines add/remove the
    /// configured indent string. Returns `Ok(false)` when no line could be
    /// processed.
    pub fn selection_indent(
        &self,
        content: &mut NodeContent,
        range: Range<usize>,
        increase: bool,
    ) -> Result<bool, ListEditError> {
        self.check_writable()?;
        let (mut lines, block_of_line) = flatten(content);
        self.require_range(&lines, &range)?;
        let start = range.start;

        let mut list_indices: Vec<usize> = Vec::new();
        let mut plain_indices: Vec<usize> = Vec::new();
        let mut orig_number: Vec<(usize, ListInfo)> = Vec::new();
        for index in range {
            let Some(line) = lines.get(index) else {
                return Err(ListEditError::OutOfRange);
            };
            let info = parse_list_info(&line.text());
            let plain = info.r#type == ListType::None
                && (info.level == 0 || has_leading_leftover(&line.text(), info.level));
            if plain {
                plain_indices.push(index);
            } else if increase || info.level > 0 {
                list_indices.push(index);
                if info.r#type == ListType::Number {
                    orig_number.push((index, info));
                }
            }
        }

        if list_indices.is_empty() && plain_indices.is_empty() {
            return Ok(false);
        }

        // Last numbered sequence at each level before the selection, used to
        // continue an outer list when a moved item rejoins its level.
        let mut last_num: Vec<(u32, i32)> = Vec::new();
        for line in lines.iter().take(start) {
            let info = parse_list_info(&line.text());
            if info.r#type == ListType::Number {
                set_last(&mut last_num, info.level, info.num_seq);
            }
        }

        // Level change; moved numbered items continue the sequence at their
        // target level (`get_prev_list_info_on_level`, ct_list.cc:506-515).
        let mut changed_target: Vec<(usize, u32)> = Vec::new();
        for &index in &list_indices {
            let line = &mut lines[index];
            let text = line.text();
            let info = parse_list_info(&text);
            let new_level = if increase {
                info.level + 1
            } else {
                info.level.saturating_sub(1)
            };
            let body_runs = strip_body_runs(line, &info);
            if info.r#type == ListType::None {
                // Multiline continuation: keep the indented body, shift the
                // level spaces only (no marker).
                let prefix = "   ".repeat(new_level as usize);
                line.runs = compose(prefix, body_runs);
                continue;
            }
            let (r#type, num, aux) = match info.r#type {
                ListType::Bullet => {
                    let new_aux = bullet_aux(info.aux, info.level, new_level);
                    (ListType::Bullet, -1, new_aux as i32)
                }
                ListType::Todo => (ListType::Todo, -1, info.aux),
                ListType::Number => {
                    let new_aux = separator_aux(info.aux, info.level, new_level);
                    let prev = last_at(&last_num, new_level);
                    let num = prev + 1;
                    set_last(&mut last_num, new_level, num);
                    changed_target.push((index, new_level));
                    (ListType::Number, num, new_aux as i32)
                }
                ListType::None => continue,
            };
            let prefix = render_prefix(r#type, new_level, num, aux);
            line.runs = compose(prefix, body_runs);
        }

        // Original level: surviving numbered siblings keep the outer
        // sequence, starting from the preceding same-level sibling + 1. A
        // lower-level or blank line ends the section scan (see `renumber`).
        let mut old_levels: Vec<u32> = orig_number.iter().map(|(_, info)| info.level).collect();
        old_levels.sort_unstable();
        old_levels.dedup();
        for level in old_levels {
            let preceding = last_at(&last_num, level);
            renumber(&mut lines, start, preceding + 1, level);
        }

        // Target level: outside following siblings continue after the last
        // moved item's new sequence.
        let mut target_levels: Vec<u32> = Vec::new();
        for &(_, level) in &changed_target {
            if !target_levels.contains(&level) {
                target_levels.push(level);
            }
        }
        for level in target_levels {
            let last = changed_target
                .iter()
                .filter(|(_, lvl)| *lvl == level)
                .map(|(idx, _)| *idx)
                .max()
                .unwrap_or(0);
            let start = last_at(&last_num, level) + 1;
            renumber(&mut lines, last + 1, start, level);
        }

        let indent_str = self.config.indent_str();
        for &index in &plain_indices {
            let line = &mut lines[index];
            let text = line.text();
            if increase {
                let style = first_style(&line.runs);
                line.runs = vec![TextSpan::new(format!("{indent_str}{text}"), style)];
            } else if let Some(rest) = text.strip_prefix(indent_str.as_str()) {
                line.runs = vec![TextSpan::new(rest, first_style(&line.runs))];
            }
        }

        *content = rebuild(&lines, &block_of_line, content);
        Ok(true)
    }

    /// Rotate the todo glyph on the line at `index` through `☐ → ☑ → ☒ → ☐`.
    ///
    /// The anti-double-click timestamp guard lives in the view layer
    /// (spec §7, OBS-03); this service performs one symbol step per call.
    pub fn todo_rotate(
        &self,
        content: &mut NodeContent,
        index: usize,
    ) -> Result<bool, ListEditError> {
        self.check_writable()?;
        let (mut lines, block_of_line) = flatten(content);
        let Some(line) = lines.get_mut(index) else {
            return Err(ListEditError::OutOfRange);
        };
        let text = line.text();
        let info = parse_list_info(&text);
        if info.r#type != ListType::Todo {
            return Err(ListEditError::InvalidList);
        }
        let current = info.aux.rem_euclid(TODO_CHARS.len() as i32) as usize;
        let next = (current + 1) % TODO_CHARS.len();
        let body_runs = strip_body_runs(line, &info);
        let prefix = render_prefix(ListType::Todo, info.level, -1, next as i32);
        line.runs = compose(prefix, body_runs);
        *content = rebuild(&lines, &block_of_line, content);
        Ok(true)
    }

    /// Renumber following numbered items at `level` from line `from` starting
    /// at `start` (spec §5). Internal text rewrite; the action itself still
    /// enters one `Atomic` transaction step on the T5.2 side. `[T5.2-ALIGN]`
    pub fn renumber_following(
        &self,
        content: &mut NodeContent,
        from: usize,
        start: i32,
        level: u32,
    ) -> Result<(), ListEditError> {
        self.check_writable()?;
        let (mut lines, block_of_line) = flatten(content);
        if from > lines.len() {
            return Err(ListEditError::OutOfRange);
        }
        renumber(&mut lines, from, start, level);
        *content = rebuild(&lines, &block_of_line, content);
        Ok(())
    }

    /// Paragraph-level indent / outdent for non-list lines (spec §1.1).
    pub fn indent_paragraph(
        &self,
        content: &mut NodeContent,
        range: Range<usize>,
        increase: bool,
    ) -> Result<bool, ListEditError> {
        self.check_writable()?;
        let (mut lines, block_of_line) = flatten(content);
        self.require_range(&lines, &range)?;
        let indent_str = self.config.indent_str();
        let mut changed = false;

        for index in range {
            let Some(line) = lines.get_mut(index) else {
                return Err(ListEditError::OutOfRange);
            };
            let text = line.text();
            let info = parse_list_info(&text);
            if info.r#type != ListType::None {
                continue;
            }
            if increase {
                let style = first_style(&line.runs);
                line.runs = vec![TextSpan::new(format!("{indent_str}{text}"), style)];
                changed = true;
            } else if let Some(rest) = text.strip_prefix(indent_str.as_str()) {
                line.runs = vec![TextSpan::new(rest, first_style(&line.runs))];
                changed = true;
            }
        }

        if changed {
            *content = rebuild(&lines, &block_of_line, content);
        }
        Ok(changed)
    }

    fn check_writable(&self) -> Result<(), ListEditError> {
        if self.readonly {
            Err(ListEditError::ReadOnly)
        } else {
            Ok(())
        }
    }

    fn require_range(&self, lines: &[Line], range: &Range<usize>) -> Result<(), ListEditError> {
        if range.start > range.end || range.end > lines.len() {
            Err(ListEditError::OutOfRange)
        } else {
            Ok(())
        }
    }
}

// ----------------------------------------------------------------------
// Internal helpers
// ----------------------------------------------------------------------

pub(crate) fn first_style(runs: &[TextSpan]) -> SpanStyle {
    runs.first()
        .map(|run| run.style.clone())
        .unwrap_or_default()
}

/// A None line whose level-aligned head still leaves a leading space carries
/// a plain (non-list) indent rather than a multiline continuation body.
fn has_leading_leftover(text: &str, level: u32) -> bool {
    let mut chars = text.chars();
    for _ in 0..level {
        chars.by_ref().take(SPACES_PER_LEVEL).for_each(drop);
    }
    chars.next() == Some(' ')
}

/// Last assigned number at `level` in a level/number stack (0 when absent).
fn last_at(stack: &[(u32, i32)], level: u32) -> i32 {
    stack
        .iter()
        .rev()
        .find(|(lvl, _)| *lvl == level)
        .map(|(_, num)| *num)
        .unwrap_or(0)
}

/// Record `num` as the last assigned number at `level`.
fn set_last(stack: &mut Vec<(u32, i32)>, level: u32, num: i32) {
    if let Some(entry) = stack.iter_mut().find(|(lvl, _)| *lvl == level) {
        *entry = (level, num);
    } else {
        stack.push((level, num));
    }
}

/// Next numbered sequence for `level` inside a toggle pass (upstream
/// `leading_num_count` level stack).
fn next_number(stack: &mut Vec<(u32, i32)>, level: u32) -> i32 {
    while let Some(&(last_level, _)) = stack.last() {
        if last_level < level {
            break;
        }
        if last_level == level {
            let Some(last) = stack.last_mut() else {
                break;
            };
            last.1 += 1;
            return last.1;
        }
        stack.pop();
    }
    stack.push((level, 1));
    1
}

/// Renumber following numbered items at `level` from line `from`
/// (`renumber_following_numbered_items`). Stops at a lower level or a
/// non-numbered line; blank/separated sections break independently.
pub(crate) fn renumber(lines: &mut [Line], from: usize, start: i32, level: u32) {
    let mut curr = start;
    for line in lines.iter_mut().skip(from) {
        let info = parse_list_info(&line.text());
        match info.r#type {
            ListType::Number if info.level == level => {
                let body = strip_body_runs(line, &info);
                let prefix = render_prefix(ListType::Number, info.level, curr, info.aux);
                line.runs = compose(prefix, body);
                curr += 1;
            }
            ListType::Number | ListType::Bullet | ListType::Todo if info.level < level => break,
            ListType::None => {
                // Blank line separates independent numbered sections; an
                // indented continuation line belongs to the previous item.
                if line.text().trim().is_empty() {
                    break;
                }
                continue;
            }
            _ => continue,
        }
    }
}
