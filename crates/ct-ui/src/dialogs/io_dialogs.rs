//! T11.6: import / export / print / backup dialogs and the built-in path picker.
//!
//! This module is the M11 wave-2 UI layer for the file-backed flows:
//!
//! * [`PathPickerState`] / [`PathPickerDialog`] — an in-app path input
//!   (file / folder / save modes, directory listing navigation, filter
//!   patterns, overwrite confirmation, last-directory memory). It is the
//!   B5 (`rfd`) blocked alternative to a native chooser: it reads the
//!   directory through `std::fs::read_dir`, renders entries as plain rows and
//!   reports IO failures as a field error instead of panicking.
//! * [`ImportDialogState`] / [`ImportDialog`] — the twelve importer formats,
//!   parent target, source path, encoding and overwrite confirmation; the
//!   confirmed value maps directly onto [`crate::import_export::ImportRequest`].
//! * [`ExportDialogState`] / [`ExportDialog`] — txt / html / pdf formats,
//!   export scope, target directory and format options; maps onto
//!   [`crate::import_export::ExportRequest`].
//! * [`PrintPageSetupState`] / [`PrintPageSetupDialog`] — paper size, margins
//!   and orientation, collected into [`PrintSetup`]. Real printing to a
//!   printer stays blocked (P16.3, no GPUI/system print backend); the only
//!   downstream path is PDF export.
//! * [`BackupDialogState`] / [`BackupDialog`] — immediate backup, restore with
//!   overwrite confirmation and the retained policy summary; the confirmed
//!   action maps onto [`BackupAction`] for T11.7 to dispatch to
//!   `ct-storage::backup`.
//!
//! Every state machine is GPUI-free and headless-testable; the matching `*Dialog`
//! types are the GPUI projections mounted by the shell (T11.7). No `unsafe`,
//! no new third-party dependency, no `rfd` / `open` crate.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Rgba,
    Styled, Window, div, px,
};

use crate::dialogs::frame::{
    DialogButton, DialogButtonRole, DialogFrameShell, DialogFrameSpec, DialogKey, DialogOutcome,
    FrameAction, classify_frame_key,
};
use crate::i18n::I18n;
use crate::import_export::{ExportFormat, ExportRequest, ExportScope, ImportParent, ImportRequest};
use crate::theme::{Color, ShellColors};

use ct_core::NodeId;
use ct_export::html::HtmlExportOptions;
use ct_export::pdf::PdfExportOptions;
use ct_export::txt::TxtExportOptions;
use ct_import::ImportFormat;
use ct_storage::backup::BackupPolicy;

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// Outcome callback for the IO dialogs: `None` while the dialog stays open.
pub type IoDialogCallback<T> = Arc<dyn Fn(Option<T>, &mut Window) + 'static>;

fn rgba(color: Color, alpha: f32) -> Rgba {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: alpha,
    }
}

fn fallback_current_dir() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"))
}

fn error_div(message: &str) -> Div {
    let red = Color {
        r: 0xc6,
        g: 0x28,
        b: 0x28,
    };
    div()
        .px(px(8.0))
        .py(px(4.0))
        .child(div().child(message.to_owned()).text_color(rgba(red, 1.0)))
        .bg(rgba(red, 0.10))
        .border_1()
        .border_color(rgba(red, 0.35))
}

fn text_row(label: &str, value: &str, fg: Rgba, dimmed: Rgba) -> Div {
    let label_row = div()
        .w(px(120.0))
        .child(div().child(label.to_owned()).text_color(dimmed));
    let value_row = div()
        .flex_1()
        .child(div().child(value.to_owned()).text_color(fg));
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(label_row)
        .child(value_row)
}

// ---------------------------------------------------------------------------
// Built-in path picker (B5 rfd blocked alternative)
// ---------------------------------------------------------------------------

/// What the picker is expected to resolve to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathPickerMode {
    /// Pick an existing regular file.
    OpenFile,
    /// Pick an existing directory.
    OpenFolder,
    /// Pick a possibly non-existent file path; overwrite needs confirmation.
    SaveFile,
}

impl PathPickerMode {
    /// Upstream-facing dialog title.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::OpenFile => "Open File",
            Self::OpenFolder => "Open Folder",
            Self::SaveFile => "Save As",
        }
    }

    /// Upstream-facing affirmative button label.
    #[must_use]
    pub fn accept_label(self) -> &'static str {
        match self {
            Self::OpenFile | Self::OpenFolder => "Open",
            Self::SaveFile => "Save",
        }
    }
}

/// One navigable directory entry rendered in the picker list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathPickerEntry {
    /// File / directory name (lossless UTF-8; non-UTF-8 names are skipped).
    pub name: String,
    /// Whether the entry is a directory.
    pub is_dir: bool,
    /// Full path to the entry.
    pub path: PathBuf,
}

/// Recorded close result of the path picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathPickerOutcome {
    /// Affirmative close carrying the resolved path.
    Confirmed(PathBuf),
    /// Dismissive close (Cancel / Escape).
    Cancelled,
}

/// Built-in path input state machine.
///
/// Holds the current directory, the typed file name, the active filter
/// pattern, the listed entries, any field error and the remembered last
/// directory. Directory reads go through `std::fs::read_dir`; failures are
/// recorded as [`Self::error`] and never panic.
#[derive(Debug, Clone)]
pub struct PathPickerState {
    mode: PathPickerMode,
    current_dir: PathBuf,
    filename: String,
    filter: String,
    entries: Vec<PathPickerEntry>,
    selected: usize,
    error: Option<String>,
    overwrite_approved: bool,
    last_dir: Option<PathBuf>,
    outcome: Option<PathPickerOutcome>,
}

