#![forbid(unsafe_code)]

//! Editor engine: gpui-rich binding, tables, codeboxes, lists, images, clipboard.

pub mod bridge;
pub mod char_format;
pub mod clipboard;
pub mod clipboard_provider;
pub mod codebox_edit;
pub mod find;
pub mod ime;
pub mod list_edit;
pub mod object_edit;
pub mod offsets;
pub mod paragraph_edit;
pub mod render;
pub mod section;
pub mod selection;
pub mod table_edit;
pub mod table_service;
pub mod text_input;
pub mod txn;

pub use bridge::{core_to_rich, rich_to_core};
pub use char_format::{
    CharFormatEditor, CharFormatError, CharFormatOp, CharFormatService, DocRange, FormatProp,
    FormatState,
};
pub use clipboard::{
    ACCEPTED_IMAGE_MIMES, ClipFormat, ClipHost, ClipImage, ClipboardError, ClipboardService,
    CopyPayload, FallbackHost, LocalUriKind, PasteOutcome, ResolvedUri, content_from_plain,
    unwrap_win32_html,
};
pub use clipboard_provider::{ClipboardProvider, NullProvider};
pub use codebox_edit::{
    CodeBoxDefaults, CodeBoxEditService, CodeBoxError, CodeBoxProps, CodeBoxTarget, PERCENT_MAX,
    PERCENT_MIN, PERCENT_WIDTH_STEP, PIXEL_HEIGHT_STEP, PIXEL_WIDTH_STEP, SizeDelta, SizeUnit,
};
pub use ct_search::{
    MatchField, MatchLocation, ReplaceReport, SearchError, SearchMatch, SearchOptions,
};
pub use find::{Direction, FindController, FindError, FindService, FindSession, Scope};
pub use ime::{HeadlessIme, ImeStatus, ScreenRect, TextInputHost};
pub use list_edit::{
    BULLET_CHARS, IndentConfig, ListEditError, ListEditService, ListInfo, ListType, NUM_SEPARATORS,
    SPACES_PER_LEVEL, TODO_CHARS,
};
pub use object_edit::{
    ImageSize, MAX_EMB_FILE_BYTES, ObjectCopy, ObjectEditService, ObjectError, ObjectKind,
    ObjectTarget,
};
pub use offsets::{byte_to_scalar, scalar_to_byte, scalar_to_utf16, utf16_len, utf16_to_scalar};
pub use paragraph_edit::ParagraphEditService;
pub use render::editable::{EditablePane, install_editor_keybindings};
pub use render::model::{BaseStyle, RenderBlock, RenderNode, RenderObject};
pub use render::pane::ReadonlyPane;
pub use section::{EditKind, SectionBinding, SectionError, SectionViewCache, ViewHandle};
pub use selection::{Affinity, DocPos, TextSelection, resolve_pos};
pub use table_edit::{CellPos, NavDir, TableEditError, TableGrid};
pub use table_service::{TableChange, TableEditService, TableHost, TableHostView};
pub use text_input::{
    EditGroup, EditOutcome, EditPolicy, InputRange, PreeditState, TextInputError, TextInputService,
};
pub use txn::{Savepoint, TxnController};

// Re-exported gpui-rich command/navigation types so ct-ui can drive the
// editable pane without depending on gpui-rich directly. Names are prefixed
// where they would collide with the ct-search re-exports above.
pub use gpui_rich::gpui::view::ActiveTableContext;
pub use gpui_rich::model::block::{BlockId, ColumnSpec, ListKind, NumberStyle};
pub use gpui_rich::model::command::{
    CommandOutcome, CommandSource, InteractionPolicy, MarkKind, MoveDirection, MoveUnit,
    RichCommand,
};
pub use gpui_rich::model::edit::GridCommand;
pub use gpui_rich::model::inline::InlineObjectId;
pub use gpui_rich::model::navigation::{
    NavigationCommand, SearchOptions as RichSearchOptions, SearchState as RichSearchState,
};
pub use gpui_rich::model::style::{InlineStyle, LinkTarget, TextAlign};
