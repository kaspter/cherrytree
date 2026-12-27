//! Clipboard service (T5.9).
//!
//! Pure logic layer over [`ct_core::NodeContent`]: copy / cut / paste of internal
//! rich markup, HTML fragments, plain text, image bytes and URI / file lists.
//!
//! Spec: `docs/rust/spec/clipboard-edit.md` v1.0. This module deliberately keeps
//! no GPUI view, no transaction internals and no text buffer:
//!
//! * Selection range, caret affinity and insertion point belong to the T5.3 view
//!   layer (not implemented here); this service identifies changes by scalar
//!   character offsets.
//! * Undo/redo grouping (one `Atomic` step per paste / cut, `break_coalescing()`
//!   first, dirty marking) is owned by the T5.2 transaction layer; this module
//!   only reports whether a change was produced. `[T5.2-ALIGN]`
//! * The bridge (`bridge.rs`) owns core ↔ rich mapping; this module never
//!   constructs a gpui-rich document. `[T5.1-ALIGN]`
//! * The system clipboard backend is behind the [`ClipboardProvider`] trait;
//!   the v1 placeholder is a no-op (`KD-CB-03`, arboard not approved). `[OBS-03]`
//!
//! v1 boundaries (spec §1.2): blob persistence / anchor reference wiring belongs
//! to T5.8; structured table paste belongs to T5.7; code-box paste belongs to
//! T5.6; RTF is not exchanged (`KD-CB-01`). No new third-party dependency is
//! introduced.

#![forbid(unsafe_code)]

use ct_core::{AnchoredObject, Block, ImagePng, Justification, NodeContent, SpanStyle, TextSpan};
use ct_format::{LinkTarget, parse_node_markup, render_node_markup};

use crate::char_format::DocRange;

// ---------------------------------------------------------------------------
// Data model
// ---------------------------------------------------------------------------

/// Accepted image MIME set, aligned with upstream `ct_const.h:TARGETS_IMAGES`
/// (`ct_clipboard.cc:431-435`; images rank last in paste priority).
pub const ACCEPTED_IMAGE_MIMES: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/bmp",
    "image/tiff",
    "image/webp",
    "image/x-MS-bmp",
    "image/x-bmp",
    "public.png",
    "public.jpeg",
    "public.tiff",
];

/// Web URL prefixes treated as web links when classifying a URI list entry
/// (`ct_const.h:WEB_LINK_STARTERS`).
const WEB_LINK_STARTERS: &[&str] = &["http://", "https://", "www.", "ftp://"];

/// Local image file extensions (case-insensitive) used to guess whether a local
/// file URI is an image when no filesystem hook is available.
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "bmp", "tiff", "tif", "webp"];

/// Raw image bytes carried on the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipImage {
    /// MIME type from the accepted set [`ACCEPTED_IMAGE_MIMES`].
    pub mime: String,
    /// Raw bytes, kept verbatim; never decoded and re-encoded (spec §3.4).
    pub bytes: Vec<u8>,
}

/// Code-box clipboard handoff payload (text + syntax language); consumed by the
/// T5.6 code-box path, not by this service (spec §3.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeboxPayload {
    /// Code box contents.
    pub text: String,
    /// Syntax highlighting language identifier.
    pub syntax: String,
}

/// One clipboard target format (`spec §7`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipFormat {
    /// Plain text.
    PlainText,
    /// Internal CT rich markup (`CTD_RICH`).
    RichMarkup,
    /// HTML fragment (plain `text/html` or Win32 `HTML Format`).
    Html,
    /// Raw image bytes with their MIME type.
    ImageBytes { mime: String, bytes: Vec<u8> },
    /// `text/uri-list` entries, one per line.
    UriList(Vec<String>),
}

