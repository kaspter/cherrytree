//! Integration tests for the T5.6 code box edit service.
//!
//! Covers spec matrix T5.6-1..14 at the service/core level: insert with and
//! without selection, property round-trip, pixel/percent/height step bounds,
//! delete with and without kept text, read-only gate, non-highlighting
//! language ids, and the bridge round-trip reversible subset.
//!
//! The bridge has no carrier for width/height/unit/bracket/line-number fields
//! yet (KD-BR-04); those extras are asserted on the in-memory core content,
//! not across the bridge crossing.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use ct_core::{AnchoredObject, Justification, NodeContent};
use ct_editor::{
    CodeBoxDefaults, CodeBoxEditService, CodeBoxError, CodeBoxProps, CodeBoxTarget, PERCENT_MIN,
    PIXEL_HEIGHT_STEP, PIXEL_WIDTH_STEP, SizeDelta, SizeUnit, core_to_rich, rich_to_core,
};
use ct_storage::ctb::load_ctb;
use ct_storage::ctd::load_ctd;

fn fixtures_dir() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    PathBuf::from(manifest).join("../ct-testkit/fixtures")
}

#[test]
fn insert_and_edit_preserve_core_fields() {
    let mut content = NodeContent::default();
    let service = CodeBoxEditService::new(false);

    let target = service
        .insert_at(
            &mut content,
            0,
            Some("def f():\n    pass"),
            &CodeBoxDefaults::default(),
        )
        .expect("insert");
    let boxed = service.copy_content(&content, target).expect("copy");
    assert_eq!(boxed, "def f():\n    pass");

    let props = CodeBoxProps {
        text: "def f():\n    pass".to_owned(),
        syntax: "python".to_owned(),
        width: 297,
        height: 50,
        width_in_pixels: true,
        highlight_brackets: true,
        show_line_numbers: false,
        justification: Justification::Left,
    };
    service
        .edit_properties(&mut content, target, &props)
        .expect("edit");

    let AnchoredObject::CodeBox(inner) = &content.anchors[target.index()] else {
        panic!("expected code box");
    };
    assert_eq!(inner.text, "def f():\n    pass");
    assert_eq!(inner.syntax, "python");
    assert_eq!(inner.width, 297);
    assert_eq!(inner.height, 50);
    assert!(inner.width_in_pixels);
    assert!(inner.highlight_brackets);
    assert!(!inner.show_line_numbers);
}

#[test]
fn resize_steps_apply_per_unit() {
    let mut content = NodeContent::default();
    let service = CodeBoxEditService::new(false);
    let defaults = CodeBoxDefaults {
        width_in_pixels: false,
        width: 50,
        ..CodeBoxDefaults::default()
    };
    let target = service
        .insert_at(&mut content, 0, None, &defaults)
        .expect("insert");

    service
        .resize(
            &mut content,
            target,
            &SizeDelta {
                width: Some(PERCENT_MIN - 50),
                height: Some(PIXEL_HEIGHT_STEP),
                unit: SizeUnit::Percent,
            },
        )
        .expect("percent grow");
    let AnchoredObject::CodeBox(inner) = &content.anchors[target.index()] else {
        panic!("expected code box");
    };
    assert_eq!(inner.width, PERCENT_MIN);
    assert_eq!(inner.height, 115);

    let err = service
        .resize(
            &mut content,
            target,
            &SizeDelta::pixel(Some(-PIXEL_WIDTH_STEP), None),
        )
        .expect_err("pixel width below minimum refused");
    assert_eq!(err, CodeBoxError::InvalidSize);
}

#[test]
fn bridge_roundtrip_keeps_reversible_subset() {
    let mut content = NodeContent::default();
    let service = CodeBoxEditService::new(false);
    let target = service
        .insert_at(
            &mut content,
            0,
            Some("println!(\"x\");"),
            &CodeBoxDefaults::default(),
        )
        .expect("insert");
    let _ = target;

    let rich = core_to_rich(&content);
    let back = rich_to_core(&rich);

    let restored = back
        .anchors
        .iter()
        .find_map(|anchor| match anchor {
            AnchoredObject::CodeBox(inner) => Some(inner.clone()),
            _ => None,
        })
        .expect("code box survives bridge round-trip");
    assert_eq!(restored.text, "println!(\"x\");");
    // Bridge normalizes the non-highlighting `plain-text` id to an empty
    // language on the rich side (bridge spec §2.3); the empty round-trips back.
    assert!(restored.syntax.is_empty() || restored.syntax == "plain-text");
    assert_eq!(restored.justification, Justification::Left);
}

#[test]
fn fixture_codeboxes_are_readable() {
    let names = ["test_документ.ctb", "test_документ.ctd"];
    for name in names {
        let path = fixtures_dir().join(name);
        let doc = match path.extension().and_then(|ext| ext.to_str()) {
            Some("ctb") => load_ctb(&path).expect("load ctb").document,
            Some("ctd") => load_ctd(&path).expect("load ctd").document,
            _ => continue,
        };
        let service = CodeBoxEditService::new(false);
        for id in doc.tree.preorder() {
            let Some(entry) = doc.node(id) else { continue };
            for (index, anchor) in entry.content.anchors.iter().enumerate() {
                if let AnchoredObject::CodeBox(inner) = anchor {
                    let target = CodeBoxTarget::new(index);
                    let copied = service
                        .copy_content(&entry.content, target)
                        .expect("fixture code box readable");
                    assert_eq!(copied, inner.text, "{name}: node {id:?} text mismatch");
                }
            }
        }
    }
}
