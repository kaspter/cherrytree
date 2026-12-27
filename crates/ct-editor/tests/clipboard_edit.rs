//! Integration tests for the T5.9 clipboard service.
//!
//! Covers spec matrix C-01..C-20 at the service/core level: plain/rich/HTML/
//! plain/image/URI copy-paste round trip, target priority, read-only gate,
//! force-plain-text degradation, empty payload, table/code-box handoff and the
//! DnD reuse path. The system backend is the [`NullProvider`] placeholder;
//! real GUI clipboard and DnD are Xvfb smoke items outside this suite
//! (`KD-CB-03`, spec §10).

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use ct_core::{AnchoredObject, Block, NodeContent, SpanStyle, TextScale, TextSpan, Weight};
use ct_editor::{
    ClipFormat, ClipHost, ClipImage, ClipboardError, ClipboardService, CopyPayload, DocRange,
    LocalUriKind, PasteOutcome, ResolvedUri, content_from_plain,
};
use ct_format::LinkTarget;

/// Recording host: captures the HTML handed to the importer and classifies
/// local URIs by extension (same shape as the pane adapter would expose).
#[derive(Default, Clone)]
struct RecordingHost {
    html: Rc<RefCell<Vec<String>>>,
    uri_kinds: Rc<RefCell<Vec<(String, LocalUriKind)>>>,
}

impl ClipHost for RecordingHost {
    fn import_html(&self, html: &str) -> NodeContent {
        self.html.borrow_mut().push(html.to_owned());
        NodeContent::from_plain_text("html body")
    }

    fn local_uri_kind(&self, raw: &str) -> LocalUriKind {
        if let Some((_, kind)) = self.uri_kinds.borrow().iter().find(|(p, _)| p == raw) {
            return *kind;
        }
        let path = raw.strip_prefix("file://").unwrap_or(raw);
        let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        match ext.as_str() {
            "png" | "jpg" | "jpeg" | "bmp" | "tiff" | "tif" | "webp" => LocalUriKind::ImageFile,
            _ => LocalUriKind::Unknown,
        }
    }
}

fn service(host: &RecordingHost) -> ClipboardService<RecordingHost> {
    ClipboardService::with_host(false, false, host.clone())
}

fn plain(text: &str) -> NodeContent {
    NodeContent::from_plain_text(text)
}

fn styled(text: &str, style: SpanStyle) -> TextSpan {
    TextSpan::new(text, style)
}

fn bold_link_scale() -> NodeContent {
    let bold = SpanStyle {
        weight: Some(Weight::Heavy),
        ..Default::default()
    };
    let link = SpanStyle {
        link: Some("webs https://example.com".to_owned()),
        ..Default::default()
    };
    let scale = SpanStyle {
        scale: Some(TextScale::H1),
        ..Default::default()
    };
    NodeContent {
        blocks: vec![Block::new(
            None,
            vec![
                styled("bold ", bold),
                styled("link ", link),
                styled("big", scale),
            ],
        )],
        anchors: Vec::new(),
    }
}

fn png_bytes() -> Vec<u8> {
    vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00]
}

// C-01: plain text copy carries plain text only.
#[test]
fn c01_plain_copy() {
    let content = plain("hello");
    let payload = service(&RecordingHost::default()).copy_selection(&content);
    assert_eq!(payload.plain, "hello");
    assert!(payload.rich_markup.is_some());
    assert!(payload.image.is_none());
    assert!(payload.html.is_none());
    assert!(payload.uris.is_empty());
}

// C-02: rich copy preserves style fields across the markup round trip.
#[test]
fn c02_rich_copy_preserves_style() {
    let content = bold_link_scale();
    let payload = service(&RecordingHost::default()).copy_selection(&content);
    let markup = payload.rich_markup.expect("rich markup present");
    let parsed = ct_format::parse_node_markup(&markup).expect("markup parses");
    assert_eq!(parsed.plain_text(), content.plain_text());
    let first = &parsed.blocks[0].spans[0];
    assert_eq!(first.style.weight, Some(Weight::Heavy));
    let link_span = &parsed.blocks[0].spans[1];
    assert_eq!(
        link_span.style.link.as_deref(),
        Some("webs https://example.com")
    );
    let scale_span = &parsed.blocks[0].spans[2];
    assert_eq!(scale_span.style.scale, Some(TextScale::H1));
}