impl PathPickerState {
    /// Build the picker. `initial_dir` is used when it exists on disk; an
    /// existing file seed starts from its parent directory. `filter` is a
    /// pattern such as `*.*`, `*.txt`, `*.html` or `*.md`.
    pub fn new(mode: PathPickerMode, initial_dir: Option<PathBuf>, filter: Option<&str>) -> Self {
        let current_dir = match &initial_dir {
            Some(seed) if seed.is_dir() => seed.clone(),
            Some(seed) if seed.is_file() => seed
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(fallback_current_dir),
            Some(seed) => seed.clone(),
            None => fallback_current_dir(),
        };
        let mut state = Self {
            mode,
            current_dir,
            filename: String::new(),
            filter: filter.unwrap_or("*.*").to_owned(),
            entries: Vec::new(),
            selected: 0,
            error: None,
            overwrite_approved: false,
            last_dir: initial_dir.as_ref().and_then(|path| {
                if path.is_dir() {
                    Some(path.clone())
                } else {
                    path.parent().map(PathBuf::from)
                }
            }),
            outcome: None,
        };
        state.reload_entries();
        state
    }

    /// Current picker mode.
    #[must_use]
    pub fn mode(&self) -> PathPickerMode {
        self.mode
    }

    /// Current working directory shown in the location row.
    #[must_use]
    pub fn current_dir(&self) -> &Path {
        &self.current_dir
    }

    /// Typed file name (without the directory part).
    #[must_use]
    pub fn filename(&self) -> &str {
        &self.filename
    }

    /// Active filter pattern label.
    #[must_use]
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Listed entries after filtering and sorting.
    #[must_use]
    pub fn entries(&self) -> &[PathPickerEntry] {
        &self.entries
    }

    /// Selected row, if any.
    #[must_use]
    pub fn selected(&self) -> Option<&PathPickerEntry> {
        self.entries.get(self.selected)
    }

    /// Field error, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Recorded close result, if the dialog was closed.
    #[must_use]
    pub fn outcome(&self) -> Option<&PathPickerOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Last directory confirmed by a previous pick; survives across dialog
    /// opens in the caller's memory (B5 alternative to the native chooser's
    /// per-picker memory).
    #[must_use]
    pub fn remembered_dir(&self) -> Option<&PathBuf> {
        self.last_dir.as_ref()
    }

    /// Whether an overwrite of an existing target has been approved.
    #[must_use]
    pub fn overwrite_approved(&self) -> bool {
        self.overwrite_approved
    }

    /// Replace the typed file name.
    pub fn set_filename(&mut self, raw: &str) {
        self.filename = raw.to_owned();
        self.error = None;
    }

    /// Replace the filter pattern and reload the listing.
    pub fn set_filter(&mut self, pattern: &str) {
        self.filter = pattern.to_owned();
        self.reload_entries();
    }

    /// Programmatically set the current directory and reload the listing.
    pub fn set_dir(&mut self, dir: &Path) {
        self.current_dir = dir.to_path_buf();
        self.error = None;
        self.reload_entries();
    }

    /// Append one typed character to the file name.
    pub fn push_char(&mut self, ch: char) {
        self.filename.push(ch);
    }

    /// Remove the last character of the file name.
    pub fn backspace(&mut self) {
        self.filename.pop();
    }

    /// Move the selection up; bounded at the first row.
    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    /// Move the selection down; bounded at the last row.
    pub fn move_down(&mut self) {
        let last = self.entries.len().saturating_sub(1);
        if self.selected < last {
            self.selected += 1;
        }
    }

    /// Move up to the parent directory.
    pub fn navigate_up(&mut self) {
        if let Some(parent) = self.current_dir.parent()
            && parent != self.current_dir
        {
            self.current_dir = parent.to_path_buf();
            self.reload_entries();
        }
    }

    /// Activate the selected row: enter a directory, or pick a file name.
    pub fn activate_selected(&mut self) {
        let Some(entry) = self.entries.get(self.selected).cloned() else {
            return;
        };
        if entry.is_dir {
            self.current_dir = entry.path;
            self.filename = String::new();
            self.reload_entries();
        } else {
            self.filename = entry.name;
            self.error = None;
        }
    }

