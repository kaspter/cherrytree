//! Integration tests for the T5.8 anchored object edit service.
//!
//! Covers spec matrix T5.8-1..16 at the service/core level: insertion and
//! payload round-trip for the four persisted object kinds, link/state/name/
//! source adjustment, size bounds, read-only gate, delete/cut, bridge
//! round-trip of the reversible subset, transient `Link` exclusion and
//! fixture scan readability.
//!
//! The bridge has no carrier for PNG dimensions (KD-BR-06); those are
//! validated on the service layer and not asserted across the bridge crossing.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use ct_core::{AnchorExpandedState, AnchoredObject, Block, NodeContent, SpanStyle, TextSpan};
use ct_editor::{
    ImageSize, ObjectCopy, ObjectEditService, ObjectError, ObjectKind, ObjectTarget, core_to_rich,
    rich_to_core,
};
use ct_storage::ctb::load_ctb;
use ct_storage::ctd::load_ctd;

fn fixtures_dir() -> PathBuf {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    PathBuf::from(manifest).join("../ct-testkit/fixtures")
}

fn sample_png() -> Vec<u8> {
    let mut blob = Vec::from([137, 80, 78, 71, 13, 10, 26, 10]);
    blob.extend_from_slice(b"fake-png-payload");
    blob
}

#[test]
fn insert_four_object_kinds_and_copy_payloads() {
    let mut content = NodeContent::default();
    let service = ObjectEditService::new(false);

    let png = service
        .insert_png(&mut content, 0, sample_png(), None)
        .expect("insert png");
    let anchor = service
        .insert_anchor(
            &mut content,
            1,
            "h1-1".to_owned(),
            AnchorExpandedState::Expanded,
        )
        .expect("insert anchor");
    let embfile = service
        .insert_embfile(
            &mut content,
            2,
            "report.txt".to_owned(),
            b"file-bytes".to_vec(),
            1_565_442_560,
        )
        .expect("insert embfile");
    let latex = service
        .insert_latex(&mut content, 3, r"\frac{a}{b}".to_owned())
        .expect("insert latex");

    assert_eq!(service.kind(&content, png), Some(ObjectKind::Png));
    assert_eq!(service.kind(&content, anchor), Some(ObjectKind::Anchor));
    assert_eq!(service.kind(&content, embfile), Some(ObjectKind::EmbFile));
    assert_eq!(service.kind(&content, latex), Some(ObjectKind::Latex));

    match service.copy_object(&content, png).expect("copy png") {
        ObjectCopy::Png { png, link } => {
            assert_eq!(png, sample_png());
            assert!(link.is_empty());
        }
        _ => panic!("expected png copy"),
    }
    match service.copy_object(&content, anchor).expect("copy anchor") {
        ObjectCopy::Anchor { name, state } => {
            assert_eq!(name, "h1-1");
            assert_eq!(state, AnchorExpandedState::Expanded);
        }
        _ => panic!("expected anchor copy"),
    }
    match service
        .copy_object(&content, embfile)
        .expect("copy embfile")
    {
        ObjectCopy::EmbFile {
            file_name,
            blob,
            time,
        } => {
            assert_eq!(file_name, "report.txt");
            assert_eq!(blob, b"file-bytes");
            assert_eq!(time, 1_565_442_560);
        }
        _ => panic!("expected embfile copy"),
    }
    match service.copy_object(&content, latex).expect("copy latex") {
        ObjectCopy::Latex { source } => assert_eq!(source, r"\frac{a}{b}"),
        _ => panic!("expected latex copy"),
    }
}

#[test]
fn bridge_roundtrip_keeps_reversible_subset() {
    // Inline objects attach to a paragraph; an empty document drops them to the
    // tail channel, so the round-trip fixture carries one text paragraph.
    let mut content = NodeContent::from_parts(
        vec![Block::new(
            None,
            vec![TextSpan::new("abc", SpanStyle::default())],
        )],
        Vec::new(),
    );
    let service = ObjectEditService::new(false);

    let png = service
        .insert_png(&mut content, 0, sample_png(), None)
        .expect("insert png");
    service
        .edit_image(
            &mut content,
            png,
            &ImageSize::proportional(200.0, 120.0),
            Some("webs http://www.ansa.it"),
        )
        .expect("image link");
    service
        .insert_anchor(
            &mut content,
            1,
            "йцукенгшщз".to_owned(),
            AnchorExpandedState::Collapsed,
        )
        .expect("insert anchor");
    service
        .insert_embfile(
            &mut content,
            2,
            "notes.txt".to_owned(),
            b"0LnRhtGD0LrQtdC90LPRiNGJ0LcK".to_vec(),
            1_565_442_560,
        )
        .expect("insert embfile");
    service
        .insert_latex(&mut content, 3, r"\sum_{i=1}^{n} x_i".to_owned())
        .expect("insert latex");

    let rich = core_to_rich(&content);
    let back = rich_to_core(&rich);

    let png_back = back
        .anchors
        .iter()
        .find_map(|anchor| match anchor {
            AnchoredObject::ImagePng(inner) => Some(inner.clone()),
            _ => None,
        })
        .expect("png survives round-trip");
    assert_eq!(png_back.png, sample_png());
    assert_eq!(png_back.link, "webs http://www.ansa.it");

    let anchor_back = back
        .anchors
        .iter()
        .find_map(|anchor| match anchor {
            AnchoredObject::ImageAnchor(inner) => Some(inner.clone()),
            _ => None,
        })
        .expect("anchor survives round-trip");
    assert_eq!(anchor_back.anchor_name, "йцукенгшщз");
    assert_eq!(anchor_back.state, AnchorExpandedState::Collapsed);

    let emb_back = back
        .anchors
        .iter()
        .find_map(|anchor| match anchor {
            AnchoredObject::ImageEmbFile(inner) => Some(inner.clone()),
            _ => None,
        })
        .expect("embfile survives round-trip");
    assert_eq!(emb_back.file_name, "notes.txt");
    assert_eq!(emb_back.blob, b"0LnRhtGD0LrQtdC90LPRiNGJ0LcK");
    assert_eq!(emb_back.time, 1_565_442_560);

    let latex_back = back
        .anchors
        .iter()
        .find_map(|anchor| match anchor {
            AnchoredObject::ImageLatex(inner) => Some(inner.clone()),
            _ => None,
        })
        .expect("latex survives round-trip");
    assert_eq!(latex_back.latex, r"\sum_{i=1}^{n} x_i");
}