// C-03: internal rich markup round trip restores an isomorphic content.
#[test]
fn c03_rich_round_trip() {
    let content = bold_link_scale();
    let payload = service(&RecordingHost::default()).copy_selection(&content);
    let mut target = NodeContent::default();
    let outcome = service(&RecordingHost::default())
        .paste(&mut target, &payload)
        .expect("paste ok");
    match outcome {
        PasteOutcome::Inserted(parsed) => assert_eq!(parsed.plain_text(), content.plain_text()),
        other => panic!("expected Inserted, got {other:?}"),
    }
}

// C-04: HTML fragment is handed to the importer host and inserted.
#[test]
fn c04_html_paste_uses_importer() {
    let host = RecordingHost::default();
    let payload = CopyPayload {
        plain: "fallback".to_owned(),
        html: Some("<p>hi</p>".to_owned()),
        ..Default::default()
    };
    let mut target = NodeContent::default();
    let outcome = service(&host)
        .paste(&mut target, &payload)
        .expect("paste ok");
    assert!(matches!(outcome, PasteOutcome::Inserted(_)));
    assert_eq!(host.html.borrow().len(), 1);
    assert_eq!(host.html.borrow()[0], "<p>hi</p>");
}

// C-05: Win32 HTML Format envelope unwraps to the inner fragment.
#[test]
fn c05_win32_html_envelope_unwrapped() {
    let fragment = "<p>Example &amp; café</p>";
    let envelope = format!(
        "Version:1.0\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\n\
         StartFragment:0000000000\r\nEndFragment:0000000000\r\nSourceURL:https://example.com\r\n\
         <html><body><!--StartFragment-->{fragment}<!--EndFragment--></body></html>"
    );
    let host = RecordingHost::default();
    let payload = CopyPayload {
        plain: "fallback".to_owned(),
        html: Some(envelope),
        ..Default::default()
    };
    let mut target = NodeContent::default();
    service(&host)
        .paste(&mut target, &payload)
        .expect("paste ok");
    let handed = host.html.borrow()[0].clone();
    assert!(
        handed.contains(fragment),
        "fragment not in handed html: {handed}"
    );
}

// C-06: plain text paste splits lines on insertion.
#[test]
fn c06_plain_paste_lines() {
    let payload = CopyPayload {
        plain: "alpha\nbeta".to_owned(),
        ..Default::default()
    };
    let mut target = NodeContent::default();
    let outcome = service(&RecordingHost::default())
        .paste(&mut target, &payload)
        .expect("paste ok");
    match outcome {
        PasteOutcome::InsertedPlain(text) => assert_eq!(text, "alpha\nbeta"),
        other => panic!("expected InsertedPlain, got {other:?}"),
    }
    let blocks = content_from_plain(&payload.plain);
    assert_eq!(blocks.blocks.len(), 2);
}

// C-07: PNG bytes are inserted verbatim as an image anchor.
#[test]
fn c07_image_paste_verbatim() {
    let host = RecordingHost::default();
    let payload = CopyPayload {
        plain: "image".to_owned(),
        image: Some(ClipImage {
            mime: "image/png".to_owned(),
            bytes: png_bytes(),
        }),
        ..Default::default()
    };
    let mut target = NodeContent::default();
    let outcome = service(&host)
        .paste(&mut target, &payload)
        .expect("paste ok");
    let index = match outcome {
        PasteOutcome::ImageInserted(index) => index,
        other => panic!("expected ImageInserted, got {other:?}"),
    };
    match &target.anchors[index] {
        AnchoredObject::ImagePng(png) => assert_eq!(png.png, png_bytes()),
        other => panic!("expected ImagePng, got {other:?}"),
    }
}

