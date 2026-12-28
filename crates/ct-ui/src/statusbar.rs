//! Status bar content model and window header title (spec §2, §3).
//!
//! Display-free: the module composes the node information text from the
//! [`Document`] model, formats cursor position and timestamps, and projects
//! the hierarchical header title. Rendering attaches behind the T4.1 shell
//! status bar / header slots later.

use ct_core::{Document, NodeData, NodeId, PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX};
use ct_storage::config::ConfigFile;

use crate::i18n::I18n;

/// Default timestamp format (config-keys §3.3, `TIMESTAMP_FORMAT_DEFAULT`).
pub const DEFAULT_TIMESTAMP_FORMAT: &str = "%Y/%m/%d - %H:%M";

/// Shell configuration snapshot consumed by the status bar / header.
///
/// Read from `config.cfg` by [`Self::from_file`]; missing keys fall back to
/// the Linux GA defaults. The shell never writes the user config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusbarConfig {
    /// Overall status bar visibility (`statusbar_visible`).
    pub statusbar_visible: bool,
    /// Whether the word-count section is shown (`word_cnt`).
    pub word_count_on: bool,
    /// strftime pattern for the Date Created / Date Modified sections.
    pub timestamp_format: String,
    /// Whether spell check is enabled (`enable_spell_check`).
    pub spell_check_on: bool,
    /// Spell check language shown when spell check is on.
    pub spell_check_lang: String,
}

impl StatusbarConfig {
    /// Whether the status bar region is shown (`statusbar_visible`).
    pub fn is_visible(&self) -> bool {
        self.statusbar_visible
    }
}

impl Default for StatusbarConfig {
    fn default() -> Self {
        Self {
            statusbar_visible: true,
            word_count_on: true,
            timestamp_format: DEFAULT_TIMESTAMP_FORMAT.to_string(),
            spell_check_on: false,
            spell_check_lang: String::new(),
        }
    }
}

impl StatusbarConfig {
    /// Build the snapshot from a parsed config file.
    pub fn from_file(file: &ConfigFile) -> Self {
        let raw = file.raw();
        Self {
            statusbar_visible: raw.get_bool_or("state", "statusbar_visible", true),
            word_count_on: raw.get_bool_or("misc", "word_cnt", true),
            timestamp_format: raw
                .get_string("editor", "timestamp_format")
                .map(str::to_string)
                .unwrap_or_else(|| DEFAULT_TIMESTAMP_FORMAT.to_string()),
            spell_check_on: raw.get_bool_or("editor", "enable_spell_check", false),
            spell_check_lang: raw
                .get_string("editor", "spell_check_lang")
                .map(str::to_string)
                .unwrap_or_default(),
        }
    }
}

/// Centralized UI labels; constants remain the msgid source translated through
/// [`I18n`] by [`compose_node_info`](spec §6).
mod labels {
    pub const NO_NODE_SELECTED: &str = "No Node is Selected";
    pub const SEPARATOR: &str = "  -  ";
    pub const NODE_TYPE: &str = "Node Type";
    pub const TAGS: &str = "Tags";
    pub const SPELL_CHECK: &str = "Spell Check";
    pub const WORD_COUNT: &str = "Word Count";
    pub const DATE_CREATED: &str = "Date Created";
    pub const DATE_MODIFIED: &str = "Date Modified";
    pub const SUBNODES: &str = "Subnodes";
    pub const RICH_TEXT: &str = "Rich Text";
    pub const PLAIN_TEXT: &str = "Plain Text";
}

/// One label/value pair rendered in the center node-information area.
///
/// The no-selection message is a bare text segment: its [`label`](Self::label)
/// is empty and the translated message lives in [`value`](Self::value).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusBarSection {
    /// Section label (translated); empty for the bare no-selection message.
    pub label: String,
    /// Section value.
    pub value: String,
}

/// Editor cursor position (`row`, `col`), 0-based as reported by the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CursorPos {
    pub row: usize,
    pub col: usize,
}