/// Payload read from the clipboard (or built for writing to it).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CopyPayload {
    /// Plain text fallback (`NodeContent::plain_text()`).
    pub plain: String,
    /// Internal CT rich markup (`CTD_RICH`), same-app interop.
    pub rich_markup: Option<String>,
    /// HTML fragment. v1 copy-side writes `None` until the selection fragment
    /// renderer lands (`OBS-01`, `KD-CB-02`).
    pub html: Option<String>,
    /// Raw image bytes, when the copied selection is a single image anchor.
    pub image: Option<ClipImage>,
    /// URI / file-list entries (web links, local paths).
    pub uris: Vec<String>,
    /// Handoff to T5.6: code-box payload. v1 not consumed here.
    pub codebox: Option<CodeboxPayload>,
    /// Handoff to T5.7: serialized table snippet. v1 not consumed here.
    pub table: Option<String>,
}

impl CopyPayload {
    /// Whether no usable target is present (empty clipboard / unsupported
    /// target). Such a paste does not touch the document and must not be
    /// recorded as a transaction (spec §5.2).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.plain.is_empty()
            && self.rich_markup.is_none()
            && self.html.is_none()
            && self.image.is_none()
            && self.uris.is_empty()
            && self.codebox.is_none()
            && self.table.is_none()
    }
}

/// Result of a paste attempt (`spec §7`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteOutcome {
    /// Core content to insert at the current caret (rich markup / HTML / URI
    /// list built locally).
    Inserted(NodeContent),
    /// Plain text to insert; line splitting belongs to the T5.3 / pane layer.
    InsertedPlain(String),
    /// Image anchor inserted; carries its index in `NodeContent::anchors`.
    ImageInserted(usize),
    /// URI list entries inserted (link spans / local objects resolved locally).
    UriListInserted,
    /// Read-only node: paste refused, document and history unchanged.
    RejectedReadOnly,
    /// No supported target on the clipboard.
    UnsupportedTarget,
    /// Decode failed; the fallback plain text was inserted instead.
    DecodeFailedFallbackPlain(String),
}

/// Clipboard operation error (`spec §7`). Hand-written (the crate does not
/// depend on `thiserror`); `Send + Sync + 'static`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardError {
    /// Selection range outside the content bounds.
    OutOfRange,
    /// Read-only node refuses cut / paste.
    ReadOnly,
    /// System clipboard backend unavailable (`KD-CB-03` placeholder).
    BackendUnavailable,
    /// Payload decode failed.
    DecodeFailed,
    /// No supported target for the operation.
    UnsupportedTarget,
}

impl std::fmt::Display for ClipboardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutOfRange => write!(f, "selection range out of range"),
            Self::ReadOnly => write!(f, "node is read-only"),
            Self::BackendUnavailable => write!(f, "clipboard backend unavailable"),
            Self::DecodeFailed => write!(f, "clipboard payload decode failed"),
            Self::UnsupportedTarget => write!(f, "unsupported clipboard target"),
        }
    }
}

impl std::error::Error for ClipboardError {}

// ---------------------------------------------------------------------------
// Host boundary (HTML importer / local URI classification)
// ---------------------------------------------------------------------------

/// Resolution of a local file URI by the host layer. The trait performs no
/// filesystem access by itself; the pane/bridge adapter supplies the verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalUriKind {
    /// Directory.
    Directory,
    /// Regular file.
    File,
    /// Image file (inserted as an image object; blob read deferred to T5.8).
    ImageFile,
    /// Not recognizable as a local file/directory.
    Unknown,
}

/// Bridge-side host hooks (importer / filesystem boundary, `[T5.1-ALIGN]`).
///
/// The production adapter wraps `ct_import::parse_html` and the node filesystem
/// state; tests inject a stub so the pure layer never links `ct-import`.
pub trait ClipHost {
    /// Import an HTML fragment into core `NodeContent`.
    fn import_html(&self, html: &str) -> NodeContent;

    /// Classify a local URI / absolute path into a [`LocalUriKind`].
    fn local_uri_kind(&self, raw: &str) -> LocalUriKind;
}

/// Host fallback used by tests and by any wiring that has no importer yet.
/// HTML import degrades to plain text (OBS-01 / KD-CB-02); local URI kind is
/// guessed from the file extension.
#[derive(Debug, Clone, Copy, Default)]
pub struct FallbackHost;