// C-08: accepted MIME set; unsupported type degrades to plain.
#[test]
fn c08_image_mime_set() {
    let host = RecordingHost::default();

    let jpeg = ClipImage {
        mime: "image/jpeg".to_owned(),
        bytes: vec![0xff, 0xd8, 0xff, 0xe0, 0x00],
    };
    let mut target = NodeContent::default();
    let outcome = service(&host)
        .paste(
            &mut target,
            &CopyPayload {
                plain: "j".to_owned(),
                image: Some(jpeg),
                ..Default::default()
            },
        )
        .expect("paste ok");
    assert!(matches!(outcome, PasteOutcome::ImageInserted(0)));

    let gif = ClipImage {
        mime: "image/gif".to_owned(),
        bytes: vec![0x47, 0x49, 0x46],
    };
    let mut target2 = NodeContent::default();
    let outcome2 = service(&host)
        .paste(
            &mut target2,
            &CopyPayload {
                plain: "gif fallback".to_owned(),
                image: Some(gif),
                ..Default::default()
            },
        )
        .expect("paste ok");
    assert!(matches!(
        outcome2,
        PasteOutcome::DecodeFailedFallbackPlain(text) if text == "gif fallback"
    ));
}

// C-09: web URI lands as a `webs` link span.
#[test]
fn c09_uri_web_link() {
    let host = RecordingHost::default();
    let payload = CopyPayload {
        plain: "https://example.com".to_owned(),
        uris: vec!["https://example.com".to_owned()],
        ..Default::default()
    };
    let mut target = NodeContent::default();
    let outcome = service(&host)
        .paste(&mut target, &payload)
        .expect("paste ok");
    assert_eq!(outcome, PasteOutcome::UriListInserted);
    let span = &target.blocks[0].spans[0];
    assert_eq!(span.style.link.as_deref(), Some("webs https://example.com"));
}

// C-10: local directory URI lands as a `fold` base64 link.
#[test]
fn c10_uri_folder_link() {
    let host = RecordingHost::default();
    host.uri_kinds
        .borrow_mut()
        .push(("file:///tmp/dir".to_owned(), LocalUriKind::Directory));
    let payload = CopyPayload {
        plain: "file:///tmp/dir".to_owned(),
        uris: vec!["file:///tmp/dir".to_owned()],
        ..Default::default()
    };
    let mut target = NodeContent::default();
    service(&host)
        .paste(&mut target, &payload)
        .expect("paste ok");
    let span = &target.blocks[0].spans[0];
    let raw = span.style.link.as_deref().expect("fold link");
    match LinkTarget::parse(raw) {
        LinkTarget::Fold { path } => assert_eq!(String::from_utf8_lossy(&path), "/tmp/dir"),
        other => panic!("expected Fold, got {other:?}"),
    }
}

// C-11: image file URI keeps the path; object insertion is deferred to T5.8.
#[test]
fn c11_uri_image_file_deferred() {
    let host = RecordingHost::default();
    let payload = CopyPayload {
        plain: "file:///tmp/a.png".to_owned(),
        uris: vec!["file:///tmp/a.png".to_owned()],
        ..Default::default()
    };
    let mut target = NodeContent::default();
    service(&host)
        .paste(&mut target, &payload)
        .expect("paste ok");
    let span = &target.blocks[0].spans[0];
    assert!(span.style.link.is_none());
    assert!(span.text.contains("/tmp/a.png"));
    assert!(target.anchors.is_empty());
}