/// Format the cursor label as ` (r,c)` (upstream `CtStatusBar::new_cursor_pos`).
pub fn cursor_label(pos: Option<CursorPos>) -> String {
    match pos {
        Some(p) => format!(" ({},{})", p.row, p.col),
        None => String::new(),
    }
}

/// Status bar model with cursor-position update deduplication (spec §2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StatusbarModel {
    last_cursor: Option<CursorPos>,
}

impl StatusbarModel {
    /// Create an empty model.
    pub fn new() -> Self {
        Self::default()
    }

    /// Update the cursor position. Returns the label and whether it actually
    /// changed (unchanged positions do not trigger a redraw).
    pub fn update_cursor(&mut self, pos: Option<CursorPos>) -> (String, bool) {
        let changed = self.last_cursor != pos;
        self.last_cursor = pos;
        (cursor_label(pos), changed)
    }
}

/// Assembled status-bar snapshot consumed by the shell reserved slot.
///
/// Bundles visibility, the left fixed cursor label and the center elastic
/// node-information text. The deferred right-side segments (upstream progress
/// bar / stop button, `ct_main_win.cc:936-959`) are not rendered this wave;
/// they are registered as missing in the T8.4 report and attach with the
/// background-task chain later.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StatusBarViewModel {
    /// Whether the whole status bar region is visible (`statusbar_visible`).
    pub visible: bool,
    /// Left cursor label, e.g. ` (3,7)`; empty when the editor has no focus.
    pub cursor_label: String,
    /// Center node-information text (joined [`StatusBarSection`]s).
    pub node_info: String,
}

impl StatusBarViewModel {
    /// Assemble the snapshot from the status-bar config and already-resolved
    /// center text; the cursor label is reported by the editor view.
    pub fn from_parts(config: &StatusbarConfig, cursor_label: String, node_info: String) -> Self {
        Self {
            visible: config.is_visible(),
            cursor_label,
            node_info,
        }
    }

    /// Assemble the snapshot from already-resolved parts.
    pub fn new(visible: bool, cursor_label: String, node_info: String) -> Self {
        Self {
            visible,
            cursor_label,
            node_info,
        }
    }

    /// Whether the status bar region should be rendered.
    pub fn is_visible(&self) -> bool {
        self.visible
    }
}

/// Map the node syntax id to its status-bar type label (spec §2.2 §1).
/// Known syntaxes resolve through the label resolver; unknown syntaxes pass
/// through verbatim.
fn type_label(data: &NodeData, resolve: &dyn Fn(&str) -> String) -> String {
    match data.syntax.as_str() {
        RICH_TEXT_SYNTAX => resolve(labels::RICH_TEXT),
        PLAIN_TEXT_SYNTAX => resolve(labels::PLAIN_TEXT),
        other => other.to_owned(),
    }
}

/// Whether the node is a text node eligible for the spell-check section.
fn is_text_node(data: &NodeData) -> bool {
    data.syntax == RICH_TEXT_SYNTAX || data.syntax == PLAIN_TEXT_SYNTAX
}

/// Count whitespace-separated words in the given text (spec §2.4; OBS-5: the
/// upstream fine-grained tokenizer is deferred to a later comparison).
pub fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Whole-node plain text word count (selection-aware counting lands with T4.3).
fn node_word_count(doc: &Document, id: NodeId) -> usize {
    doc.node(id)
        .map(|entry| count_words(&entry.content.plain_text()))
        .unwrap_or(0)
}

/// Number of direct children of `id`.
fn direct_children_count(doc: &Document, id: NodeId) -> usize {
    doc.tree
        .children_of(id)
        .map(|children| children.len())
        .unwrap_or(0)
}

