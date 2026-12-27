//! Anchored object editing service (T5.8).
//!
//! Pure logic layer over [`ct_core::NodeContent`]: insert, select, adjust and
//! delete the four persisted anchored widgets — embedded PNG image, header
//! anchor, embedded file and LaTeX formula.
//!
//! Spec: `docs/rust/spec/object-edit.md` v1.0. This module deliberately keeps
//! no GPUI view, no transaction internals and no text buffer:
//!
//! * Object selection state and caret focus belong to the T5.3 view layer; the
//!   service identifies an object by its anchor index.
//! * Undo/redo grouping (`Atomic` for size/link/state/name/source/delete
//!   actions) and dirty marking are owned by the T5.2 transaction layer; this
//!   module only produces the change request against [`NodeContent`].
//!   `[T5.2-ALIGN]`
//! * The bridge (`bridge.rs`) owns core ↔ rich mapping; this module never
//!   constructs a gpui-rich document. `[T5.1-ALIGN]`
//!
//! v1 boundaries (spec §1.2, §13): no LaTeX compilation or child process, no
//! real embedded-file open/save, no image rotate/flip/crop, no anchor subtree
//! fold/jump. No new third-party dependency is introduced.

use ct_core::{
    AnchorExpandedState, AnchoredObject, EmbeddedFile, ImageAnchor, ImageLatex, ImagePng,
    Justification, NodeContent,
};
use ct_format::LinkTarget;

/// Upper bound for image width/height in px≈pt (spec §3.2, upstream dialog
/// SpinButton 1..10000).
pub const MAX_DIMENSION: f32 = 10_000.0;
/// Lower bound for image width/height.
pub const MIN_DIMENSION: f32 = 1.0;
/// Embedded file size limit: 10 MB (`ct_config.h:141` `embfileMaxSize=10`).
///
/// Upstream SQLite documents ask for a second confirmation over the limit;
/// multi-file/other types are rejected outright. The pure v1 service rejects
/// the over-limit blob outright; the confirmation dialog is a later UI layer.
pub const MAX_EMB_FILE_BYTES: usize = 10 * 1024 * 1024;

/// PNG file signature (`ct_image.cc` decoder gate).
const PNG_MAGIC: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// Requested image dimensions for an embedded PNG (spec §10).
///
/// The core `ImagePng` payload has no width/height fields yet (KD-BR-06); the
/// service validates the bounds here, and the view/bridge layer owns the
/// transient rich carrier. `keep_ratio` is carried for the resize-handle
/// proportional linkage in the view layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageSize {
    /// Requested width in px≈pt.
    pub width_pt: f32,
    /// Requested height in px≈pt.
    pub height_pt: f32,
    /// Whether the resize handle keeps the width/height ratio.
    pub keep_ratio: bool,
}

impl ImageSize {
    /// Build a size request with ratio linkage enabled.
    #[must_use]
    pub fn proportional(width_pt: f32, height_pt: f32) -> Self {
        Self {
            width_pt,
            height_pt,
            keep_ratio: true,
        }
    }
}

/// Category of an anchored object, mirrored from [`ct_core::AnchorKind`] for the
/// editor service layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    /// Embedded PNG image.
    Png,
    /// Header anchor.
    Anchor,
    /// Embedded file.
    EmbFile,
    /// LaTeX formula.
    Latex,
}

/// Target resolving to one anchored object in [`NodeContent::anchors`].
///
/// The index follows the anchor order; a stable block/document id is a bridge
/// concern. `[T5.1-ALIGN]`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectTarget(usize);

impl ObjectTarget {
    /// Create a target from an anchor index.
    #[must_use]
    pub fn new(index: usize) -> Self {
        Self(index)
    }

    /// Anchor index inside the owning node content.
    #[must_use]
    pub fn index(self) -> usize {
        self.0
    }
}

/// Failure outcome of an object edit action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectError {
    /// The node is read-only; insert/adjust/delete are refused.
    ReadOnly,
    /// Target index is outside the anchor list.
    NotFound,
    /// Target anchor is a different object kind.
    WrongKind,
    /// A name is empty after trimming.
    InvalidName,
    /// A file name is empty after sanitization.
    InvalidFileName,
    /// Blob is empty, truncated or not a PNG image.
    InvalidImage,
    /// A dimension is outside the accepted range or not finite.
    InvalidSize,
    /// The link string could not be classified and is not usable.
    InvalidLink,
    /// The embedded file blob exceeds [`MAX_EMB_FILE_BYTES`].
    EmbFileTooLarge,
    /// The LaTeX source is empty.
    EmptySource,
}