    /// Reload the directory listing. IO failures are recorded as a field
    /// error; non-UTF-8 entry names and unreadable entries are skipped.
    pub fn reload_entries(&mut self) {
        self.error = None;
        let read_dir = match std::fs::read_dir(&self.current_dir) {
            Ok(read_dir) => read_dir,
            Err(io_err) => {
                self.error = Some(format!("Cannot read directory: {io_err}"));
                self.entries = Vec::new();
                self.selected = 0;
                return;
            }
        };

        let mut entries = Vec::new();
        for item in read_dir.flatten() {
            let name = match item.file_name().into_string() {
                Ok(name) => name,
                Err(_) => continue,
            };
            let path = item.path();
            let metadata = match std::fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(_) => continue,
            };
            let is_dir = metadata.is_dir();
            if !is_dir && !self.file_matches(&name) {
                continue;
            }
            entries.push(PathPickerEntry { name, is_dir, path });
        }
        entries.sort_by(|a, b| {
            a.is_dir
                .cmp(&b.is_dir)
                .reverse()
                .then_with(|| a.name.cmp(&b.name))
        });
        self.selected = self.selected.min(entries.len().saturating_sub(1));
        self.entries = entries;
    }

    /// Resolve the current selection against the current directory.
    #[must_use]
    pub fn resolve_path(&self) -> PathBuf {
        let trimmed = self.filename.trim();
        if trimmed.is_empty() {
            self.current_dir.clone()
        } else {
            self.current_dir.join(trimmed)
        }
    }

    /// Apply the filter pattern to a file name. Directories always match.
    fn file_matches(&self, name: &str) -> bool {
        let pattern = self.filter.trim();
        if pattern.is_empty() || pattern == "*" || pattern == "*.*" {
            return true;
        }
        let Some(ext) = pattern.strip_prefix("*.") else {
            return true;
        };
        let want = ext.to_lowercase();
        let file_ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
        want == file_ext
    }

    /// Validate the resolved path against the picker mode.
    pub fn validate(&self) -> Result<(), String> {
        let path = self.resolve_path();
        match self.mode {
            PathPickerMode::OpenFile => {
                if !path.exists() {
                    return Err("File does not exist.".to_owned());
                }
                if !path.is_file() {
                    return Err("Selected path is not a file.".to_owned());
                }
            }
            PathPickerMode::OpenFolder => {
                if !path.exists() {
                    return Err("Folder does not exist.".to_owned());
                }
                if !path.is_dir() {
                    return Err("Selected path is not a folder.".to_owned());
                }
            }
            PathPickerMode::SaveFile => {
                let parent = path
                    .parent()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."));
                if !parent.exists() {
                    return Err("Parent directory does not exist.".to_owned());
                }
                if path.exists() && !self.overwrite_approved {
                    return Err("Target already exists; confirm overwrite.".to_owned());
                }
            }
        }
        Ok(())
    }

    /// Approve overwriting an existing save target after the first validation
    /// flagged it.
    pub fn approve_overwrite(&mut self) {
        self.overwrite_approved = true;
        self.error = None;
    }

    /// Confirm the pick. Validation failure keeps the dialog open with the
    /// error recorded; success records the resolved path and the last dir.
    pub fn confirm(&mut self) -> Option<PathPickerOutcome> {
        match self.validate() {
            Ok(()) => {
                let path = self.resolve_path();
                if let Some(parent) = path.parent() {
                    self.last_dir = Some(parent.to_path_buf());
                }
                let outcome = PathPickerOutcome::Confirmed(path);
                self.outcome = Some(outcome.clone());
                Some(outcome)
            }
            Err(message) => {
                self.error = Some(message);
                None
            }
        }
    }

    /// Dismiss the picker without confirming.
    pub fn cancel(&mut self) {
        self.outcome = Some(PathPickerOutcome::Cancelled);
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels,
    /// `Up` / `Down` move the selection, `Backspace` edits the file name,
    /// printable characters append to it.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<PathPickerOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                Some(PathPickerOutcome::Cancelled)
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev => None,
            FrameAction::None => match key.key.as_str() {
                "up" => {
                    self.move_up();
                    None
                }
                "down" => {
                    self.move_down();
                    None
                }
                "backspace" | "delete" => {
                    self.backspace();
                    None
                }
                _ => {
                    if let Some(ch) = key.key_char {
                        self.push_char(ch);
                    }
                    None
                }
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Import dialog
// ---------------------------------------------------------------------------

/// Twelve supported importer formats, mirroring `ct_import::ImportFormat`
/// minus the `Auto` detection variant (the upstream menu fixes the format).
pub const IMPORT_FORMATS: [ImportFormat; 12] = [
    ImportFormat::Html,
    ImportFormat::PlainText,
    ImportFormat::Markdown,
    ImportFormat::Tomboy,
    ImportFormat::Zim,
    ImportFormat::KeepNote,
    ImportFormat::Mempad,
    ImportFormat::IndentedList,
    ImportFormat::Treepad,
    ImportFormat::Leo,
    ImportFormat::RedNotebook,
    ImportFormat::NoteCase,
];

/// Encoding choices offered in the source-path row. `auto` lets the importer
/// detect; `ct-import` is UTF-8 only today, legacy encodings are reported,
/// not transcoded (see handoff degraded notes).
pub const IMPORT_ENCODINGS: [&str; 6] = [
    "auto",
    "utf-8",
    "utf-16le",
    "utf-16be",
    "iso-8859-1",
    "windows-1252",
];

/// Upstream-facing label for an importer format.
#[must_use]
pub fn format_label(format: ImportFormat) -> &'static str {
    match format {
        ImportFormat::Html => "HTML file",
        ImportFormat::PlainText => "Plain text file",
        ImportFormat::Markdown => "Markdown file",
        ImportFormat::Tomboy => "Tomboy / Gnote note XML",
        ImportFormat::Zim => "ZimWiki notebook (folder)",
        ImportFormat::KeepNote => "KeepNote notebook (folder)",
        ImportFormat::Mempad => "Mempad .lst",
        ImportFormat::IndentedList => "Indented plain-text outline",
        ImportFormat::Treepad => "Treepad outline",
        ImportFormat::Leo => "Leo outline XML",
        ImportFormat::RedNotebook => "RedNotebook HTML export",
        ImportFormat::NoteCase => "NoteCase HTML export",
        ImportFormat::Auto => "Auto-detect",
    }
}

/// Parent target chosen in the import dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportParentChoice {
    /// Attach to the document root.
    Root,
    /// Attach under the currently selected node (resolved by the wiring layer).
    SelectedNode,
}

/// Confirmed import dialog values, directly mappable onto an [`ImportRequest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDialogResult {
    /// Resolved importer format.
    pub format: ImportFormat,
    /// Chosen parent target.
    pub parent: ImportParentChoice,
    /// Source file / directory path.
    pub source: PathBuf,
    /// Chosen encoding (`auto` by default).
    pub encoding: String,
    /// Whether to overwrite an existing destination on apply.
    pub overwrite: bool,
}

/// Recorded close result of the import dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportDialogOutcome {
    /// Affirmative close carrying the confirmed values.
    Confirmed(ImportDialogResult),
    /// Dismissive close (Cancel / Escape).
    Cancelled,
}

/// Import dialog state machine.
#[derive(Debug, Clone)]
pub struct ImportDialogState {
    format_index: usize,
    parent: ImportParentChoice,
    source: String,
    encoding: String,
    overwrite: bool,
    error: Option<String>,
    outcome: Option<ImportDialogOutcome>,
}

impl ImportDialogState {
    /// Build the dialog with the first format, root parent, auto encoding.
    pub fn new() -> Self {
        Self {
            format_index: 0,
            parent: ImportParentChoice::Root,
            source: String::new(),
            encoding: IMPORT_ENCODINGS[0].to_owned(),
            overwrite: false,
            error: None,
            outcome: None,
        }
    }

    /// Offered importer formats (12).
    #[must_use]
    pub fn formats(&self) -> &[ImportFormat] {
        &IMPORT_FORMATS
    }

    /// Currently selected format.
    #[must_use]
    pub fn format(&self) -> ImportFormat {
        IMPORT_FORMATS[self.format_index]
    }

    /// Currently selected parent choice.
    #[must_use]
    pub fn parent(&self) -> ImportParentChoice {
        self.parent
    }

    /// Source path text as typed.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Chosen encoding.
    #[must_use]
    pub fn encoding(&self) -> &str {
        &self.encoding
    }

    /// Overwrite confirmation flag.
    #[must_use]
    pub fn overwrite(&self) -> bool {
        self.overwrite
    }

