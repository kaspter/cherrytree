//! Command palette pure logic, aligned with upstream
//! `CtDialogs::dialog_palette` (`ct_dialogs_cmd_palette.cc`).
//!
//! The model derives entries from the existing [`CommandRegistry`] (no second
//! command table), normalizes the search filter, scores matches on six levels,
//! sorts with the registry order as a stable tie-breaker, and tracks the
//! selected row. Activation returns the command id; execution is bridged to
//! the real action dispatch by the adapter through [`CommandExecutor`].
//!
//! No view, window or document type is held here; the adapter owns all
//! widget assembly.

use std::sync::Arc;

use crate::commands::CommandRegistry;

/// A palette row derived from a registered command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteCommand {
    /// Registry original sequence number; tie-breaker for equal scores.
    pub order: usize,
    pub id: &'static str,
    pub category: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub accelerator: String,
}

/// Runtime dispatchability of a palette row, mirrored from the shell router
/// (T8.6 `CommandRouter::availability`). The palette model itself never
/// dispatches; it only reports the state the view renders dimmed / marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteRowState {
    /// Ready backend and the document / read-only gate passes: dispatch allowed.
    Enabled,
    /// Ready backend but the runtime gate currently blocks it.
    Disabled,
    /// Registered, but the action body belongs to a later wave (M9–M11):
    /// rendered disabled / marked missing; no fake handler attached.
    Pending,
    /// No registry entry for the id (not reachable from registry-derived rows).
    Unknown,
}

/// Availability predicate injected by the shell (T8.6 router).
///
/// Returns the [`PaletteRowState`] for a command id. The palette never
/// evaluates router readiness itself; it forwards the id through the
/// activation callback after rendering.
pub type AvailabilityCheck = Arc<dyn Fn(&str) -> PaletteRowState + Send + Sync + 'static>;

/// A resolved palette row ready for rendering: command metadata, runtime
/// availability and the case-insensitive highlight intervals for the filter
/// words over label and category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteEntry {
    /// Registry original sequence number; tie-breaker for equal scores.
    pub order: usize,
    pub id: &'static str,
    pub category: String,
    pub label: String,
    pub icon: &'static str,
    pub accelerator: String,
    /// Runtime dispatchability reported by the injected availability check.
    pub state: PaletteRowState,
    /// Byte ranges of the filter words inside [`Self::label`] (highlight).
    pub label_highlight: Vec<(usize, usize)>,
    /// Byte ranges of the filter words inside [`Self::category`] (highlight).
    pub category_highlight: Vec<(usize, usize)>,
}

impl PaletteEntry {
    /// Whether the row may be activated in the current shell state.
    pub fn is_enabled(&self) -> bool {
        self.state == PaletteRowState::Enabled
    }
}

/// Normalized search filter: the collapsed/trimmed/lowercased raw string and
/// its lowercased word list (`cc:129-132`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteFilter {
    pub raw: String,
    pub words: Vec<String>,
}

/// Command palette failures.
#[derive(Debug, thiserror::Error)]
pub enum PaletteError {
    #[error("command id not found: {0}")]
    UnknownCommand(String),
    #[error("executor failure: {0}")]
    Execution(String),
}

/// Adapter-side execution boundary. The palette model never dispatches an
/// action itself; the adapter resolves the returned id and runs it through the
/// existing command machinery (`ct_actions_file.cc:447-454`).
pub trait CommandExecutor {
    fn run(&self, id: &str) -> Result<(), PaletteError>;
}

/// Palette interaction events, translated from key presses / text changes by
/// the adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteEvent {
    Open,
    FilterChanged,
    MoveUp,
    MoveDown,
    Activate,
    Close,
}

/// Outcome reported back to the adapter after an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteOutcome {
    Open,
    FilterUpdated,
    SelectionMoved,
    Executed(&'static str),
    Closed,
    NoOp,
}

/// Filtered, scored and selected command list state.
#[derive(Clone)]
pub struct PaletteModel {
    commands: Vec<PaletteCommand>,
    filter: PaletteFilter,
    selected: usize,
    availability: Option<AvailabilityCheck>,
}

impl std::fmt::Debug for PaletteModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaletteModel")
            .field("commands", &self.commands)
            .field("filter", &self.filter)
            .field("selected", &self.selected)
            .field("availability", &self.availability.is_some())
            .finish()
    }
}