impl std::fmt::Display for ObjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::ReadOnly => "object edit refused: node is read-only",
            Self::NotFound => "object target not found",
            Self::WrongKind => "target anchor is a different object kind",
            Self::InvalidName => "object name is empty",
            Self::InvalidFileName => "file name is empty after sanitization",
            Self::InvalidImage => "blob is not a recognized PNG image",
            Self::InvalidSize => "image dimension out of range",
            Self::InvalidLink => "link target is invalid",
            Self::EmbFileTooLarge => "embedded file exceeds the size limit",
            Self::EmptySource => "LaTeX source is empty",
        };
        f.write_str(message)
    }
}

impl std::error::Error for ObjectError {}

/// Clipboard payload produced by copy/cut (T5.9 hand-off; spec §3.4, §7.1).
///
/// The binary serialization/clipboard format is owned by T5.9; this enum only
/// carries the structured object payload so the service layer stays pure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectCopy {
    /// Embedded PNG with its raw bytes and link string.
    Png {
        /// Raw PNG bytes.
        png: Vec<u8>,
        /// Link string (empty when no link).
        link: String,
    },
    /// Header anchor with name and expansion state.
    Anchor {
        /// Anchor name.
        name: String,
        /// Expansion state.
        state: AnchorExpandedState,
    },
    /// Embedded file with name, blob and modification time.
    EmbFile {
        /// File name.
        file_name: String,
        /// Raw file bytes (may be empty for external references; OBS-04).
        blob: Vec<u8>,
        /// Modification time, Unix seconds.
        time: i64,
    },
    /// LaTeX formula source.
    Latex {
        /// LaTeX source text, verbatim.
        source: String,
    },
}

/// Object edit service bound to one node's read-only gate (spec §10).
///
/// The service mutates [`NodeContent`] in place; transaction grouping, dirty
/// marking and view refresh are applied by the T5.2/action layer.
/// `[T5.2-ALIGN]`
#[derive(Debug, Clone, Copy, Default)]
pub struct ObjectEditService {
    readonly: bool,
}

impl ObjectEditService {
    /// Create the service. `readonly` comes from the bridge/node state; this
    /// module does not query the node itself. `[T5.1-ALIGN]`
    #[must_use]
    pub fn new(readonly: bool) -> Self {
        Self { readonly }
    }

    // ------------------------------------------------------------------
    // Insertions
    // ------------------------------------------------------------------

    /// Insert an embedded PNG at `caret` (Unicode scalar offset).
    ///
    /// The blob must be a recognizable PNG; a corrupt/non-image blob is
    /// refused without producing a broken object (spec §3.1). The new image
    /// carries an empty link. `size` is validated and carried for the view
    /// layer; core has no dimension fields yet (KD-BR-06).
    pub fn insert_png(
        &self,
        content: &mut NodeContent,
        caret: usize,
        blob: Vec<u8>,
        size: Option<ImageSize>,
    ) -> Result<ObjectTarget, ObjectError> {
        self.check_writable()?;
        if !is_png_blob(&blob) {
            return Err(ObjectError::InvalidImage);
        }
        if let Some(size) = size {
            validate_size(&size)?;
        }

        let png = ImagePng {
            char_offset: caret,
            justification: Justification::Left,
            png: blob,
            link: String::new(),
        };
        content.anchors.push(AnchoredObject::ImagePng(png));
        Ok(ObjectTarget::new(content.anchors.len() - 1))
    }

    /// Insert a header anchor at `caret`.
    ///
    /// The name is trimmed and must be non-empty; the `^h([1-6])-\d+$` rule is
    /// a naming convention only and is not enforced (OBS-06).
    pub fn insert_anchor(
        &self,
        content: &mut NodeContent,
        caret: usize,
        name: String,
        state: AnchorExpandedState,
    ) -> Result<ObjectTarget, ObjectError> {
        self.check_writable()?;
        let name = validate_name(&name)?;

        let anchor = ImageAnchor {
            char_offset: caret,
            justification: Justification::Left,
            anchor_name: name,
            state,
        };
        content.anchors.push(AnchoredObject::ImageAnchor(anchor));
        Ok(ObjectTarget::new(content.anchors.len() - 1))
    }