impl ClipHost for FallbackHost {
    fn import_html(&self, html: &str) -> NodeContent {
        NodeContent::from_plain_text(html)
    }

    fn local_uri_kind(&self, raw: &str) -> LocalUriKind {
        let path = strip_file_scheme(raw);
        if image_extension(path) {
            LocalUriKind::ImageFile
        } else {
            LocalUriKind::Unknown
        }
    }
}

// ---------------------------------------------------------------------------
// Pure helpers
// ---------------------------------------------------------------------------

fn strip_file_scheme(raw: &str) -> &str {
    raw.strip_prefix("file://").unwrap_or(raw)
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push(((hi << 4) | lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn image_extension(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    IMAGE_EXTENSIONS.contains(&ext.as_str())
}

fn is_web_starter(raw: &str) -> bool {
    WEB_LINK_STARTERS.iter().any(|s| raw.starts_with(s))
}

/// Win32 `HTML Format` envelope: extract the inner fragment from the
/// `StartHTML/EndHTML/StartFragment/EndFragment` offsets, the
/// `<!--StartFragment-->` / `<!--EndFragment-->` comments, or fall back to the
/// whole payload (`tests_clipboard.cpp:53-78`, upstream `Win32HtmlFormat`).
///
/// `SourceURL` is parsed but never written back (spec §3.2). Offsets are byte
/// offsets into the envelope; malformed offsets fall back to the comment
/// markers, then to the whole payload.
#[must_use]
pub fn unwrap_win32_html(envelope: &str) -> String {
    let lines: Vec<&str> = envelope.lines().collect();
    let header = lines
        .iter()
        .take_while(|l| !l.contains("<html") && !l.contains("<body"))
        .count();

    let offsets: Vec<Option<usize>> = ["StartFragment:", "EndFragment:"]
        .iter()
        .map(|key| parse_offset(envelope, key))
        .collect();

    if let (Some(start), Some(end)) = (offsets[0], offsets[1])
        && start < end
        && end <= envelope.len()
    {
        return envelope[start..end].to_owned();
    }

    let start_marker = "<!--StartFragment-->";
    let end_marker = "<!--EndFragment-->";
    if let Some(start) = envelope.find(start_marker) {
        let fragment_start = start + start_marker.len();
        if let Some(end) = envelope[fragment_start..].find(end_marker) {
            return envelope[fragment_start..fragment_start + end].to_owned();
        }
    }

    // No envelope header was found (plain HTML fragment): return the whole
    // payload instead of slicing an empty tail.
    if header >= lines.len() {
        return envelope.to_owned();
    }
    lines[header..].join("\n")
}

fn parse_offset(envelope: &str, key: &str) -> Option<usize> {
    let pos = envelope.find(key)?;
    let rest = &envelope[pos + key.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<usize>().ok()
}

fn link_span(text: &str, link: String) -> TextSpan {
    let style = SpanStyle {
        link: Some(link),
        ..Default::default()
    };
    TextSpan::new(text, style)
}

/// Split plain text into one block per line; an empty text yields no blocks
/// (spec §3.3, upstream text paste `ct_parser_text`).
#[must_use]
pub fn content_from_plain(text: &str) -> NodeContent {
    if text.is_empty() {
        return NodeContent::default();
    }
    let blocks = text
        .split('\n')
        .map(|line| Block::new(None, vec![TextSpan::plain(line)]))
        .collect();
    NodeContent {
        blocks,
        anchors: Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// URI classification
// ---------------------------------------------------------------------------

/// A resolved URI / file-list entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedUri {
    /// Web link; `webs <url>` link property.
    Webs { url: String },
    /// Folder link; `fold <base64 path>`.
    Fold { path: String },
    /// Regular embedded-file link; `file <base64 path>`.
    File { path: String },
    /// Image file; object insertion deferred to T5.8 (blob read from FS).
    ImageFile { path: String },
    /// Not recognizable; kept verbatim as plain text.
    Plain(String),
}

fn classify(raw: &str, host: &dyn ClipHost) -> ResolvedUri {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return ResolvedUri::Plain(raw.to_owned());
    }
    if is_web_starter(trimmed) {
        return ResolvedUri::Webs {
            url: trimmed.to_owned(),
        };
    }
    let path = percent_decode(strip_file_scheme(trimmed));
    match host.local_uri_kind(trimmed) {
        LocalUriKind::ImageFile => ResolvedUri::ImageFile { path },
        LocalUriKind::Directory => ResolvedUri::Fold { path },
        LocalUriKind::File => ResolvedUri::File { path },
        LocalUriKind::Unknown => ResolvedUri::Plain(raw.to_owned()),
    }
}

fn link_property(target: &ResolvedUri) -> Option<String> {
    match target {
        ResolvedUri::Webs { url } => Some(LinkTarget::Webs { url: url.clone() }.to_raw()),
        ResolvedUri::Fold { path } => Some(
            LinkTarget::Fold {
                path: path.as_bytes().to_vec(),
            }
            .to_raw(),
        ),
        ResolvedUri::File { path } => Some(
            LinkTarget::File {
                path: path.as_bytes().to_vec(),
            }
            .to_raw(),
        ),
        ResolvedUri::ImageFile { .. } | ResolvedUri::Plain(_) => None,
    }
}

// ---------------------------------------------------------------------------
// Service
// ---------------------------------------------------------------------------

/// Clipboard service over a [`ClipHost`] importer boundary.
#[derive(Debug, Clone)]
pub struct ClipboardService<H: ClipHost> {
    readonly: bool,
    force_plain_text: bool,
    host: H,
}

impl ClipboardService<FallbackHost> {
    /// Service with the plain-text fallback host.
    #[must_use]
    pub fn new(readonly: bool, force_plain_text: bool) -> Self {
        Self::with_host(readonly, force_plain_text, FallbackHost)
    }
}

impl<H: ClipHost> ClipboardService<H> {
    /// Service with an explicit host adapter (`[T5.1-ALIGN]`).
    #[must_use]
    pub fn with_host(readonly: bool, force_plain_text: bool, host: H) -> Self {
        Self {
            readonly,
            force_plain_text,
            host,
        }
    }

    /// Copy the selection into a [`CopyPayload`]. Copy is allowed on read-only
    /// nodes (spec §5.1, upstream `ct_clipboard.cc:152`).
    #[must_use]
    pub fn copy_selection(&self, content: &NodeContent) -> CopyPayload {
        let plain = content.plain_text();
        let rich_markup = if plain.is_empty() {
            None
        } else {
            Some(render_node_markup(content))
        };
        let image = content.anchors.iter().find_map(|anchor| match anchor {
            AnchoredObject::ImagePng(png) => Some(ClipImage {
                mime: "image/png".to_owned(),
                bytes: png.png.clone(),
            }),
            _ => None,
        });
        let uris = collect_link_uris(content);
        CopyPayload {
            plain,
            rich_markup,
            html: None,
            image,
            uris,
            codebox: None,
            table: None,
        }
    }

    /// Cut the selection: build the copy payload, then erase the selected text.
    /// Read-only nodes refuse the erase (spec §5.1). One undo step per cut is
    /// the T5.2 layer's responsibility (`[T5.2-ALIGN]`).
    pub fn cut_selection(
        &mut self,
        content: &mut NodeContent,
        range: DocRange,
    ) -> Result<CopyPayload, ClipboardError> {
        if self.readonly {
            return Err(ClipboardError::ReadOnly);
        }
        validate_range(content, range)?;
        let slice = slice_range(content, range);
        let payload = self.copy_selection(&slice);
        erase_range(content, range);
        Ok(payload)
    }

    /// Paste a payload into the current node. Priority follows upstream
    /// `ct_clipboard.cc:382-440`: internal rich → code-box → table → Win32
    /// HTML → text/html → CF_HDROP → URI-list → plain text → image last.
    /// Code-box and table payloads are T5.6 / T5.7 handoffs; in v1 they fall
    /// through to the plain-text fallback.
    pub fn paste(
        &self,
        content: &mut NodeContent,
        payload: &CopyPayload,
    ) -> Result<PasteOutcome, ClipboardError> {
        if self.readonly {
            return Ok(PasteOutcome::RejectedReadOnly);
        }
        if payload.is_empty() {
            return Ok(PasteOutcome::UnsupportedTarget);
        }
        if self.force_plain_text {
            return Ok(PasteOutcome::InsertedPlain(payload.plain.clone()));
        }

        // 1. Internal rich markup (CTD_RICH).
        if let Some(markup) = &payload.rich_markup {
            return match parse_node_markup(markup) {
                Ok(parsed) => Ok(PasteOutcome::Inserted(parsed)),
                Err(_) => Ok(PasteOutcome::DecodeFailedFallbackPlain(
                    payload.plain.clone(),
                )),
            };
        }

        // 2-3. Code-box / table handoffs: v1 not consumed here (T5.6 / T5.7).

        // 4-5. HTML (Win32 envelope unwrapped first), then text/html.
        if let Some(html) = &payload.html {
            let fragment = unwrap_win32_html(html);
            let parsed = self.host.import_html(&fragment);
            return Ok(PasteOutcome::Inserted(parsed));
        }

        // 7-8. URI list.
        if !payload.uris.is_empty() {
            self.paste_uris(&payload.uris, content);
            return Ok(PasteOutcome::UriListInserted);
        }

        // 10. Image, last in priority (macOS icon-target noise, upstream
        // `ct_clipboard.cc:431-435`).
        if let Some(image) = &payload.image {
            if self.image_accepted(image) {
                let anchor = ImagePng {
                    char_offset: content.char_len(),
                    justification: Justification::Left,
                    png: image.bytes.clone(),
                    link: String::new(),
                };
                content.anchors.push(AnchoredObject::ImagePng(anchor));
                let index = content.anchors.len() - 1;
                return Ok(PasteOutcome::ImageInserted(index));
            }
            return Ok(PasteOutcome::DecodeFailedFallbackPlain(
                payload.plain.clone(),
            ));
        }

        // 9. Plain text fallback.
        if !payload.plain.is_empty() {
            return Ok(PasteOutcome::InsertedPlain(payload.plain.clone()));
        }
        Ok(PasteOutcome::UnsupportedTarget)
    }

    fn paste_uris(&self, uris: &[String], content: &mut NodeContent) {
        let mut blocks: Vec<Block> = Vec::new();
        for raw in uris {
            // `#` comment lines are skipped (RFC 2486 text/uri-list).
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let resolved = classify(raw, &self.host);
            let text = match &resolved {
                ResolvedUri::Webs { url } => url.clone(),
                ResolvedUri::Fold { path } | ResolvedUri::File { path } => path.clone(),
                ResolvedUri::ImageFile { path } => path.clone(),
                ResolvedUri::Plain(text) => text.clone(),
            };
            let spans = match link_property(&resolved) {
                Some(link) => vec![link_span(&text, link)],
                None => vec![TextSpan::plain(&text)],
            };
            blocks.push(Block::new(None, spans));
        }
        content.blocks.append(&mut blocks);
    }

    fn image_accepted(&self, image: &ClipImage) -> bool {
        if !ACCEPTED_IMAGE_MIMES.contains(&image.mime.as_str()) {
            return false;
        }
        if image.bytes.is_empty() {
            return false;
        }
        magic_matches(&image.mime, &image.bytes)
    }
}

fn magic_matches(mime: &str, bytes: &[u8]) -> bool {
    match mime {
        "image/png" => {
            bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]
        }
        "image/jpeg" | "public.jpeg" => bytes.len() >= 3 && bytes[..3] == [0xff, 0xd8, 0xff],
        "image/bmp" | "image/x-bmp" | "image/x-MS-bmp" => bytes.len() >= 2 && bytes[..2] == *b"BM",
        "image/tiff" | "public.tiff" => {
            bytes.len() >= 4
                && (bytes[..4] == [b'I', b'I', b'*', 0] || bytes[..4] == [b'M', b'M', 0, b'*'])
        }
        "image/webp" => bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        // Other accepted MIMEs pass the v1 gate; real decode validation belongs
        // to T5.8 (blob pipeline).
        _ => true,
    }
}

fn collect_link_uris(content: &NodeContent) -> Vec<String> {
    let mut uris: Vec<String> = Vec::new();
    for block in &content.blocks {
        for span in &block.spans {
            if let Some(link) = &span.style.link
                && !uris.contains(link)
            {
                uris.push(link.clone());
            }
        }
    }
    uris
}

fn validate_range(content: &NodeContent, range: DocRange) -> Result<(), ClipboardError> {
    if range.start > range.end || range.end > content.char_len() {
        return Err(ClipboardError::OutOfRange);
    }
    Ok(())
}

/// Snapshot the global `[start, end)` slice of the node, carrying the global
/// cursor across block boundaries (same traversal口径 as [`erase_range`]).
/// Anchors are not carried over in v1 (blob persistence belongs to T5.8).
fn slice_range(content: &NodeContent, range: DocRange) -> NodeContent {
    if range.is_empty() {
        return NodeContent::default();
    }
    let mut blocks: Vec<Block> = Vec::new();
    let mut global = 0usize;
    for block in &content.blocks {
        let mut spans: Vec<TextSpan> = Vec::new();
        for span in &block.spans {
            let chars: Vec<char> = span.text.chars().collect();
            let span_start = global;
            let span_end = global + chars.len();
            global = span_end;
            if range.end <= span_start || range.start >= span_end {
                continue;
            }
            let start = range.start.saturating_sub(span_start);
            let end = range.end.min(span_end) - span_start;
            let text: String = chars[start..end].iter().collect();
            if !text.is_empty() {
                spans.push(TextSpan::new(text, span.style.clone()));
            }
        }
        if !spans.is_empty() {
            blocks.push(Block::new(block.justification, spans));
        }
    }
    NodeContent {
        blocks,
        anchors: Vec::new(),
    }
}

fn erase_range(content: &mut NodeContent, range: DocRange) {
    if range.is_empty() {
        return;
    }
    // `DocRange` offsets are global over the whole node plain text; walk blocks
    // and spans once, carrying the global cursor across paragraph boundaries.
    let mut global = 0usize;
    for block in &mut content.blocks {
        for span in &mut block.spans {
            let chars: Vec<char> = span.text.chars().collect();
            let span_start = global;
            let span_end = global + chars.len();
            global = span_end;
            if range.end <= span_start || range.start >= span_end {
                continue;
            }
            let start = range.start.saturating_sub(span_start);
            let end = range.end.min(span_end) - span_start;
            let left: String = chars[..start].iter().collect();
            let right: String = chars[end..].iter().collect();
            span.text = format!("{left}{right}");
        }
        block.spans.retain(|s| !s.text.is_empty());
    }
    content.blocks.retain(|b| !b.spans.is_empty());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str) -> NodeContent {
        NodeContent::from_plain_text(text)
    }

    #[test]
    fn unwrap_envelope_fragment() {
        let fragment = "<p>Example &amp; café</p>";
        let envelope = format!(
            "Version:1.0\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\nSourceURL:https://example.com\r\n<{}>{}",
            "html", fragment
        );
        let out = unwrap_win32_html(&envelope);
        assert!(out.contains(fragment));
    }

    #[test]
    fn plain_split_lines() {
        let content = content_from_plain("alpha\nbeta");
        assert_eq!(content.blocks.len(), 2);
        assert_eq!(content.blocks[0].plain_text(), "alpha");
        assert_eq!(content.blocks[1].plain_text(), "beta");
    }

    #[test]
    fn empty_payload_reports_empty() {
        let payload = CopyPayload::default();
        assert!(payload.is_empty());
        let mut content = plain("ab");
        let service = ClipboardService::new(false, false);
        let outcome = service.paste(&mut content, &payload).unwrap();
        assert_eq!(outcome, PasteOutcome::UnsupportedTarget);
    }
}