    /// Field error, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<&ImportDialogOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Select a format by index; out-of-range indices are rejected.
    pub fn select_format(&mut self, index: usize) {
        if index < IMPORT_FORMATS.len() {
            self.format_index = index;
            self.error = None;
        }
    }

    /// Select a format directly.
    pub fn set_format(&mut self, format: ImportFormat) {
        if let Some(index) = IMPORT_FORMATS
            .iter()
            .position(|candidate| *candidate == format)
        {
            self.format_index = index;
            self.error = None;
        }
    }

    /// Choose the parent target.
    pub fn set_parent(&mut self, parent: ImportParentChoice) {
        self.parent = parent;
    }

    /// Replace the source path text.
    pub fn set_source(&mut self, raw: &str) {
        self.source = raw.to_owned();
        self.error = None;
    }

    /// Choose an encoding; unknown encodings are rejected and recorded.
    pub fn set_encoding(&mut self, encoding: &str) {
        if IMPORT_ENCODINGS.contains(&encoding) {
            self.encoding = encoding.to_owned();
            self.error = None;
        } else {
            self.error = Some(format!("Unknown encoding: {encoding}"));
        }
    }

    /// Set the overwrite confirmation flag.
    pub fn set_overwrite(&mut self, overwrite: bool) {
        self.overwrite = overwrite;
    }

    /// Validate the typed values.
    pub fn validate(&self) -> Result<(), String> {
        if self.source.trim().is_empty() {
            return Err("Source path is required.".to_owned());
        }
        Ok(())
    }

    /// Confirm the dialog; validation failure keeps it open.
    pub fn confirm(&mut self) -> Option<ImportDialogOutcome> {
        match self.validate() {
            Ok(()) => {
                let result = ImportDialogResult {
                    format: self.format(),
                    parent: self.parent,
                    source: PathBuf::from(self.source.trim()),
                    encoding: self.encoding.clone(),
                    overwrite: self.overwrite,
                };
                let outcome = ImportDialogOutcome::Confirmed(result);
                self.outcome = Some(outcome.clone());
                Some(outcome)
            }
            Err(message) => {
                self.error = Some(message);
                None
            }
        }
    }

    /// Dismiss without confirming.
    pub fn cancel(&mut self) -> Option<ImportDialogOutcome> {
        self.outcome = Some(ImportDialogOutcome::Cancelled);
        self.outcome.clone()
    }

    /// Map the confirmed values onto an [`ImportRequest`]. The selected-node
    /// parent requires the wiring layer to supply the active [`NodeId`].
    pub fn to_import_request(&self, selected: Option<NodeId>) -> Result<ImportRequest, String> {
        let parent = match self.parent {
            ImportParentChoice::Root => ImportParent::Root,
            ImportParentChoice::SelectedNode => {
                let id = selected.ok_or_else(|| "Selected node is required.".to_owned())?;
                ImportParent::SelectedNode(id)
            }
        };
        Ok(ImportRequest {
            format: self.format(),
            source: PathBuf::from(self.source.trim()),
            parent,
        })
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<ImportDialogOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => self.cancel(),
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev | FrameAction::None => None,
        }
    }
}

impl Default for ImportDialogState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Export dialog
// ---------------------------------------------------------------------------

/// Offered output formats (txt / html / pdf).
pub const EXPORT_FORMATS: [ExportFormat; 3] =
    [ExportFormat::Txt, ExportFormat::Html, ExportFormat::Pdf];

/// Offered export scopes.
pub const EXPORT_SCOPES: [ExportScope; 3] = [
    ExportScope::CurrentNode,
    ExportScope::NodeAndSubnodes,
    ExportScope::AllTree,
];

/// Upstream-facing label for an export format.
#[must_use]
pub fn export_format_label(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Txt => "Plain text (.txt)",
        ExportFormat::Html => "HTML (directory / single file)",
        ExportFormat::Pdf => "PDF document (.pdf)",
    }
}

/// Upstream-facing label for an export scope.
#[must_use]
pub fn export_scope_label(scope: ExportScope) -> &'static str {
    match scope {
        ExportScope::CurrentNode => "Selected node only",
        ExportScope::NodeAndSubnodes => "Selected node and its subnodes",
        ExportScope::AllTree => "Whole tree",
    }
}

/// Confirmed export dialog values, directly mappable onto an [`ExportRequest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportDialogResult {
    /// Output format.
    pub format: ExportFormat,
    /// Output scope.
    pub scope: ExportScope,
    /// Target directory holding the output file / directory.
    pub target_dir: PathBuf,
    /// Concatenate into a single file where the format supports it.
    pub single_file: bool,
    /// Prefix each exported node with its name heading.
    pub include_node_name: bool,
    /// Start each node on a new PDF page.
    pub new_node_page: bool,
    /// Overwrite an existing destination.
    pub overwrite: bool,
}

/// Recorded close result of the export dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportDialogOutcome {
    /// Affirmative close carrying the confirmed values.
    Confirmed(ExportDialogResult),
    /// Dismissive close (Cancel / Escape).
    Cancelled,
}

/// Export dialog state machine.
#[derive(Debug, Clone)]
pub struct ExportDialogState {
    format_index: usize,
    scope_index: usize,
    target_dir: String,
    single_file: bool,
    include_node_name: bool,
    new_node_page: bool,
    overwrite: bool,
    error: Option<String>,
    outcome: Option<ExportDialogOutcome>,
}

impl ExportDialogState {
    /// Build the dialog: TXT format, whole tree, node name included, no
    /// overwrite by default.
    pub fn new() -> Self {
        Self {
            format_index: 0,
            scope_index: 2,
            target_dir: String::new(),
            single_file: false,
            include_node_name: true,
            new_node_page: false,
            overwrite: false,
            error: None,
            outcome: None,
        }
    }

    /// Offered formats.
    #[must_use]
    pub fn formats(&self) -> &[ExportFormat] {
        &EXPORT_FORMATS
    }

    /// Offered scopes.
    #[must_use]
    pub fn scopes(&self) -> &[ExportScope] {
        &EXPORT_SCOPES
    }

    /// Current format.
    #[must_use]
    pub fn format(&self) -> ExportFormat {
        EXPORT_FORMATS[self.format_index]
    }