    /// Insert an embedded file at `caret`.
    ///
    /// The file name is sanitized (path separators, control chars, forbidden
    /// chars stripped); an empty blob is allowed for external references
    /// (OBS-04). A blob over [`MAX_EMB_FILE_BYTES`] is refused outright.
    pub fn insert_embfile(
        &self,
        content: &mut NodeContent,
        caret: usize,
        file_name: String,
        blob: Vec<u8>,
        time: i64,
    ) -> Result<ObjectTarget, ObjectError> {
        self.check_writable()?;
        let file_name = sanitize_file_name(&file_name).ok_or(ObjectError::InvalidFileName)?;
        if blob.len() > MAX_EMB_FILE_BYTES {
            return Err(ObjectError::EmbFileTooLarge);
        }

        let file = EmbeddedFile {
            char_offset: caret,
            justification: Justification::Left,
            file_name,
            blob,
            time,
        };
        content.anchors.push(AnchoredObject::ImageEmbFile(file));
        Ok(ObjectTarget::new(content.anchors.len() - 1))
    }

    /// Insert a LaTeX formula at `caret`.
    ///
    /// The source is stored verbatim; v1 does not compile it, does not render a
    /// bitmap and does not spawn any latex/dvi-png process (spec §6.2).
    pub fn insert_latex(
        &self,
        content: &mut NodeContent,
        caret: usize,
        source: String,
    ) -> Result<ObjectTarget, ObjectError> {
        self.check_writable()?;
        if source.trim().is_empty() {
            return Err(ObjectError::EmptySource);
        }

        let latex = ImageLatex {
            char_offset: caret,
            justification: Justification::Left,
            latex: source,
        };
        content.anchors.push(AnchoredObject::ImageLatex(latex));
        Ok(ObjectTarget::new(content.anchors.len() - 1))
    }

    // ------------------------------------------------------------------
    // Adjustments
    // ------------------------------------------------------------------

    /// Adjust an embedded PNG: validate size and optionally replace the link.
    ///
    /// `size` is required when the dialog resizes; pass the current carrier
    /// size to keep it. `link` is `None` to keep the existing link,
    /// `Some("")` to clear it, or `Some(raw)` to normalize and store it.
    pub fn edit_image(
        &self,
        content: &mut NodeContent,
        target: ObjectTarget,
        size: &ImageSize,
        link: Option<&str>,
    ) -> Result<(), ObjectError> {
        self.check_writable()?;
        validate_size(size)?;
        let inner = self.resolve_mut::<ImagePng>(content, target)?;

        if let Some(link) = link {
            inner.link = normalize_link(link);
        }
        Ok(())
    }

    /// Overwrite a header anchor's name and expansion state in one atomic step.
    pub fn edit_anchor(
        &self,
        content: &mut NodeContent,
        target: ObjectTarget,
        name: String,
        state: AnchorExpandedState,
    ) -> Result<(), ObjectError> {
        self.check_writable()?;
        let name = validate_name(&name)?;
        let inner = self.resolve_mut::<ImageAnchor>(content, target)?;

        inner.anchor_name = name;
        inner.state = state;
        Ok(())
    }

    /// Rename an embedded file; the blob and modification time are untouched.
    pub fn rename_embfile(
        &self,
        content: &mut NodeContent,
        target: ObjectTarget,
        name: String,
    ) -> Result<(), ObjectError> {
        self.check_writable()?;
        let name = sanitize_file_name(&name).ok_or(ObjectError::InvalidFileName)?;
        let inner = self.resolve_mut::<EmbeddedFile>(content, target)?;

        inner.file_name = name;
        Ok(())
    }

    /// Replace a LaTeX formula's source in place (upstream erase + rebuild; the
    /// net field effect is identical, spec §6.1).
    pub fn edit_latex(
        &self,
        content: &mut NodeContent,
        target: ObjectTarget,
        source: String,
    ) -> Result<(), ObjectError> {
        self.check_writable()?;
        if source.trim().is_empty() {
            return Err(ObjectError::EmptySource);
        }
        let inner = self.resolve_mut::<ImageLatex>(content, target)?;

        inner.latex = source;
        Ok(())
    }

    // ------------------------------------------------------------------
    // Selection, copy/cut, deletion
    // ------------------------------------------------------------------