#[test]
fn service_never_creates_transient_link() {
    let mut content = NodeContent::default();
    let service = ObjectEditService::new(false);
    service
        .insert_png(&mut content, 0, sample_png(), None)
        .expect("insert png");
    service
        .insert_anchor(&mut content, 1, "a".to_owned(), AnchorExpandedState::None)
        .expect("insert anchor");

    assert!(
        content
            .anchors
            .iter()
            .all(|anchor| !matches!(anchor, AnchoredObject::Link(_)))
    );
}

#[test]
fn delete_reorders_targets_and_rejects_unknown() {
    let mut content = NodeContent::default();
    let service = ObjectEditService::new(false);
    let first = service
        .insert_anchor(&mut content, 0, "a".to_owned(), AnchorExpandedState::None)
        .expect("first");
    let second = service
        .insert_anchor(&mut content, 1, "b".to_owned(), AnchorExpandedState::None)
        .expect("second");

    service
        .delete_object(&mut content, first)
        .expect("delete first");
    // After removal the surviving object shifts to index 0.
    assert_eq!(
        service.kind(&content, ObjectTarget::new(0)),
        Some(ObjectKind::Anchor)
    );
    assert_ne!(service.kind(&content, second), Some(ObjectKind::Anchor));
    assert_eq!(
        service.delete_object(&mut content, second),
        Err(ObjectError::NotFound)
    );
}

#[test]
fn read_only_service_refuses_every_mutation() {
    let mut content = NodeContent::default();
    let writable = ObjectEditService::new(false);
    let readonly = ObjectEditService::new(true);

    let target = writable
        .insert_png(&mut content, 0, sample_png(), None)
        .expect("insert via writable");
    let size = ImageSize::proportional(10.0, 10.0);

    assert_eq!(
        readonly.insert_png(&mut content, 0, sample_png(), None),
        Err(ObjectError::ReadOnly)
    );
    assert_eq!(
        readonly.insert_anchor(&mut content, 0, "a".to_owned(), AnchorExpandedState::None),
        Err(ObjectError::ReadOnly)
    );
    assert_eq!(
        readonly.insert_embfile(&mut content, 0, "a.txt".to_owned(), Vec::new(), 0),
        Err(ObjectError::ReadOnly)
    );
    assert_eq!(
        readonly.insert_latex(&mut content, 0, "x".to_owned()),
        Err(ObjectError::ReadOnly)
    );
    assert_eq!(
        readonly.edit_image(&mut content, target, &size, None),
        Err(ObjectError::ReadOnly)
    );
    assert_eq!(
        readonly.edit_anchor(
            &mut content,
            target,
            "a".to_owned(),
            AnchorExpandedState::None
        ),
        Err(ObjectError::ReadOnly)
    );
    assert_eq!(
        readonly.rename_embfile(&mut content, target, "b.txt".to_owned()),
        Err(ObjectError::ReadOnly)
    );
    assert_eq!(
        readonly.edit_latex(&mut content, target, "y".to_owned()),
        Err(ObjectError::ReadOnly)
    );
    assert_eq!(
        readonly.delete_object(&mut content, target),
        Err(ObjectError::ReadOnly)
    );
    // Copy stays allowed on read-only nodes.
    assert!(readonly.copy_object(&content, target).is_ok());
}

#[test]
fn fixture_objects_are_readable_without_panic() {
    let names = ["test_документ.ctb", "test_документ.ctd"];
    for name in names {
        let path = fixtures_dir().join(name);
        let doc = match path.extension().and_then(|ext| ext.to_str()) {
            Some("ctb") => load_ctb(&path).expect("load ctb").document,
            Some("ctd") => load_ctd(&path).expect("load ctd").document,
            _ => continue,
        };
        let service = ObjectEditService::new(false);
        for id in doc.tree.preorder() {
            let Some(entry) = doc.node(id) else { continue };
            for (index, anchor) in entry.content.anchors.iter().enumerate() {
                let target = ObjectTarget::new(index);
                match anchor {
                    AnchoredObject::ImagePng(_)
                    | AnchoredObject::ImageAnchor(_)
                    | AnchoredObject::ImageEmbFile(_)
                    | AnchoredObject::ImageLatex(_) => {
                        service
                            .copy_object(&entry.content, target)
                            .expect("fixture object readable");
                    }
                    _ => {}
                }
            }
        }
    }
}