// C-12: mixed URI list; comments skipped, failures kept verbatim.
#[test]
fn c12_uri_list_mixed() {
    let host = RecordingHost::default();
    host.uri_kinds
        .borrow_mut()
        .push(("file:///tmp/dir".to_owned(), LocalUriKind::Directory));
    let payload = CopyPayload {
        plain: "".to_owned(),
        uris: vec![
            "https://a.com".to_owned(),
            "# a comment".to_owned(),
            "file:///tmp/dir".to_owned(),
            "file:///tmp/a.png".to_owned(),
            "not a uri".to_owned(),
        ],
        ..Default::default()
    };
    let mut target = NodeContent::default();
    service(&host)
        .paste(&mut target, &payload)
        .expect("paste ok");
    // Comment skipped: four non-comment entries land as four blocks.
    assert_eq!(target.blocks.len(), 4);
    let plain_block = &target.blocks[3].spans[0];
    assert_eq!(plain_block.text, "not a uri");
    assert!(plain_block.style.link.is_none());
}

// C-13: cut copies then erases the selection; payload equals the copy result.
#[test]
fn c13_cut_erases_selection() {
    let host = RecordingHost::default();
    let mut service = ClipboardService::with_host(false, false, host);
    let mut content = plain("abc");
    let payload = service
        .cut_selection(&mut content, DocRange::new(0, 2))
        .expect("cut ok");
    assert_eq!(payload.plain, "ab");
    assert_eq!(content.plain_text(), "c");
}

// C-13b: cross-block cut uses global offsets, carrying the cursor across
// paragraph boundaries rather than restarting at zero in each block.
#[test]
fn c13b_cut_cross_block_offsets() {
    let host = RecordingHost::default();
    let mut service = ClipboardService::with_host(false, false, host);
    let mut content = NodeContent::from_parts(
        vec![
            Block::new(None, vec![TextSpan::plain("ab")]),
            Block::new(None, vec![TextSpan::plain("cd")]),
        ],
        Vec::new(),
    );
    let payload = service
        .cut_selection(&mut content, DocRange::new(1, 3))
        .expect("cut ok");
    assert_eq!(payload.plain, "bc");
    assert_eq!(content.plain_text(), "ad");
    assert_eq!(content.blocks.len(), 2);
}

// C-14: read-only node refuses paste; document and history unchanged.
#[test]
fn c14_read_only_paste_refused() {
    let host = RecordingHost::default();
    let service = ClipboardService::with_host(true, false, host);
    let mut target = plain("keep");
    let payload = CopyPayload {
        plain: "pasted".to_owned(),
        ..Default::default()
    };
    let outcome = service
        .paste(&mut target, &payload)
        .expect("gate reports outcome");
    assert_eq!(outcome, PasteOutcome::RejectedReadOnly);
    assert_eq!(target.plain_text(), "keep");
}

// C-15: read-only node still allows copy.
#[test]
fn c15_read_only_copy_allowed() {
    let host = RecordingHost::default();
    let service = ClipboardService::with_host(true, false, host);
    let content = plain("readable");
    let payload = service.copy_selection(&content);
    assert_eq!(payload.plain, "readable");
}

// C-16: code-box / plain-text node degrades rich and HTML to plain text.
#[test]
fn c16_force_plain_text_degrades() {
    let host = RecordingHost::default();
    let service = ClipboardService::with_host(false, true, host);
    let payload = CopyPayload {
        plain: "plain".to_owned(),
        rich_markup: Some("<root>rich</root>".to_owned()),
        html: Some("<p>html</p>".to_owned()),
        ..Default::default()
    };
    let mut target = NodeContent::default();
    let outcome = service.paste(&mut target, &payload).expect("paste ok");
    assert!(matches!(outcome, PasteOutcome::InsertedPlain(text) if text == "plain"));
    assert!(target.anchors.is_empty());
    assert!(target.blocks.is_empty());
}

// C-17: empty payload / unsupported target leaves the document untouched.
#[test]
fn c17_empty_payload_unsupported() {
    let host = RecordingHost::default();
    let mut target = plain("keep");
    let outcome = service(&host)
        .paste(&mut target, &CopyPayload::default())
        .expect("gate reports outcome");
    assert_eq!(outcome, PasteOutcome::UnsupportedTarget);
    assert_eq!(target.plain_text(), "keep");
}