    /// Classify the target object, if it exists.
    #[must_use]
    pub fn kind(&self, content: &NodeContent, target: ObjectTarget) -> Option<ObjectKind> {
        let anchor = content.anchors.get(target.index())?;
        match anchor {
            AnchoredObject::ImagePng(_) => Some(ObjectKind::Png),
            AnchoredObject::ImageAnchor(_) => Some(ObjectKind::Anchor),
            AnchoredObject::ImageEmbFile(_) => Some(ObjectKind::EmbFile),
            AnchoredObject::ImageLatex(_) => Some(ObjectKind::Latex),
            _ => None,
        }
    }

    /// Read the structured object payload for the clipboard layer (T5.9).
    /// Copy is allowed on read-only nodes (spec §7.2).
    pub fn copy_object(
        &self,
        content: &NodeContent,
        target: ObjectTarget,
    ) -> Result<ObjectCopy, ObjectError> {
        match content.anchors.get(target.index()) {
            Some(AnchoredObject::ImagePng(inner)) => Ok(ObjectCopy::Png {
                png: inner.png.clone(),
                link: inner.link.clone(),
            }),
            Some(AnchoredObject::ImageAnchor(inner)) => Ok(ObjectCopy::Anchor {
                name: inner.anchor_name.clone(),
                state: inner.state,
            }),
            Some(AnchoredObject::ImageEmbFile(inner)) => Ok(ObjectCopy::EmbFile {
                file_name: inner.file_name.clone(),
                blob: inner.blob.clone(),
                time: inner.time,
            }),
            Some(AnchoredObject::ImageLatex(inner)) => Ok(ObjectCopy::Latex {
                source: inner.latex.clone(),
            }),
            None => Err(ObjectError::NotFound),
            _ => Err(ObjectError::WrongKind),
        }
    }

    /// Remove the target object. The object is dropped from `anchors`; unlike
    /// code boxes no text is returned to the main stream (spec §7.2).
    pub fn delete_object(
        &self,
        content: &mut NodeContent,
        target: ObjectTarget,
    ) -> Result<(), ObjectError> {
        self.check_writable()?;
        let index = target.index();
        match content.anchors.get(index) {
            Some(AnchoredObject::ImagePng(_))
            | Some(AnchoredObject::ImageAnchor(_))
            | Some(AnchoredObject::ImageEmbFile(_))
            | Some(AnchoredObject::ImageLatex(_)) => {}
            None => return Err(ObjectError::NotFound),
            _ => return Err(ObjectError::WrongKind),
        }
        content.anchors.remove(index);
        Ok(())
    }

    /// Copy then remove the object; the cut payload is handed to T5.9.
    pub fn cut_object(
        &self,
        content: &mut NodeContent,
        target: ObjectTarget,
    ) -> Result<ObjectCopy, ObjectError> {
        let copied = self.copy_object(content, target)?;
        self.delete_object(content, target)?;
        Ok(copied)
    }

    // ------------------------------------------------------------------
    // Internal helpers
    // ------------------------------------------------------------------

    fn check_writable(&self) -> Result<(), ObjectError> {
        if self.readonly {
            Err(ObjectError::ReadOnly)
        } else {
            Ok(())
        }
    }

    fn resolve_mut<'a, T>(
        &self,
        content: &'a mut NodeContent,
        target: ObjectTarget,
    ) -> Result<&'a mut T, ObjectError>
    where
        AnchoredObject: for<'b> MatchAnchor<'b, T>,
    {
        let index = target.index();
        let anchor = content
            .anchors
            .get_mut(index)
            .ok_or(ObjectError::NotFound)?;
        AnchoredObject::match_mut(anchor).ok_or(ObjectError::WrongKind)
    }
}

/// Helper trait letting [`ObjectEditService::resolve_mut`] match one core
/// payload variant without repeating the four match arms per service method.
trait MatchAnchor<'a, T> {
    fn match_mut(anchor: &'a mut AnchoredObject) -> Option<&'a mut T>;
}