    /// Current scope.
    #[must_use]
    pub fn scope(&self) -> ExportScope {
        EXPORT_SCOPES[self.scope_index]
    }

    /// Target directory text as typed.
    #[must_use]
    pub fn target_dir(&self) -> &str {
        &self.target_dir
    }

    /// Single-file flag.
    #[must_use]
    pub fn single_file(&self) -> bool {
        self.single_file
    }

    /// Node-name heading flag.
    #[must_use]
    pub fn include_node_name(&self) -> bool {
        self.include_node_name
    }

    /// New-page-per-node flag (PDF).
    #[must_use]
    pub fn new_node_page(&self) -> bool {
        self.new_node_page
    }

    /// Overwrite flag.
    #[must_use]
    pub fn overwrite(&self) -> bool {
        self.overwrite
    }

    /// Field error, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<&ExportDialogOutcome> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Select a format by index; out-of-range rejected.
    pub fn select_format(&mut self, index: usize) {
        if index < EXPORT_FORMATS.len() {
            self.format_index = index;
            self.error = None;
        }
    }

    /// Select a scope by index; out-of-range rejected.
    pub fn select_scope(&mut self, index: usize) {
        if index < EXPORT_SCOPES.len() {
            self.scope_index = index;
            self.error = None;
        }
    }

    /// Replace the target directory text.
    pub fn set_target_dir(&mut self, raw: &str) {
        self.target_dir = raw.to_owned();
        self.error = None;
    }

    /// Set the single-file flag.
    pub fn set_single_file(&mut self, value: bool) {
        self.single_file = value;
    }

    /// Set the node-name heading flag.
    pub fn set_include_node_name(&mut self, value: bool) {
        self.include_node_name = value;
    }

    /// Set the new-page-per-node flag.
    pub fn set_new_node_page(&mut self, value: bool) {
        self.new_node_page = value;
    }

    /// Set the overwrite flag.
    pub fn set_overwrite(&mut self, value: bool) {
        self.overwrite = value;
    }

    /// Validate the typed values.
    pub fn validate(&self) -> Result<(), String> {
        if self.target_dir.trim().is_empty() {
            return Err("Target directory is required.".to_owned());
        }
        Ok(())
    }

    /// Confirm the dialog; validation failure keeps it open.
    pub fn confirm(&mut self) -> Option<ExportDialogOutcome> {
        match self.validate() {
            Ok(()) => {
                let result = ExportDialogResult {
                    format: self.format(),
                    scope: self.scope(),
                    target_dir: PathBuf::from(self.target_dir.trim()),
                    single_file: self.single_file,
                    include_node_name: self.include_node_name,
                    new_node_page: self.new_node_page,
                    overwrite: self.overwrite,
                };
                let outcome = ExportDialogOutcome::Confirmed(result);
                self.outcome = Some(outcome.clone());
                Some(outcome)
            }
            Err(message) => {
                self.error = Some(message);
                None
            }
        }
    }

    /// Dismiss without confirming.
    pub fn cancel(&mut self) -> Option<ExportDialogOutcome> {
        self.outcome = Some(ExportDialogOutcome::Cancelled);
        self.outcome.clone()
    }

    /// Map the confirmed values onto an [`ExportRequest`]. `document_basename`
    /// is the source file name (with extension); `selected` resolves the
    /// node-restricted scopes. `roots` / `include_subnodes` / basename on the
    /// lower options are filled by the controller from the scope.
    pub fn to_export_request<'a>(
        &self,
        document: &'a ct_core::Document,
        document_basename: &str,
        selected: Option<NodeId>,
    ) -> Result<ExportRequest<'a>, String> {
        self.validate()?;
        if document_basename.trim().is_empty() {
            return Err("Document basename is required.".to_owned());
        }

        let txt_options = TxtExportOptions {
            include_node_name: self.include_node_name,
            subfolders: !self.single_file,
            exclude_node_id: false,
            include_empty_parents: false,
            single_file: self.single_file,
            overwrite: self.overwrite,
        };
        let html_options = HtmlExportOptions {
            roots: None,
            include_subnodes: self.scope() != ExportScope::CurrentNode,
            include_node_name: self.include_node_name,
            index_in_page: true,
            single_file: self.single_file,
            overwrite: self.overwrite,
            document_basename: document_basename.to_owned(),
        };
        let pdf_options = PdfExportOptions {
            roots: None,
            include_subnodes: self.scope() != ExportScope::CurrentNode,
            include_node_name: self.include_node_name,
            new_node_page: self.new_node_page,
            overwrite: self.overwrite,
            document_basename: document_basename.to_owned(),
        };

        Ok(ExportRequest {
            format: self.format(),
            scope: self.scope(),
            document,
            document_basename: document_basename.to_owned(),
            target_dir: PathBuf::from(self.target_dir.trim()),
            selected,
            txt_options,
            html_options,
            pdf_options,
        })
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<ExportDialogOutcome> {
        match classify_frame_key(key) {
            FrameAction::Cancel => self.cancel(),
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev | FrameAction::None => None,
        }
    }
}

impl Default for ExportDialogState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Print page setup
// ---------------------------------------------------------------------------

/// Paper size offered in the page-setup dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperSize {
    /// A4, 210 × 297 mm.
    A4,
    /// A5, 148 × 210 mm.
    A5,
    /// US Letter, 215.9 × 279.4 mm.
    Letter,
}

impl PaperSize {
    /// All offered paper sizes.
    #[must_use]
    pub const fn all() -> [Self; 3] {
        [Self::A4, Self::A5, Self::Letter]
    }

    /// Dimensions in millimetres, before orientation is applied.
    #[must_use]
    pub fn dims_mm(self) -> (f32, f32) {
        match self {
            Self::A4 => (210.0, 297.0),
            Self::A5 => (148.0, 210.0),
            Self::Letter => (215.9, 279.4),
        }
    }

    /// Upstream-facing label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::A4 => "A4 (210 × 297 mm)",
            Self::A5 => "A5 (148 × 210 mm)",
            Self::Letter => "Letter (215.9 × 279.4 mm)",
        }
    }
}