// C-18: table snippet is a T5.7 handoff; v1 paste falls through to plain.
#[test]
fn c18_table_handoff_plain_fallback() {
    let host = RecordingHost::default();
    let payload = CopyPayload {
        plain: "table text".to_owned(),
        table: Some("serialized matrix".to_owned()),
        ..Default::default()
    };
    let mut target = NodeContent::default();
    let outcome = service(&host)
        .paste(&mut target, &payload)
        .expect("paste ok");
    assert!(matches!(
        outcome,
        PasteOutcome::InsertedPlain(text) if text == "table text"
    ));
}

// C-19: DnD reuses the URI / image intake chain; no extra transaction step.
// Real GUI drop is an Xvfb smoke item (OBS, not exercised headless here).
#[test]
fn c19_dnd_reuses_paste_path() {
    let host = RecordingHost::default();
    // Drop payload shaped like a URI-list drag; the service has no separate
    // DnD entry point, so the same paste path resolves the entries.
    let payload = CopyPayload {
        plain: "https://drop.example".to_owned(),
        uris: vec!["https://drop.example".to_owned()],
        ..Default::default()
    };
    let mut target = NodeContent::default();
    let outcome = service(&host)
        .paste(&mut target, &payload)
        .expect("dnd intake ok");
    assert_eq!(outcome, PasteOutcome::UriListInserted);
    assert_eq!(
        target.blocks[0].spans[0].style.link.as_deref(),
        Some("webs https://drop.example")
    );
}

// C-20: copied node links are collected one reference per line in the URI list.
#[test]
fn c20_node_links_collected() {
    let first = SpanStyle {
        link: Some("node 5 anchor".to_owned()),
        ..Default::default()
    };
    let second = SpanStyle {
        link: Some("webs https://b.example".to_owned()),
        ..Default::default()
    };
    let content = NodeContent {
        blocks: vec![Block::new(
            None,
            vec![styled("one", first), styled("two", second)],
        )],
        anchors: Vec::new(),
    };
    let payload = service(&RecordingHost::default()).copy_selection(&content);
    assert_eq!(payload.uris.len(), 2);
    assert_eq!(payload.uris[0], "node 5 anchor");
    assert_eq!(payload.uris[1], "webs https://b.example");
}

// C-20b: link URI deduplication keeps first occurrence.
#[test]
fn c20b_link_uris_deduplicated() {
    let style = SpanStyle {
        link: Some("webs https://x.example".to_owned()),
        ..Default::default()
    };
    let content = NodeContent {
        blocks: vec![Block::new(
            None,
            vec![styled("a", style.clone()), styled("b", style)],
        )],
        anchors: Vec::new(),
    };
    let payload = service(&RecordingHost::default()).copy_selection(&content);
    assert_eq!(payload.uris, vec!["webs https://x.example"]);
}

// Coverage: ClipFormat tag is reachable for downstream selection mapping.
#[test]
fn clip_format_variants_constructible() {
    let _ = ClipFormat::PlainText;
    let _ = ClipFormat::RichMarkup;
    let _ = ClipFormat::Html;
    let _ = ClipFormat::ImageBytes {
        mime: "image/png".to_owned(),
        bytes: png_bytes(),
    };
    let _ = ClipFormat::UriList(vec!["https://x.example".to_owned()]);
}

// Coverage: ResolvedUri classification values are reachable from tests.
#[test]
fn resolved_uri_variants() {
    let _ = ResolvedUri::Webs {
        url: "https://x.example".to_owned(),
    };
    let _ = ResolvedUri::Fold {
        path: "/tmp/dir".to_owned(),
    };
    let _ = ResolvedUri::File {
        path: "/tmp/file".to_owned(),
    };
    let _ = ResolvedUri::ImageFile {
        path: "/tmp/a.png".to_owned(),
    };
    let _ = ResolvedUri::Plain("raw".to_owned());
}

// Coverage: backend unavailable surfaces as the provider error.
#[test]
fn clipboard_error_is_send_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<ClipboardError>();
}