macro_rules! impl_match_anchor {
    ($($variant:ident($inner:ident)),+ $(,)?) => {
        $(
            impl<'a> MatchAnchor<'a, $inner> for AnchoredObject {
                fn match_mut(anchor: &'a mut AnchoredObject) -> Option<&'a mut $inner> {
                    match anchor {
                        AnchoredObject::$variant(inner) => Some(inner),
                        _ => None,
                    }
                }
            }
        )+
    };
}

impl_match_anchor!(
    ImagePng(ImagePng),
    ImageAnchor(ImageAnchor),
    ImageEmbFile(EmbeddedFile),
    ImageLatex(ImageLatex),
);

// ----------------------------------------------------------------------
// Validation helpers
// ----------------------------------------------------------------------

fn validate_size(size: &ImageSize) -> Result<(), ObjectError> {
    let finite = size.width_pt.is_finite() && size.height_pt.is_finite();
    let in_range = size.width_pt >= MIN_DIMENSION
        && size.width_pt <= MAX_DIMENSION
        && size.height_pt >= MIN_DIMENSION
        && size.height_pt <= MAX_DIMENSION;
    if finite && in_range {
        Ok(())
    } else {
        Err(ObjectError::InvalidSize)
    }
}

fn is_png_blob(blob: &[u8]) -> bool {
    blob.len() >= PNG_MAGIC.len() && blob[..PNG_MAGIC.len()] == PNG_MAGIC
}

fn validate_name(raw: &str) -> Result<String, ObjectError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        Err(ObjectError::InvalidName)
    } else {
        Ok(trimmed.to_owned())
    }
}