/// Recursive total number of descendants of `id`.
fn descendant_count(doc: &Document, id: NodeId) -> usize {
    let mut total = 0usize;
    let mut stack = match doc.tree.children_of(id) {
        Ok(children) => children.to_vec(),
        Err(_) => return 0,
    };
    while let Some(current) = stack.pop() {
        total += 1;
        if let Ok(grandchildren) = doc.tree.children_of(current) {
            stack.extend(grandchildren.iter().copied());
        }
    }
    total
}

/// Broken-down UTC calendar components derived from a Unix epoch.
struct UtcDate {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    day_of_year: u32,
    weekday: u32, // 0 = Sunday
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    // Howard Hinnant's civil-from-days algorithm (proleptic Gregorian).
    let z = days + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { year + 1 } else { year };
    (i32::try_from(year).unwrap_or(0), month, day)
}

fn utc_date(epoch: i64) -> UtcDate {
    let days = epoch.div_euclid(86_400);
    let seconds_in_day = epoch.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = (seconds_in_day / 3_600) as u32;
    let minute = (seconds_in_day % 3_600 / 60) as u32;
    let second = (seconds_in_day % 60) as u32;

    let month_days: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut day_of_year = day;
    for m in 1..month as usize {
        day_of_year += month_days[m - 1];
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    if leap && month > 2 {
        day_of_year += 1;
    }
    // 1970-01-01 was a Thursday; days since epoch mod 7 gives weekday.
    let weekday = ((days.rem_euclid(7)) + 4).rem_euclid(7) as u32;

    UtcDate {
        year,
        month,
        day,
        hour,
        minute,
        second,
        day_of_year,
        weekday,
    }
}

const WEEKDAY_ABBR: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTH_ABBR: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Minimal strftime formatter for the codes used by CherryTree timestamp
/// formats (UTC). Unsupported `%X` codes are emitted verbatim.
///
/// Note (OBS-9): upstream formats in local time; local-time conversion is
/// deferred to a later task when the chrono adoption is consolidated.
pub fn format_timestamp(epoch: i64, format: &str) -> String {
    if epoch <= 0 {
        return String::new();
    }
    let date = utc_date(epoch);
    let mut out = String::with_capacity(format.len());
    let mut chars = format.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        let Some(code) = chars.next() else {
            out.push('%');
            break;
        };
        match code {
            'Y' => out.push_str(&format!("{:04}", date.year)),
            'y' => out.push_str(&format!("{:02}", date.year.rem_euclid(100))),
            'm' => out.push_str(&format!("{:02}", date.month)),
            'd' => out.push_str(&format!("{:02}", date.day)),
            'H' => out.push_str(&format!("{:02}", date.hour)),
            'I' => out.push_str(&format!("{:02}", date.hour.rem_euclid(12).max(1))),
            'M' => out.push_str(&format!("{:02}", date.minute)),
            'S' => out.push_str(&format!("{:02}", date.second)),
            'j' => out.push_str(&format!("{:03}", date.day_of_year)),
            'u' => out.push_str(&format!("{}", date.weekday.rem_euclid(7).max(1))),
            'a' => out.push_str(WEEKDAY_ABBR[date.weekday as usize]),
            'b' => out.push_str(MONTH_ABBR[(date.month - 1) as usize]),
            '%' => out.push('%'),
            other => {
                out.push('%');
                out.push(other);
            }
        }
    }
    out
}

/// Render one [`StatusBarSection`] as `Label: value`; the bare no-selection
/// segment renders its message alone.
fn section_text(section: &StatusBarSection) -> String {
    if section.label.is_empty() {
        section.value.clone()
    } else {
        format!("{}: {}", section.label, section.value)
    }
}

/// Resolve a centralized status-bar label through the i18n catalog; missing
/// translations fall back to the English msgid (spec §6).
pub fn translate_label(i18n: &I18n, msgid: &str) -> String {
    i18n.tr(msgid)
}