/// Page orientation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Tall page: paper height stays the larger dimension.
    Portrait,
    /// Wide page: paper width stays the larger dimension.
    Landscape,
}

impl Orientation {
    /// All offered orientations.
    #[must_use]
    pub const fn all() -> [Self; 2] {
        [Self::Portrait, Self::Landscape]
    }

    /// Upstream-facing label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Portrait => "Portrait",
            Self::Landscape => "Landscape",
        }
    }
}

/// Page margins in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageMargins {
    /// Top margin (mm).
    pub top: f32,
    /// Right margin (mm).
    pub right: f32,
    /// Bottom margin (mm).
    pub bottom: f32,
    /// Left margin (mm).
    pub left: f32,
}

impl PageMargins {
    /// Build a margin set from four mm values.
    #[must_use]
    pub fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }
}

/// Confirmed page-setup values carried to the PDF export path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrintSetup {
    /// Selected paper size.
    pub paper: PaperSize,
    /// Selected orientation.
    pub orientation: Orientation,
    /// Page margins (mm).
    pub margins: PageMargins,
    /// Scale percentage (10–200).
    pub scale_percent: u32,
}

/// Page-setup state machine.
#[derive(Debug, Clone)]
pub struct PrintPageSetupState {
    paper_index: usize,
    orientation: Orientation,
    margins: PageMargins,
    scale_percent: u32,
    error: Option<String>,
    outcome: Option<PrintSetup>,
}

impl PrintPageSetupState {
    /// Build the default setup: A4 portrait, 20 mm margins, 100% scale.
    pub fn new() -> Self {
        Self {
            paper_index: 0,
            orientation: Orientation::Portrait,
            margins: PageMargins::new(20.0, 20.0, 20.0, 20.0),
            scale_percent: 100,
            error: None,
            outcome: None,
        }
    }

    /// Current paper size.
    #[must_use]
    pub fn paper(&self) -> PaperSize {
        PaperSize::all()[self.paper_index]
    }

    /// Current orientation.
    #[must_use]
    pub fn orientation(&self) -> Orientation {
        self.orientation
    }

    /// Current margins.
    #[must_use]
    pub fn margins(&self) -> PageMargins {
        self.margins
    }

    /// Current scale percentage.
    #[must_use]
    pub fn scale_percent(&self) -> u32 {
        self.scale_percent
    }

    /// Field error, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<&PrintSetup> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Select paper by index; out-of-range rejected.
    pub fn select_paper(&mut self, index: usize) {
        if index < PaperSize::all().len() {
            self.paper_index = index;
            self.error = None;
        }
    }

    /// Choose orientation.
    pub fn set_orientation(&mut self, orientation: Orientation) {
        self.orientation = orientation;
    }

    /// Replace all four margins; values are validated on confirm.
    pub fn set_margins(&mut self, margins: PageMargins) {
        self.margins = margins;
        self.error = None;
    }

    /// Set the scale percentage; validated on confirm.
    pub fn set_scale(&mut self, scale_percent: u32) {
        self.scale_percent = scale_percent;
        self.error = None;
    }

    /// Validate margins (0–100 mm) and scale (10–200 %).
    pub fn validate(&self) -> Result<(), String> {
        let valid = [
            self.margins.top,
            self.margins.right,
            self.margins.bottom,
            self.margins.left,
        ]
        .iter()
        .all(|&value| (0.0..=100.0).contains(&value));
        if !valid {
            return Err("Margins must be between 0 and 100 mm.".to_owned());
        }
        if !(10..=200).contains(&self.scale_percent) {
            return Err("Scale must be between 10 and 200 percent.".to_owned());
        }
        Ok(())
    }

    /// Collect the confirmed setup.
    #[must_use]
    pub fn to_print_setup(&self) -> PrintSetup {
        PrintSetup {
            paper: self.paper(),
            orientation: self.orientation,
            margins: self.margins,
            scale_percent: self.scale_percent,
        }
    }

    /// Confirm the dialog; validation failure keeps it open.
    pub fn confirm(&mut self) -> Option<PrintSetup> {
        match self.validate() {
            Ok(()) => {
                let setup = self.to_print_setup();
                self.outcome = Some(setup);
                Some(setup)
            }
            Err(message) => {
                self.error = Some(message);
                None
            }
        }
    }

    /// Dismiss without confirming.
    pub fn cancel(&mut self) {
        self.outcome = None;
    }

    /// Route a frame keystroke: `Enter` confirms, `Escape` cancels.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<PrintSetup> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.cancel();
                None
            }
            FrameAction::Confirm => self.confirm(),
            FrameAction::FocusNext | FrameAction::FocusPrev | FrameAction::None => None,
        }
    }
}

impl Default for PrintPageSetupState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Backup / restore dialog
// ---------------------------------------------------------------------------

/// Action requested by the backup dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupAction {
    /// Create a backup of the current document now.
    BackupNow,
    /// Restore the document from the backup at the given path.
    Restore(PathBuf),
    /// Close the dialog without acting.
    Close,
}

/// Confirmed backup dialog values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupDialogResult {
    /// Requested action.
    pub action: BackupAction,
    /// Policy shown in the dialog and applied to the action.
    pub policy: BackupPolicy,
}

/// Backup dialog state machine.
#[derive(Debug, Clone)]
pub struct BackupDialogState {
    policy: BackupPolicy,
    restore_path: String,
    restore_approved: bool,
    error: Option<String>,
    outcome: Option<BackupDialogResult>,
}

impl BackupDialogState {
    /// Build the dialog over the supplied retention/location policy.
    pub fn new(policy: BackupPolicy) -> Self {
        Self {
            policy,
            restore_path: String::new(),
            restore_approved: false,
            error: None,
            outcome: None,
        }
    }

    /// Displayed backup policy.
    #[must_use]
    pub fn policy(&self) -> &BackupPolicy {
        &self.policy
    }

    /// Restore path text as typed.
    #[must_use]
    pub fn restore_path(&self) -> &str {
        &self.restore_path
    }

    /// Whether the restore overwrite has been confirmed.
    #[must_use]
    pub fn restore_approved(&self) -> bool {
        self.restore_approved
    }