/// Strip path components, control characters and filename-forbidden characters;
/// trim whitespace and leading dots. Returns `None` when nothing remains.
fn sanitize_file_name(raw: &str) -> Option<String> {
    let base = raw
        .rsplit('/')
        .next()
        .and_then(|s| s.rsplit('\\').next())
        .unwrap_or("");
    let cleaned: String = base
        .chars()
        .filter(|ch| {
            !ch.is_ascii_control() && !matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*')
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_owned();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// Normalize a link string through [`LinkTarget`]; an empty/whitespace value
/// clears the link. Unknown targets are preserved verbatim and never trigger an
/// external action (spec §3.3).
fn normalize_link(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        String::new()
    } else {
        LinkTarget::parse(trimmed).to_raw()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_png() -> Vec<u8> {
        let mut blob = Vec::from(PNG_MAGIC);
        blob.extend_from_slice(b"fake-png-payload");
        blob
    }

    #[test]
    fn insert_png_round_trips_blob_with_empty_link() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(false);

        let blob = sample_png();
        let target = service
            .insert_png(&mut content, 0, blob.clone(), None)
            .expect("insert png");
        assert_eq!(service.kind(&content, target), Some(ObjectKind::Png));

        let AnchoredObject::ImagePng(inner) = &content.anchors[target.index()] else {
            panic!("expected png");
        };
        assert_eq!(inner.png, blob);
        assert!(inner.link.is_empty());
        assert_eq!(inner.char_offset, 0);
    }

    #[test]
    fn insert_png_rejects_empty_non_png_and_oversize() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(false);

        let err = service.insert_png(&mut content, 0, Vec::new(), None);
        assert_eq!(err, Err(ObjectError::InvalidImage));

        let err = service.insert_png(&mut content, 0, b"not a png".to_vec(), None);
        assert_eq!(err, Err(ObjectError::InvalidImage));

        let oversize = ImageSize {
            width_pt: MAX_DIMENSION + 1.0,
            height_pt: 10.0,
            keep_ratio: true,
        };
        let err = service.insert_png(&mut content, 0, sample_png(), Some(oversize));
        assert_eq!(err, Err(ObjectError::InvalidSize));

        let err = service.insert_png(
            &mut content,
            0,
            sample_png(),
            Some(ImageSize {
                width_pt: f32::NAN,
                height_pt: 10.0,
                keep_ratio: true,
            }),
        );
        assert_eq!(err, Err(ObjectError::InvalidSize));
        assert!(content.anchors.is_empty());
    }

    #[test]
    fn edit_image_normalizes_and_clears_link() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(false);
        let target = service
            .insert_png(&mut content, 0, sample_png(), None)
            .expect("insert");

        let size = ImageSize::proportional(200.0, 120.0);
        service
            .edit_image(
                &mut content,
                target,
                &size,
                Some("webs http://example.com/a b"),
            )
            .expect("edit link");
        let link = match &content.anchors[target.index()] {
            AnchoredObject::ImagePng(inner) => inner.link.clone(),
            _ => panic!("expected png"),
        };
        assert_eq!(link, "webs http://example.com/a");

        // Clear link with an empty string.
        service
            .edit_image(&mut content, target, &size, Some(""))
            .expect("clear link");
        let link = match &content.anchors[target.index()] {
            AnchoredObject::ImagePng(inner) => inner.link.clone(),
            _ => panic!("expected png"),
        };
        assert!(link.is_empty());

        // Unknown target preserved verbatim.
        service
            .edit_image(&mut content, target, &size, Some("just a plain string"))
            .expect("unknown link");
        let link = match &content.anchors[target.index()] {
            AnchoredObject::ImagePng(inner) => inner.link.clone(),
            _ => panic!("expected png"),
        };
        assert_eq!(link, "just a plain string");
    }

    #[test]
    fn edit_image_rejects_oversize() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(false);
        let target = service
            .insert_png(&mut content, 0, sample_png(), None)
            .expect("insert");

        let err = service.edit_image(
            &mut content,
            target,
            &ImageSize {
                width_pt: 0.0,
                height_pt: 10.0,
                keep_ratio: true,
            },
            None,
        );
        assert_eq!(err, Err(ObjectError::InvalidSize));
    }

    #[test]
    fn anchor_name_and_state_round_trip() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(false);

        let target = service
            .insert_anchor(
                &mut content,
                3,
                "йцукенгшщз".to_owned(),
                AnchorExpandedState::Expanded,
            )
            .expect("insert anchor");
        let (name, state, offset) = match &content.anchors[target.index()] {
            AnchoredObject::ImageAnchor(inner) => {
                (inner.anchor_name.clone(), inner.state, inner.char_offset)
            }
            _ => panic!("expected anchor"),
        };
        assert_eq!(name, "йцукенгшщз");
        assert_eq!(state, AnchorExpandedState::Expanded);
        assert_eq!(offset, 3);

        service
            .edit_anchor(
                &mut content,
                target,
                "h1-1".to_owned(),
                AnchorExpandedState::Collapsed,
            )
            .expect("edit anchor");
        let (name, state) = match &content.anchors[target.index()] {
            AnchoredObject::ImageAnchor(inner) => (inner.anchor_name.clone(), inner.state),
            _ => panic!("expected anchor"),
        };
        assert_eq!(name, "h1-1");
        assert_eq!(state, AnchorExpandedState::Collapsed);
    }

    #[test]
    fn anchor_rejects_empty_name() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(false);

        let err =
            service.insert_anchor(&mut content, 0, "   ".to_owned(), AnchorExpandedState::None);
        assert_eq!(err, Err(ObjectError::InvalidName));

        let target = service
            .insert_anchor(&mut content, 0, "top".to_owned(), AnchorExpandedState::None)
            .expect("insert");
        let err = service.edit_anchor(
            &mut content,
            target,
            "".to_owned(),
            AnchorExpandedState::None,
        );
        assert_eq!(err, Err(ObjectError::InvalidName));
        assert!(content.anchors.len() == 1);
    }

    #[test]
    fn embfile_sanitizes_name_round_trips_blob_and_time() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(false);
        let blob = b"0LnRhtGD0LrQtdC90LPRiNGJ0LcK".to_vec();

        let target = service
            .insert_embfile(
                &mut content,
                2,
                "/tmp/документ final.txt".to_owned(),
                blob.clone(),
                1_565_442_560,
            )
            .expect("insert embfile");
        let (name, stored_blob, time) = match &content.anchors[target.index()] {
            AnchoredObject::ImageEmbFile(inner) => {
                (inner.file_name.clone(), inner.blob.clone(), inner.time)
            }
            _ => panic!("expected embfile"),
        };
        assert_eq!(name, "документ final.txt");
        assert_eq!(stored_blob, blob);
        assert_eq!(time, 1_565_442_560);

        service
            .rename_embfile(&mut content, target, "report v2.pdf".to_owned())
            .expect("rename");
        let (name, stored_blob, time) = match &content.anchors[target.index()] {
            AnchoredObject::ImageEmbFile(inner) => {
                (inner.file_name.clone(), inner.blob.clone(), inner.time)
            }
            _ => panic!("expected embfile"),
        };
        assert_eq!(name, "report v2.pdf");
        assert_eq!(stored_blob, blob);
        assert_eq!(time, 1_565_442_560);
    }

    #[test]
    fn embfile_allows_empty_blob_and_rejects_oversize() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(false);

        // Empty blob is an external reference (OBS-04); decode/open is not attempted.
        let target = service
            .insert_embfile(&mut content, 0, "notes.md".to_owned(), Vec::new(), 0)
            .expect("empty blob");
        let AnchoredObject::ImageEmbFile(inner) = &content.anchors[target.index()] else {
            panic!("expected embfile");
        };
        assert!(inner.blob.is_empty());

        let oversized = vec![0u8; MAX_EMB_FILE_BYTES + 1];
        let err = service.insert_embfile(&mut content, 0, "big.bin".to_owned(), oversized, 0);
        assert_eq!(err, Err(ObjectError::EmbFileTooLarge));

        let err = service.insert_embfile(&mut content, 0, "".to_owned(), Vec::new(), 0);
        assert_eq!(err, Err(ObjectError::InvalidFileName));
    }

    #[test]
    fn latex_source_is_verbatim_and_replaced_in_place() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(false);
        let source = r"\frac{a}{b} + \sqrt{x}";

        let target = service
            .insert_latex(&mut content, 1, source.to_owned())
            .expect("insert latex");
        let stored = match &content.anchors[target.index()] {
            AnchoredObject::ImageLatex(inner) => inner.latex.clone(),
            _ => panic!("expected latex"),
        };
        assert_eq!(stored, source);

        let next = r"\sum_{i=1}^{n} x_i";
        service
            .edit_latex(&mut content, target, next.to_owned())
            .expect("edit latex");
        let stored = match &content.anchors[target.index()] {
            AnchoredObject::ImageLatex(inner) => inner.latex.clone(),
            _ => panic!("expected latex"),
        };
        assert_eq!(stored, next);

        let err = service.edit_latex(&mut content, target, "  ".to_owned());
        assert_eq!(err, Err(ObjectError::EmptySource));
        let stored = match &content.anchors[target.index()] {
            AnchoredObject::ImageLatex(inner) => inner.latex.clone(),
            _ => panic!("expected latex"),
        };
        assert_eq!(stored, next);
    }

    #[test]
    fn delete_and_cut_remove_object_without_text_reinsert() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(false);
        let target = service
            .insert_png(&mut content, 0, sample_png(), None)
            .expect("insert");

        let copied = service.copy_object(&content, target).expect("copy");
        match copied {
            ObjectCopy::Png { png, link } => {
                assert_eq!(png, sample_png());
                assert!(link.is_empty());
            }
            _ => panic!("expected png copy"),
        }

        service.delete_object(&mut content, target).expect("delete");
        assert!(content.anchors.is_empty());

        let anchor = service
            .insert_anchor(&mut content, 0, "a".to_owned(), AnchorExpandedState::None)
            .expect("insert anchor");
        let cut = service.cut_object(&mut content, anchor).expect("cut");
        assert!(content.anchors.is_empty());
        match cut {
            ObjectCopy::Anchor { name, .. } => assert_eq!(name, "a"),
            _ => panic!("expected anchor cut"),
        }
    }

    #[test]
    fn read_only_refuses_mutations_but_allows_copy() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(true);
        let writable = ObjectEditService::new(false);

        let target = writable
            .insert_png(&mut content, 0, sample_png(), None)
            .expect("insert via writable");

        assert_eq!(
            service.insert_png(&mut content, 0, sample_png(), None),
            Err(ObjectError::ReadOnly)
        );
        let size = ImageSize::proportional(10.0, 10.0);
        assert_eq!(
            service.edit_image(&mut content, target, &size, None),
            Err(ObjectError::ReadOnly)
        );
        assert_eq!(
            service.delete_object(&mut content, target),
            Err(ObjectError::ReadOnly)
        );

        // Copy stays available on read-only nodes.
        let copied = service
            .copy_object(&content, target)
            .expect("read-only copy");
        assert!(matches!(copied, ObjectCopy::Png { .. }));
    }

    #[test]
    fn wrong_kind_and_not_found_are_distinct() {
        let mut content = NodeContent::default();
        let service = ObjectEditService::new(false);
        let anchor = service
            .insert_anchor(&mut content, 0, "a".to_owned(), AnchorExpandedState::None)
            .expect("insert anchor");

        // Resolve as image against an anchor target.
        let err = service.edit_image(
            &mut content,
            anchor,
            &ImageSize::proportional(10.0, 10.0),
            None,
        );
        assert_eq!(err, Err(ObjectError::WrongKind));

        let missing = ObjectTarget::new(99);
        assert_eq!(service.kind(&content, missing), None);
        assert_eq!(
            service.delete_object(&mut content, missing),
            Err(ObjectError::NotFound)
        );
    }
}