/// Compose the center node-information [`StatusBarSection`]s with a label
/// resolver injected.
///
/// Sections appear in the fixed order Node Type → Tags → Spell Check → Word
/// Count → Date Created → Date Modified → Subnodes; missing/conditional
/// sections are skipped. The no-selection case yields a single bare message
/// segment.
fn compose_sections(
    doc: &Document,
    node_id: Option<NodeId>,
    config: &StatusbarConfig,
    resolve: &dyn Fn(&str) -> String,
) -> Vec<StatusBarSection> {
    let Some(id) = node_id else {
        return vec![StatusBarSection {
            label: String::new(),
            value: resolve(labels::NO_NODE_SELECTED),
        }];
    };
    let Some(entry) = doc.node(id) else {
        return vec![StatusBarSection {
            label: String::new(),
            value: resolve(labels::NO_NODE_SELECTED),
        }];
    };
    let data = &entry.data;

    let mut sections: Vec<StatusBarSection> = Vec::new();
    let mut push = |label: &str, value: String| {
        sections.push(StatusBarSection {
            label: resolve(label),
            value,
        });
    };

    // 1. Node Type
    push(labels::NODE_TYPE, type_label(data, resolve));

    // 2. Tags (non-empty only)
    if !data.tags.is_empty() {
        push(labels::TAGS, data.tags.clone());
    }

    // 3. Spell Check (config on && text node)
    if config.spell_check_on && is_text_node(data) {
        push(labels::SPELL_CHECK, config.spell_check_lang.clone());
    }

    // 4. Word Count
    if config.word_count_on {
        push(labels::WORD_COUNT, node_word_count(doc, id).to_string());
    }

    // 5. Date Created
    if data.ts_creation > 0 {
        push(
            labels::DATE_CREATED,
            format_timestamp(data.ts_creation, &config.timestamp_format),
        );
    }

    // 6. Date Modified
    if data.ts_last_save > 0 {
        push(
            labels::DATE_MODIFIED,
            format_timestamp(data.ts_last_save, &config.timestamp_format),
        );
    }

    // 7. Subnodes (direct count; /total when descendants differ)
    let direct = direct_children_count(doc, id);
    let total = descendant_count(doc, id);
    let subnodes = if direct != total {
        format!("{direct}/{total}")
    } else {
        direct.to_string()
    };
    push(labels::SUBNODES, subnodes);

    sections
}

/// Join [`StatusBarSection`]s into the center status-bar text, separated by
/// `  -  `.
fn join_sections(sections: &[StatusBarSection]) -> String {
    sections
        .iter()
        .map(section_text)
        .collect::<Vec<_>>()
        .join(labels::SEPARATOR)
}

/// Compose the center node-information sections with English msgid labels
/// (the identity fallback path used before an i18n instance is injected).
pub fn node_info_sections(
    doc: &Document,
    node_id: Option<NodeId>,
    config: &StatusbarConfig,
) -> Vec<StatusBarSection> {
    compose_sections(doc, node_id, config, &|msgid| msgid.to_owned())
}

/// Compose the center node-information sections with labels resolved through
/// the given i18n context; missing translations fall back to the English
/// msgid.
pub fn node_info_sections_localized(
    doc: &Document,
    node_id: Option<NodeId>,
    config: &StatusbarConfig,
    i18n: &I18n,
) -> Vec<StatusBarSection> {
    compose_sections(doc, node_id, config, &|msgid| i18n.tr(msgid))
}

/// Compose the middle node-information text with English msgid labels (the
/// identity fallback path used before an i18n instance is injected).
pub fn node_info_text(doc: &Document, node_id: Option<NodeId>, config: &StatusbarConfig) -> String {
    join_sections(&node_info_sections(doc, node_id, config))
}

/// Compose the middle node-information text with labels resolved through the
/// given i18n context; missing translations fall back to the English msgid.
pub fn node_info_text_localized(
    doc: &Document,
    node_id: Option<NodeId>,
    config: &StatusbarConfig,
    i18n: &I18n,
) -> String {
    join_sections(&node_info_sections_localized(doc, node_id, config, i18n))
}