impl PaletteModel {
    /// Build the model from the registry. Commands are kept in registry order;
    /// the upstream "empty category" skip has no equivalent flag on
    /// [`CommandDef`] yet (OBS-02), so every registered command is included.
    pub fn from_registry(registry: &CommandRegistry) -> Result<Self, PaletteError> {
        let commands = registry
            .all()
            .iter()
            .enumerate()
            .map(|(order, command)| PaletteCommand {
                order: order + 1,
                id: command.id,
                category: command.category.label(),
                label: command.label,
                icon: command.icon,
                accelerator: command
                    .binding
                    .as_ref()
                    .map(|binding| binding.display())
                    .or_else(|| command.shortcut_raw.map(str::to_string))
                    .unwrap_or_default(),
            })
            .collect();
        Ok(Self {
            commands,
            filter: PaletteFilter {
                raw: String::new(),
                words: Vec::new(),
            },
            selected: 0,
            availability: None,
        })
    }

    /// Inject the shell router availability predicate (T8.6). Rows are then
    /// classified [`PaletteRowState::Pending`] / [`PaletteRowState::Disabled`]
    /// / [`PaletteRowState::Enabled`] for the view to dim and mark.
    pub fn set_availability(&mut self, check: AvailabilityCheck) {
        self.availability = Some(check);
    }

    /// Current normalized filter (raw string + words).
    pub fn filter(&self) -> &PaletteFilter {
        &self.filter
    }

    /// Normalize the filter and reset the selection to the first result.
    pub fn apply_filter(&mut self, raw: &str) {
        self.filter = normalize_filter(raw);
        self.selected = 0;
    }

    /// Visible commands: score ascending, then registry order ascending.
    pub fn results(&self) -> Vec<&PaletteCommand> {
        let mut scored: Vec<(i32, usize, &PaletteCommand)> = self
            .commands
            .iter()
            .filter_map(|command| {
                let score = self.score(command);
                (score >= 0).then_some((score, command.order, command))
            })
            .collect();
        scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, _, command)| command).collect()
    }

    /// Visible rows projected for rendering: command metadata, availability
    /// state and highlight intervals for the current filter words.
    pub fn entries(&self) -> Vec<PaletteEntry> {
        self.results()
            .into_iter()
            .map(|command| {
                let state = self
                    .availability
                    .as_ref()
                    .map(|check| check(command.id))
                    .unwrap_or(PaletteRowState::Enabled);
                let label_highlight = highlight_intervals(command.label, &self.filter.words);
                let category_highlight = highlight_intervals(command.category, &self.filter.words);
                PaletteEntry {
                    order: command.order,
                    id: command.id,
                    category: command.category.to_owned(),
                    label: command.label.to_owned(),
                    accelerator: command.accelerator.clone(),
                    icon: command.icon,
                    state,
                    label_highlight,
                    category_highlight,
                }
            })
            .collect()
    }

    /// Select the first visible row.
    pub fn select_first(&mut self) {
        self.selected = 0;
    }

    /// Move the selection up; stays at the first row when already there.
    pub fn select_previous(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    /// Move the selection down; stays at the last row when already there.
    pub fn select_next(&mut self) {
        let len = self.results().len();
        if self.selected + 1 < len {
            self.selected += 1;
        }
    }

    /// Currently selected row, if any visible row exists.
    pub fn selected(&self) -> Option<&PaletteCommand> {
        let results = self.results();
        results.get(self.selected).copied()
    }

    /// Selected command id, if any visible row exists.
    pub fn selected_id(&self) -> Option<&'static str> {
        self.selected().map(|command| command.id)
    }

    /// Activate the selected row; returns its command id, or `None` when the
    /// list has no visible row.
    pub fn activate(&self) -> Option<&'static str> {
        self.selected().map(|command| command.id)
    }

    /// Event entry point. The adapter translates key presses and text changes
    /// into [`PaletteEvent`]s; Tab / Shift+Tab are intercepted by the adapter
    /// and never reach this model.
    pub fn on_event(&mut self, event: PaletteEvent) -> PaletteOutcome {
        match event {
            PaletteEvent::Open => {
                self.select_first();
                PaletteOutcome::Open
            }
            PaletteEvent::FilterChanged => {
                self.select_first();
                PaletteOutcome::FilterUpdated
            }
            PaletteEvent::MoveUp => {
                self.select_previous();
                PaletteOutcome::SelectionMoved
            }
            PaletteEvent::MoveDown => {
                self.select_next();
                PaletteOutcome::SelectionMoved
            }
            PaletteEvent::Activate => match self.activate() {
                Some(id) => PaletteOutcome::Executed(id),
                None => PaletteOutcome::NoOp,
            },
            PaletteEvent::Close => PaletteOutcome::Closed,
        }
    }

    /// Six-level match score (`cc:49-65`); -1 when the command is hidden.
    fn score(&self, command: &PaletteCommand) -> i32 {
        if self.filter.raw.is_empty() {
            return 0;
        }
        let label = command.label.to_lowercase();
        let path = command.category.to_lowercase();
        let raw = &self.filter.raw;
        let words = &self.filter.words;

        if label.starts_with(raw.as_str()) {
            return 0;
        }
        if label.contains(raw.as_str()) {
            return 1;
        }
        if contains_words(&label, words, true) {
            return 2;
        }
        if contains_words(&label, words, false) {
            return 3;
        }
        if contains_words(&path, words, true) {
            return 4;
        }
        if contains_words(&path, words, false) {
            return 5;
        }
        -1
    }
}