    /// Field error, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Recorded close result, if any.
    #[must_use]
    pub fn outcome(&self) -> Option<&BackupDialogResult> {
        self.outcome.as_ref()
    }

    /// Whether the dialog is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    /// Replace the restore path text.
    pub fn set_restore_path(&mut self, raw: &str) {
        self.restore_path = raw.to_owned();
        self.restore_approved = false;
        self.error = None;
    }

    /// Request an immediate backup.
    pub fn backup_now(&mut self) -> BackupDialogResult {
        let result = BackupDialogResult {
            action: BackupAction::BackupNow,
            policy: self.policy.clone(),
        };
        self.outcome = Some(result.clone());
        result
    }

    /// Approve the restore overwrite (second step of the question flow).
    pub fn approve_restore(&mut self) {
        self.restore_approved = true;
        self.error = None;
    }

    /// Validate the restore path.
    pub fn validate_restore(&self) -> Result<(), String> {
        if self.restore_path.trim().is_empty() {
            return Err("Backup path is required to restore.".to_owned());
        }
        if !self.restore_approved {
            return Err("Restore overwrites the current document; confirm.".to_owned());
        }
        Ok(())
    }

    /// Request a restore; the first call flags the overwrite confirmation,
    /// the second after [`Self::approve_restore`] records the result.
    pub fn request_restore(&mut self) -> Option<BackupDialogResult> {
        match self.validate_restore() {
            Ok(()) => {
                let result = BackupDialogResult {
                    action: BackupAction::Restore(PathBuf::from(self.restore_path.trim())),
                    policy: self.policy.clone(),
                };
                self.outcome = Some(result.clone());
                Some(result)
            }
            Err(message) => {
                self.error = Some(message);
                None
            }
        }
    }

    /// Close the dialog without acting.
    pub fn close(&mut self) -> BackupDialogResult {
        let result = BackupDialogResult {
            action: BackupAction::Close,
            policy: self.policy.clone(),
        };
        self.outcome = Some(result.clone());
        result
    }

    /// Route a frame keystroke: `Escape` closes; other keys are dialog-local.
    pub fn apply_key(&mut self, key: &DialogKey) -> Option<BackupDialogResult> {
        match classify_frame_key(key) {
            FrameAction::Cancel => {
                self.close();
                self.outcome.clone()
            }
            FrameAction::Confirm
            | FrameAction::FocusNext
            | FrameAction::FocusPrev
            | FrameAction::None => None,
        }
    }
}

// ---------------------------------------------------------------------------
// GPUI projections
// ---------------------------------------------------------------------------

fn base_spec(title: &str, accept: &str) -> DialogFrameSpec {
    let mut spec = DialogFrameSpec::new(title);
    spec.width = 520.0;
    spec.buttons = vec![
        DialogButton::new(accept, DialogButtonRole::Positive).with_default(true),
        DialogButton::new("Cancel", DialogButtonRole::Negative),
    ];
    spec.default_button = Some(0);
    spec
}

/// GPUI projection of [`PathPickerState`].
pub struct PathPickerDialog {
    state: PathPickerState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<IoDialogCallback<PathPickerOutcome>>,
}

impl PathPickerDialog {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: PathPickerState,
        colors: ShellColors,
        i18n: I18n,
    ) -> Self {
        Self {
            state,
            colors,
            i18n,
            title: title.into(),
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &PathPickerState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: IoDialogCallback<PathPickerOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);

        let note = div().px(px(8.0)).py(px(4.0)).child(
            div()
                .child(
                    self.i18n
                        .tr("Built-in path input — not a native file chooser (B5 rfd blocked)."),
                )
                .text_color(dimmed),
        );

        let location = text_row(
            "Location",
            &self.state.current_dir().to_string_lossy(),
            fg,
            dimmed,
        );
        let filter = text_row("Filter", self.state.filter(), fg, dimmed);

        let mut rows = Vec::new();
        for entry in self.state.entries() {
            let label = if entry.is_dir {
                format!("{}/", entry.name)
            } else {
                entry.name.clone()
            };
            let row = div()
                .flex()
                .flex_row()
                .items_center()
                .px(px(8.0))
                .py(px(5.0))
                .text_color(fg)
                .child(div().child(label));
            rows.push(row);
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .px(px(8.0))
                    .py(px(5.0))
                    .child(div().child(self.i18n.tr("No entries.")).text_color(dimmed)),
            );
        }
        let list = div().flex().flex_col().children(rows);

        let file_row = text_row("File name", self.state.filename(), fg, dimmed);
        let mut body = div().flex().flex_col().gap(px(8.0)).child(note);
        body = body
            .child(location)
            .child(filter)
            .child(list)
            .child(file_row);
        if let Some(error) = self.state.error() {
            body = body.child(error_div(error));
        }
        body
    }
}

impl Render for PathPickerDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = base_spec(&self.title, self.state.mode().accept_label());
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx);
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

/// GPUI projection of [`ImportDialogState`].
pub struct ImportDialog {
    state: ImportDialogState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<IoDialogCallback<ImportDialogOutcome>>,
}

impl ImportDialog {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: ImportDialogState,
        colors: ShellColors,
        i18n: I18n,
    ) -> Self {
        Self {
            state,
            colors,
            i18n,
            title: title.into(),
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &ImportDialogState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: IoDialogCallback<ImportDialogOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => {
                self.state.cancel();
            }
            DialogOutcome::Custom(_) => {}
        }
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let state = &self.state;

        let parent_label = match state.parent() {
            ImportParentChoice::Root => "Document root",
            ImportParentChoice::SelectedNode => "Selected node",
        };
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(text_row("Format", format_label(state.format()), fg, dimmed))
            .child(text_row("Parent", parent_label, fg, dimmed))
            .child(text_row("Source", state.source(), fg, dimmed))
            .child(text_row("Encoding", state.encoding(), fg, dimmed));
        if let Some(error) = state.error() {
            body = body.child(error_div(error));
        }
        body
    }
}

impl Render for ImportDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = base_spec(&self.title, "Import");
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx);
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

/// GPUI projection of [`ExportDialogState`].
pub struct ExportDialog {
    state: ExportDialogState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<IoDialogCallback<ExportDialogOutcome>>,
}