/// Project the window header title (spec §3).
///
/// `show_full_path` renders the ancestor chain joined by ` / `; otherwise the
/// single node name. Missing nodes return an empty string. Shared-master name
/// resolution is applied by the caller's document lookup (deferred).
pub fn header_title(doc: &Document, node_id: NodeId, show_full_path: bool) -> String {
    let Some(entry) = doc.node(node_id) else {
        return String::new();
    };
    if !show_full_path {
        return entry.data.name.clone();
    }

    let mut names: Vec<String> = Vec::new();
    let mut current = node_id;
    // Walk up to the implicit root; guard against cycles defensively.
    for _ in 0..100 {
        let Some(e) = doc.node(current) else { break };
        names.push(e.data.name.clone());
        match doc.tree.parent_of(current) {
            Ok(parent) if !parent.is_root() => current = parent,
            _ => break,
        }
    }
    names.reverse();
    names.join(" / ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{Block, NodeContent, NodeData, NodeEntry, NodeId, NodeTree, TextSpan};

    fn make_doc(tree: NodeTree, root_children: Vec<NodeId>) -> Document {
        let _ = root_children;
        Document {
            tree,
            ..Document::default()
        }
    }

    fn entry(name: &str, mut data: NodeData, content: NodeContent) -> NodeEntry {
        data.name = name.to_string();
        NodeEntry::new(data, content)
    }

    #[test]
    fn no_selection_message() {
        let doc = Document::default();
        let cfg = StatusbarConfig::default();
        assert_eq!(node_info_text(&doc, None, &cfg), "No Node is Selected");
        assert_eq!(
            node_info_text(&doc, Some(NodeId::new(99)), &cfg),
            "No Node is Selected"
        );
    }

    #[test]
    fn rich_text_minimal_sections() {
        let mut tree = NodeTree::new();
        let data = NodeData {
            name: "Root".to_string(),
            syntax: RICH_TEXT_SYNTAX.to_string(),
            ..Default::default()
        };
        let content = NodeContent {
            blocks: vec![Block {
                spans: vec![TextSpan::plain("hello world")],
                ..Default::default()
            }],
            ..Default::default()
        };
        tree.append_child(NodeId::ROOT, NodeId::new(1), entry("Root", data, content))
            .unwrap();
        let doc = make_doc(tree, vec![NodeId::new(1)]);
        let cfg = StatusbarConfig::default();
        let text = node_info_text(&doc, Some(NodeId::new(1)), &cfg);
        assert!(text.starts_with("Node Type: Rich Text"));
        assert!(text.contains("Word Count: 2"));
        assert!(text.contains("Subnodes: 0"));
        assert!(!text.contains("Tags:"));
        assert!(!text.contains("Spell Check:"));
    }

    #[test]
    fn plain_and_code_syntax_labels() {
        let mut tree = NodeTree::new();
        let mut plain = NodeData::new("p");
        plain.syntax = PLAIN_TEXT_SYNTAX.to_string();
        let mut code = NodeData::new("c");
        code.syntax = "python".to_string();
        tree.append_child(
            NodeId::ROOT,
            NodeId::new(1),
            entry("p", plain, NodeContent::default()),
        )
        .unwrap();
        tree.append_child(
            NodeId::ROOT,
            NodeId::new(2),
            entry("c", code, NodeContent::default()),
        )
        .unwrap();
        let doc = make_doc(tree, vec![]);
        let cfg = StatusbarConfig::default();
        assert!(node_info_text(&doc, Some(NodeId::new(1)), &cfg).contains("Plain Text"));
        assert!(node_info_text(&doc, Some(NodeId::new(2)), &cfg).contains("python"));
    }

    #[test]
    fn conditional_sections_skip_when_absent() {
        let mut tree = NodeTree::new();
        let mut data = NodeData::new("n");
        data.syntax = RICH_TEXT_SYNTAX.to_string();
        data.tags = "a,b".to_string();
        data.ts_creation = 1_564_836_930;
        data.ts_last_save = 1_565_008_774;
        tree.append_child(
            NodeId::ROOT,
            NodeId::new(1),
            entry("n", data, NodeContent::default()),
        )
        .unwrap();
        let doc = make_doc(tree, vec![]);
        let cfg = StatusbarConfig {
            spell_check_on: true,
            spell_check_lang: "en_US".to_string(),
            ..Default::default()
        };
        let text = node_info_text(&doc, Some(NodeId::new(1)), &cfg);
        assert!(text.contains("Tags: a,b"));
        assert!(text.contains("Spell Check: en_US"));
        assert!(text.contains("Date Created:"));
        assert!(text.contains("Date Modified:"));
        // Section order: Type, Tags, Spell, Words, Created, Modified, Subnodes.
        let order = [
            "Node Type",
            "Tags",
            "Spell Check",
            "Word Count",
            "Date Created",
            "Date Modified",
            "Subnodes",
        ];
        let mut prev = 0;
        for label in order {
            let pos = text.find(label).expect("label present");
            assert!(pos >= prev, "{label} out of order");
            prev = pos;
        }
    }

    #[test]
    fn subnodes_direct_vs_descendants() {
        let mut tree = NodeTree::new();
        tree.append_child(
            NodeId::ROOT,
            NodeId::new(1),
            entry("a", NodeData::new("a"), NodeContent::default()),
        )
        .unwrap();
        tree.append_child(
            NodeId::new(1),
            NodeId::new(2),
            entry("b", NodeData::new("b"), NodeContent::default()),
        )
        .unwrap();
        tree.append_child(
            NodeId::new(2),
            NodeId::new(3),
            entry("c", NodeData::new("c"), NodeContent::default()),
        )
        .unwrap();
        let doc = make_doc(tree, vec![]);
        let cfg = StatusbarConfig::default();
        // Node 1: 1 direct child, 2 descendants.
        assert!(node_info_text(&doc, Some(NodeId::new(1)), &cfg).contains("Subnodes: 1/2"));
        // Node 2: 1 direct, 1 descendant.
        assert!(node_info_text(&doc, Some(NodeId::new(2)), &cfg).contains("Subnodes: 1"));
    }

    #[test]
    fn cursor_label_and_dedup() {
        assert_eq!(cursor_label(Some(CursorPos { row: 3, col: 7 })), " (3,7)");
        assert_eq!(cursor_label(None), "");
        let mut model = StatusbarModel::new();
        let (label, changed) = model.update_cursor(Some(CursorPos { row: 1, col: 2 }));
        assert!(changed);
        assert_eq!(label, " (1,2)");
        let (_, changed) = model.update_cursor(Some(CursorPos { row: 1, col: 2 }));
        assert!(!changed);
    }

    #[test]
    fn timestamp_format_default_pattern() {
        // 2019-08-03 12:55:30 UTC.
        let formatted = format_timestamp(1_564_836_930, DEFAULT_TIMESTAMP_FORMAT);
        assert_eq!(formatted, "2019/08/03 - 12:55");
        assert_eq!(format_timestamp(0, "%Y/%m/%d"), "");
    }

    #[test]
    fn header_title_full_path() {
        let mut tree = NodeTree::new();
        tree.append_child(
            NodeId::ROOT,
            NodeId::new(1),
            entry("Root", NodeData::new("Root"), NodeContent::default()),
        )
        .unwrap();
        tree.append_child(
            NodeId::new(1),
            NodeId::new(2),
            entry("Child", NodeData::new("Child"), NodeContent::default()),
        )
        .unwrap();
        let doc = make_doc(tree, vec![]);
        assert_eq!(header_title(&doc, NodeId::new(2), false), "Child");
        assert_eq!(header_title(&doc, NodeId::new(2), true), "Root / Child");
        assert_eq!(header_title(&doc, NodeId::new(99), true), "");
    }
}