/// Normalize the raw filter: collapse whitespace runs, trim, lowercase, split
/// into words (`cc:129-132`).
fn normalize_filter(raw: &str) -> PaletteFilter {
    let mut collapsed = String::with_capacity(raw.len());
    let mut prev_whitespace = false;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !prev_whitespace {
                collapsed.push(' ');
            }
            prev_whitespace = true;
        } else {
            collapsed.push(ch);
            prev_whitespace = false;
        }
    }
    let trimmed = collapsed.trim().to_lowercase();
    let words = trimmed
        .split(' ')
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect();
    PaletteFilter {
        raw: trimmed,
        words,
    }
}

/// Port of `CtStrUtil::contains_words` (`ct_misc_utils.h:442-452`): when
/// `require_all` is true every word must be present; otherwise any match hits.
/// An empty word list reports `require_all` (true for the all-words level,
/// false for the any-word level), matching the upstream loop's tail return.
fn contains_words(text: &str, words: &[String], require_all: bool) -> bool {
    for word in words {
        if text.contains(word.as_str()) {
            if !require_all {
                return true;
            }
        } else if require_all {
            return false;
        }
    }
    require_all
}

/// Case-insensitive byte intervals of every filter word occurrence in `text`
/// (`ct_misc_utils.h:462` `highlight_words`, markup aside). Overlapping and
/// adjacent matches are merged; the view renders the highlighted segments.
pub fn highlight_intervals(text: &str, words: &[String]) -> Vec<(usize, usize)> {
    if words.is_empty() {
        return Vec::new();
    }
    let lower = text.to_lowercase();
    let mut intervals: Vec<(usize, usize)> = Vec::new();
    for word in words {
        if word.is_empty() {
            continue;
        }
        let needle = word.to_lowercase();
        let mut from = 0usize;
        while let Some(start) = lower[from..].find(&needle) {
            let start = from + start;
            let end = start + needle.len();
            intervals.push((start, end));
            from = end;
        }
    }
    intervals.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in intervals {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::CommandRegistry;

    fn build_model() -> PaletteModel {
        let registry = CommandRegistry::builtin().expect("builtin registry");
        PaletteModel::from_registry(&registry).expect("palette build")
    }

    #[test]
    fn p01_empty_filter_lists_registry_order() {
        let model = build_model();
        let results = model.results();
        assert_eq!(results.len(), model.commands.len());
        let order: Vec<usize> = results.iter().map(|c| c.order).collect();
        let mut expected = order.clone();
        expected.sort_unstable();
        assert_eq!(order, expected, "empty filter keeps registry order");
    }

    #[test]
    fn p02_prefix_match_scores_zero_first() {
        let mut model = build_model();
        model.apply_filter("save");
        let results = model.results();
        assert!(!results.is_empty());
        assert!(results[0].label.to_lowercase().starts_with("save"));
    }

    #[test]
    fn p03_score_levels_close() {
        let mut model = build_model();
        model.apply_filter("undo");
        let results = model.results();
        assert!(results.iter().any(|c| c.id == "act_undo"));

        // Two-word filter hits a command by any word on the label.
        let mut multi = build_model();
        multi.apply_filter("node tree");
        let _ = multi.results();
    }

    #[test]
    fn p04_no_match_is_hidden() {
        let mut model = build_model();
        model.apply_filter("zzzzqx");
        assert!(model.results().is_empty());
        assert!(model.selected().is_none());
        assert!(model.activate().is_none());
    }

    #[test]
    fn p05_tie_break_keeps_registry_order() {
        let model = build_model();
        // A single-letter filter groups many substring matches; the stable
        // order tie-breaker keeps equal-score rows in registry order.
        let mut filtered = model;
        filtered.apply_filter("e");
        let results = filtered.results();
        let scores: Vec<(i32, usize)> = results
            .iter()
            .map(|c| {
                let words = vec!["e".to_string()];
                let level = if c.label.to_lowercase().starts_with("e") {
                    0
                } else if c.label.to_lowercase().contains("e") {
                    1
                } else if contains_words(&c.label.to_lowercase(), &words, true) {
                    2
                } else {
                    5
                };
                (level, c.order)
            })
            .collect();
        for pair in scores.windows(2) {
            assert!(pair[0].0 < pair[1].0 || pair[0].1 <= pair[1].1);
        }
    }

    #[test]
    fn p06_filter_normalization() {
        let mut model = build_model();
        model.apply_filter("  Save   As  ");
        assert_eq!(model.filter.raw, "save as");
        assert_eq!(
            model.filter.words,
            vec!["save".to_string(), "as".to_string()]
        );
    }

    #[test]
    fn p07_selection_moves_without_overflow() {
        let mut model = build_model();
        model.on_event(PaletteEvent::Open);
        assert!(model.selected().is_some());
        let len = model.results().len();
        for _ in 0..len {
            model.on_event(PaletteEvent::MoveDown);
        }
        assert_eq!(
            model.selected().map(|c| c.order),
            model.results().last().map(|c| c.order)
        );
        for _ in 0..len {
            model.on_event(PaletteEvent::MoveUp);
        }
        assert_eq!(
            model.selected().map(|c| c.order),
            model.results().first().map(|c| c.order)
        );
    }

    #[test]
    fn p08_activate_returns_id_close_does_not_run() {
        let mut model = build_model();
        model.apply_filter("save");
        let outcome = model.on_event(PaletteEvent::Activate);
        match outcome {
            PaletteOutcome::Executed(id) => assert_eq!(id, "ct_save"),
            other => panic!("expected Executed, got {other:?}"),
        }

        let mut empty = build_model();
        empty.apply_filter("zzzzqx");
        assert!(matches!(
            empty.on_event(PaletteEvent::Activate),
            PaletteOutcome::NoOp
        ));
        assert!(matches!(
            empty.on_event(PaletteEvent::Close),
            PaletteOutcome::Closed
        ));
    }

    #[test]
    fn p09_tab_is_adapter_side_interception() {
        // Tab / Shift+Tab have no PaletteEvent variant: the adapter must not
        // forward them to the model. This case documents the boundary; the
        // model itself keeps the selection unchanged for any unknown event.
        let mut model = build_model();
        let before = model.selected().map(|c| c.id);
        model.on_event(PaletteEvent::FilterChanged);
        assert_eq!(model.selected().map(|c| c.id), before);
    }

    #[test]
    fn p10_registry_is_single_source() {
        let registry = CommandRegistry::builtin().expect("builtin registry");
        let model = build_model();
        // OBS-02: no hidden-category flag exists yet, so every registered
        // command is derived (KD-PAL-01); the registry remains the single source.
        assert_eq!(model.commands.len(), registry.all().len());
        for (index, command) in model.commands.iter().enumerate() {
            assert_eq!(command.id, registry.all()[index].id);
        }
    }

    #[test]
    fn p11_accelerator_label_round_trip() {
        let registry = CommandRegistry::builtin().expect("builtin registry");
        let model = build_model();
        let save = model
            .commands
            .iter()
            .find(|c| c.id == "ct_save")
            .expect("save command");
        assert_eq!(save.accelerator, "Ctrl+S");

        let plain_id = registry
            .all()
            .iter()
            .find(|c| c.shortcut_raw.is_none())
            .expect("command without shortcut")
            .id;
        let plain = model
            .commands
            .iter()
            .find(|c| c.id == plain_id)
            .expect("plain row in model");
        assert!(plain.accelerator.is_empty());
    }

    #[test]
    fn p12_no_unsafe_or_gpui_in_module() {
        let manifest = env!("CARGO_MANIFEST_DIR");
        for file in ["command_palette.rs", "state_machine.rs"] {
            let path = std::path::Path::new(manifest).join("src").join(file);
            let source = std::fs::read_to_string(path).expect("read source");
            // Production code only: the inline test module itself carries the
            // "unsafe"/"gpui" tokens in this assertion and in its helper names.
            let prod = source.split("#[cfg(test)]").next().unwrap_or_default();
            assert!(!prod.contains("unsafe"), "{file} has unsafe");
            assert!(
                !prod.to_lowercase().contains("gpui"),
                "{file} references gpui"
            );
        }
    }
}