impl ExportDialog {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: ExportDialogState,
        colors: ShellColors,
        i18n: I18n,
    ) -> Self {
        Self {
            state,
            colors,
            i18n,
            title: title.into(),
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &ExportDialogState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: IoDialogCallback<ExportDialogOutcome>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => {
                self.state.cancel();
            }
            DialogOutcome::Custom(_) => {}
        }
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let state = &self.state;

        let options = vec![
            state.single_file().then_some("Single file"),
            state.include_node_name().then_some("Node name heading"),
            state.new_node_page().then_some("New page per node"),
            state.overwrite().then_some("Overwrite"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");

        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(text_row(
                "Format",
                export_format_label(state.format()),
                fg,
                dimmed,
            ))
            .child(text_row(
                "Scope",
                export_scope_label(state.scope()),
                fg,
                dimmed,
            ))
            .child(text_row("Target", state.target_dir(), fg, dimmed))
            .child(text_row("Options", &options, fg, dimmed));
        if let Some(error) = state.error() {
            body = body.child(error_div(error));
        }
        body
    }
}

impl Render for ExportDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = base_spec(&self.title, "Export");
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx);
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

/// GPUI projection of [`PrintPageSetupState`].
pub struct PrintPageSetupDialog {
    state: PrintPageSetupState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<IoDialogCallback<PrintSetup>>,
}

impl PrintPageSetupDialog {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: PrintPageSetupState,
        colors: ShellColors,
        i18n: I18n,
    ) -> Self {
        Self {
            state,
            colors,
            i18n,
            title: title.into(),
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &PrintPageSetupState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: IoDialogCallback<PrintSetup>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.confirm();
            }
            DialogOutcome::Cancelled => self.state.cancel(),
            DialogOutcome::Custom(_) => {}
        }
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let state = &self.state;
        let margins = state.margins();
        let margins_text = format!(
            "top {:.0} / right {:.0} / bottom {:.0} / left {:.0} mm",
            margins.top, margins.right, margins.bottom, margins.left
        );
        let note = div().px(px(8.0)).py(px(4.0)).child(
            div()
                .child(self.i18n.tr(
                    "Real printer output is blocked (P16.3); this setup feeds the PDF export path.",
                ))
                .text_color(dimmed),
        );
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(note)
            .child(text_row("Paper", state.paper().label(), fg, dimmed))
            .child(text_row(
                "Orientation",
                state.orientation().label(),
                fg,
                dimmed,
            ))
            .child(text_row("Margins", &margins_text, fg, dimmed))
            .child(text_row(
                "Scale",
                &format!("{}%", state.scale_percent()),
                fg,
                dimmed,
            ));
        if let Some(error) = state.error() {
            body = body.child(error_div(error));
        }
        body
    }
}

impl Render for PrintPageSetupDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = base_spec(&self.title, "OK");
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx);
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}

/// GPUI projection of [`BackupDialogState`].
pub struct BackupDialog {
    state: BackupDialogState,
    colors: ShellColors,
    i18n: I18n,
    title: String,
    on_outcome: Option<IoDialogCallback<BackupDialogResult>>,
}

impl BackupDialog {
    /// Construct the view over a state machine.
    pub fn new(
        title: impl Into<String>,
        state: BackupDialogState,
        colors: ShellColors,
        i18n: I18n,
    ) -> Self {
        Self {
            state,
            colors,
            i18n,
            title: title.into(),
            on_outcome: None,
        }
    }

    /// Read-only access to the state machine.
    #[must_use]
    pub fn state(&self) -> &BackupDialogState {
        &self.state
    }

    /// Attach the outcome callback.
    pub fn set_on_outcome(&mut self, callback: IoDialogCallback<BackupDialogResult>) {
        self.on_outcome = Some(callback);
    }

    fn apply_frame_outcome(
        &mut self,
        outcome: DialogOutcome,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        match outcome {
            DialogOutcome::Confirmed => {
                self.state.backup_now();
            }
            DialogOutcome::Cancelled => {
                self.state.close();
            }
            DialogOutcome::Custom(_) => {
                self.state.request_restore();
            }
        }
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
    }

    /// Public root key forward entry.
    pub fn handle_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = DialogKey::from_parts(
            keystroke.key.clone(),
            keystroke.key_char.as_deref(),
            keystroke.modifiers.shift,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.platform,
        );
        self.state.apply_key(&key);
        if let Some(callback) = &self.on_outcome {
            callback(self.state.outcome().cloned(), window);
        }
        cx.notify();
    }

    fn render_body(&self) -> Div {
        let fg = rgba(self.colors.foreground, 1.0);
        let dimmed = rgba(self.colors.foreground, 0.6);
        let state = &self.state;
        let policy = state.policy();
        let policy_text = match &policy.backup_dir {
            Some(dir) => format!("keep {} slots, dir {}", policy.keep, dir.display()),
            None => format!("keep {} slots, next to document", policy.keep),
        };
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(text_row("Policy", &policy_text, fg, dimmed))
            .child(text_row("Restore from", state.restore_path(), fg, dimmed));
        if let Some(error) = state.error() {
            body = body.child(error_div(error));
        }
        body
    }
}

impl BackupDialog {
    fn backup_spec(&self) -> DialogFrameSpec {
        let mut spec = DialogFrameSpec::new(self.title.clone());
        spec.width = 520.0;
        spec.buttons = vec![
            DialogButton::new("Back Up Now", DialogButtonRole::Positive).with_default(true),
            DialogButton::new("Restore", DialogButtonRole::Other),
            DialogButton::new("Close", DialogButtonRole::Negative),
        ];
        spec.default_button = Some(0);
        spec
    }
}

impl Render for BackupDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = self.backup_spec();
        let body = self.render_body();
        let mut shell = DialogFrameShell::new(spec, self.colors, self.i18n.clone());

        let entity = cx.entity().clone();
        let root_entity = entity.clone();
        shell.set_on_outcome(Arc::new(move |outcome: DialogOutcome, window, app| {
            entity.update(app, |view, cx| {
                view.apply_frame_outcome(outcome, window, cx);
            });
        }));

        shell
            .render(body)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                root_entity.update(cx, |view, cx| view.handle_key(event, window, cx));
            })
    }
}
