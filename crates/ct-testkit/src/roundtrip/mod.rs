//! `ct-testkit roundtrip` harness: property roundtrip over generated documents
//! and fixture roundtrip over the shipped storage fixtures (spec T2.4 §1–§4).
//!
//! Two loops:
//!
//! 1. **Property loop**: a deterministic SplitMix64 generator builds documents
//!    satisfying the core invariants; each is saved to its target format,
//!    reloaded and compared against the source through the shared canonical
//!    projection (`unify::project_document`) with pointer-level diffs.
//! 2. **Fixture loop**: each included fixture is loaded, re-saved in the same
//!    format into a temporary directory, reloaded and projected-compared.
//!
//! The harness never compares saved bytes; it compares model semantic
//! projections (spec §3.1). Transient bridge limitations (F-01/F-02) are
//! exercised by dedicated probe tests and recorded in the verify report; the
//! legitimate property loop does not filter, rewrite or re-tag cases to dodge
//! a defect.

mod compare;
mod generator;
#[cfg(test)]
mod probe;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Serialize;
use serde_json::Value;

use ct_core::Document;
use ct_storage::crypt::{load_encrypted, save_encrypted};
use ct_storage::ctb::{load_ctb, save_ctb};
use ct_storage::ctd::{load_ctd, save_ctd};
use ct_storage::multifile::{load_multifile, save_multifile};

use crate::compare::Difference;
use crate::unify::{FixtureEntry, FixtureKind, TEST_PASSWORD};
pub use generator::{
    Coverage, GENERATOR_ID, GeneratedCase, RoundtripFormat, generate_case, tag_unicode,
};

static SCRATCH_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Scratch directory created under the system temp dir; removed on drop.
///
/// `tempfile` is a dev-dependency and cannot be used by the production lib
/// target (spec §8.3: no new dependency, `Cargo.toml` zero change).
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(prefix: &str) -> Result<Self, String> {
        let counter = SCRATCH_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{counter}", std::process::id()));
        std::fs::create_dir_all(&path).map_err(|err| format!("cannot create temp dir: {err}"))?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Minimum property case count (acceptance L1 threshold, spec §1.1).
pub const MIN_CASES: usize = 100;
/// Generator scale upper bound (spec §5.2.1, OBS-5).
pub const MAX_CASES: usize = 10_000;

/// Fixtures explicitly excluded from the roundtrip loop (spec §4.2).
const EXCLUDED_FIXTURES: &[(&str, &str)] = &[(
    "SourCherry",
    "KD-15 header-only fallback, not roundtrippable",
)];

/// Single fixture report object (spec §2.2).
#[derive(Debug, Clone, Serialize)]
pub struct FixtureReport {
    /// Caller-supplied fixture name / relative fixtures path.
    pub fixture: String,
    /// `ctb|ctd|ctx|ctz|multifile` token.
    pub storage_kind: String,
    /// `passed` / `failed` / `excluded`.
    pub status: String,
    /// Projection semantic equality; `false` for excluded entries.
    pub exact: bool,
    /// Semantic difference count.
    pub difference_count: usize,
    /// Reused `compare::Difference` pointer/truth/loaded records.
    pub differences: Vec<Difference>,
    /// Load/save/reload diagnostic; `null` when absent.
    pub error: Option<String>,
    /// Exclusion reason / exemption note.
    pub note: Option<String>,
}

/// One failed property case with deterministic reproduction parameters.
#[derive(Debug, Clone, Serialize)]
pub struct PropertyFailure {
    /// 0-based case index.
    pub case: usize,
    /// Root seed used for the run.
    pub seed: u64,
    /// Target format token.
    pub target: String,
    /// Source `storage_kind` token (`none` when unknown).
    pub storage_kind: String,
    /// Pointer-level differences between source and loaded projections.
    pub differences: Vec<Difference>,
}

/// Property loop summary (spec §2.1).
#[derive(Debug, Clone, Serialize)]
pub struct PropertySummary {
    /// Root seed.
    pub seed: u64,
    /// Requested case count.
    pub cases: usize,
    /// Passed cases.
    pub passed: usize,
    /// Failed cases.
    pub failed: usize,
    /// PRNG algorithm identifier (`splitmix64-v1`).
    pub generator: &'static str,
    /// Aggregated coverage counters.
    pub coverage: Coverage,
    /// Failed case details (empty when all pass).
    pub failures: Vec<PropertyFailure>,
}

/// Full roundtrip summary (spec §2.1).
#[derive(Debug, Clone, Serialize)]
pub struct RoundtripSummary {
    /// Schema version, fixed at 1.
    pub schema_version: u32,
    /// `all` or `fixture`.
    pub mode: String,
    /// Included fixture count (excluding excluded).
    pub fixture_count: usize,
    /// Excluded fixture count.
    pub excluded_count: usize,
    /// Passed fixture entries.
    pub passed: usize,
    /// Failed fixture entries.
    pub failed: usize,
    /// `true` when every in-loop fixture and property case passed.
    pub exact: bool,
    /// Property loop summary.
    pub property: PropertySummary,
    /// Per-fixture reports, stable byte order.
    pub fixtures: Vec<FixtureReport>,
    /// Top-level harness errors (discovery / temp dir / assembly).
    pub errors: Vec<String>,
}

/// Run the full property loop plus the included fixture loop.
pub fn run_all(seed: u64, cases: usize, with_timestamps: bool) -> RoundtripSummary {
    let entries = match crate::unify::discover_fixtures() {
        Ok(entries) => entries,
        Err(err) => {
            return RoundtripSummary {
                schema_version: 1,
                mode: "all".to_owned(),
                fixture_count: 0,
                excluded_count: 0,
                passed: 0,
                failed: 0,
                exact: false,
                property: property_summary(seed, cases, Vec::new(), Coverage::default()),
                fixtures: Vec::new(),
                errors: vec![format!("cannot discover fixtures: {err}")],
            };
        }
    };

    let fixtures = entries
        .iter()
        .map(|entry| fixture_report(entry, with_timestamps))
        .collect::<Vec<_>>();

    let property = run_property(seed, cases, with_timestamps);

    let passed = fixtures.iter().filter(|f| f.status == "passed").count();
    let failed = fixtures.iter().filter(|f| f.status == "failed").count();
    let excluded_count = fixtures.iter().filter(|f| f.status == "excluded").count();
    let exact =
        failed == 0 && property.failed == 0 && fixtures.iter().all(|f| f.status != "failed");

    RoundtripSummary {
        schema_version: 1,
        mode: "all".to_owned(),
        fixture_count: fixtures.len() - excluded_count,
        excluded_count,
        passed,
        failed,
        exact,
        property,
        fixtures,
        errors: Vec::new(),
    }
}

/// Run the single-fixture loop for one fixture name or explicit path.
pub fn run_fixture(name: &str, format: Option<&str>, with_timestamps: bool) -> FixtureReport {
    let path = crate::resolve_fixture(name);
    let kind = if path.is_dir() {
        FixtureKind::Multifile
    } else {
        match FixtureKind::from_path(&path) {
            Some(kind) => kind,
            None => {
                return FixtureReport {
                    fixture: name.to_owned(),
                    storage_kind: "unknown".to_owned(),
                    status: "failed".to_owned(),
                    exact: false,
                    difference_count: 0,
                    differences: Vec::new(),
                    error: Some(format!("unsupported fixture format: {name}")),
                    note: None,
                };
            }
        }
    };

    if let Some(requested) = format.filter(|requested| *requested != kind.as_str()) {
        return FixtureReport {
            fixture: name.to_owned(),
            storage_kind: kind.as_str().to_owned(),
            status: "failed".to_owned(),
            exact: false,
            difference_count: 0,
            differences: Vec::new(),
            error: Some(format!(
                "format {requested} is incompatible with fixture kind {}",
                kind.as_str()
            )),
            note: None,
        };
    }

    let entry = FixtureEntry {
        rel: name.to_owned(),
        path,
        kind,
    };
    fixture_report(&entry, with_timestamps)
}

fn fixture_report(entry: &FixtureEntry, with_timestamps: bool) -> FixtureReport {
    if let Some((_, note)) = EXCLUDED_FIXTURES
        .iter()
        .find(|(name, _)| entry.rel == *name)
    {
        return FixtureReport {
            fixture: entry.rel.clone(),
            storage_kind: entry.kind.as_str().to_owned(),
            status: "excluded".to_owned(),
            exact: false,
            difference_count: 0,
            differences: Vec::new(),
            error: None,
            note: Some((*note).to_owned()),
        };
    }

    match roundtrip_fixture(entry, with_timestamps) {
        Ok(report) => report,
        Err(err) => FixtureReport {
            fixture: entry.rel.clone(),
            storage_kind: entry.kind.as_str().to_owned(),
            status: "failed".to_owned(),
            exact: false,
            difference_count: 0,
            differences: Vec::new(),
            error: Some(err),
            note: None,
        },
    }
}

/// Load a fixture source document by its discovered kind.
fn load_source(entry: &FixtureEntry) -> Result<Document, String> {
    match entry.kind {
        FixtureKind::Ctb => load_ctb(&entry.path)
            .map(|result| result.document)
            .map_err(|err| format!("cannot load {}: {err}", entry.rel)),
        FixtureKind::Ctd => load_ctd(&entry.path)
            .map(|result| result.document)
            .map_err(|err| format!("cannot load {}: {err}", entry.rel)),
        FixtureKind::Ctx | FixtureKind::Ctz => load_encrypted(&entry.path, TEST_PASSWORD)
            .map(|result| result.document)
            .map_err(|err| format!("cannot load {}: {err}", entry.rel)),
        FixtureKind::Multifile => load_multifile(&entry.path)
            .map(|result| result.document)
            .map_err(|err| format!("cannot load {}: {err}", entry.rel)),
    }
}

/// Save a document to a temporary path in the target format, reload it and
/// compare the two projections.
fn roundtrip_fixture(entry: &FixtureEntry, with_timestamps: bool) -> Result<FixtureReport, String> {
    let source = load_source(entry)?;
    let temp = ScratchDir::new("ct-roundtrip-fixture")?;
    let target_path = target_path(temp.path(), entry.kind);

    save_by_kind(entry.kind, &target_path, &source)?;
    let back = load_by_kind(entry.kind, &target_path)?;

    let differences = compare::project_diff(&source, &back, entry.kind.as_str(), with_timestamps);
    let exact = differences.is_empty();
    Ok(FixtureReport {
        fixture: entry.rel.clone(),
        storage_kind: entry.kind.as_str().to_owned(),
        status: if exact { "passed" } else { "failed" }.to_owned(),
        exact,
        difference_count: differences.len(),
        differences,
        error: None,
        note: None,
    })
}

fn target_path(dir: &Path, kind: FixtureKind) -> PathBuf {
    let stem = match kind {
        FixtureKind::Ctb => "roundtrip.ctb",
        FixtureKind::Ctd => "roundtrip.ctd",
        FixtureKind::Ctx => "roundtrip.ctx",
        FixtureKind::Ctz => "roundtrip.ctz",
        FixtureKind::Multifile => "roundtrip",
    };
    dir.join(stem)
}

fn save_by_kind(kind: FixtureKind, path: &Path, doc: &Document) -> Result<(), String> {
    match kind {
        FixtureKind::Ctb => save_ctb(path, doc).map_err(|err| format!("save ctb: {err}")),
        FixtureKind::Ctd => save_ctd(path, doc).map_err(|err| format!("save ctd: {err}")),
        FixtureKind::Ctx | FixtureKind::Ctz => {
            save_encrypted(path, doc, TEST_PASSWORD).map_err(|err| format!("save encrypted: {err}"))
        }
        FixtureKind::Multifile => {
            save_multifile(path, doc).map_err(|err| format!("save multifile: {err}"))
        }
    }
}

fn load_by_kind(kind: FixtureKind, path: &Path) -> Result<Document, String> {
    match kind {
        FixtureKind::Ctb => load_ctb(path)
            .map(|result| result.document)
            .map_err(|err| format!("reload ctb: {err}")),
        FixtureKind::Ctd => load_ctd(path)
            .map(|result| result.document)
            .map_err(|err| format!("reload ctd: {err}")),
        FixtureKind::Ctx | FixtureKind::Ctz => load_encrypted(path, TEST_PASSWORD)
            .map(|result| result.document)
            .map_err(|err| format!("reload encrypted: {err}")),
        FixtureKind::Multifile => load_multifile(path)
            .map(|result| result.document)
            .map_err(|err| format!("reload multifile: {err}")),
    }
}

/// Property loop: generate, save, reload and compare every case.
fn run_property(seed: u64, cases: usize, with_timestamps: bool) -> PropertySummary {
    let mut coverage = Coverage::default();
    let mut failures: Vec<PropertyFailure> = Vec::new();
    let mut passed = 0usize;

    let temp = ScratchDir::new("ct-roundtrip-prop").expect("property temp dir");

    for case in 0..cases {
        let mut generated = generate_case(seed, case);
        tag_unicode(&mut generated);
        accumulate_coverage(&mut coverage, &generated.coverage);

        let target_path =
            temp.path()
                .join(format!("case-{}.{}", case, generated.target.extension()));

        match save_and_reload(&generated.document, generated.target, &target_path) {
            Ok(back) => {
                let differences = compare::project_diff(
                    &generated.document,
                    &back,
                    generated.target.as_str(),
                    with_timestamps,
                );
                if differences.is_empty() {
                    passed += 1;
                } else {
                    failures.push(PropertyFailure {
                        case,
                        seed,
                        target: generated.target.as_str().to_owned(),
                        storage_kind: generated
                            .document
                            .storage_kind
                            .map(|kind| kind.as_str().to_owned())
                            .unwrap_or_else(|| "none".to_owned()),
                        differences,
                    });
                }
            }
            Err(err) => failures.push(PropertyFailure {
                case,
                seed,
                target: generated.target.as_str().to_owned(),
                storage_kind: generated
                    .document
                    .storage_kind
                    .map(|kind| kind.as_str().to_owned())
                    .unwrap_or_else(|| "none".to_owned()),
                differences: vec![Difference {
                    pointer: String::new(),
                    truth: Value::Null,
                    loaded: Value::String(err),
                }],
            }),
        }
    }

    PropertySummary {
        seed,
        cases,
        passed,
        failed: failures.len(),
        generator: GENERATOR_ID,
        coverage,
        failures,
    }
}

fn save_and_reload(
    doc: &Document,
    target: RoundtripFormat,
    path: &Path,
) -> Result<Document, String> {
    match target {
        RoundtripFormat::Ctb => {
            save_ctb(path, doc).map_err(|err| format!("save ctb: {err}"))?;
            load_ctb(path)
                .map(|result| result.document)
                .map_err(|err| format!("reload ctb: {err}"))
        }
        RoundtripFormat::Ctd => {
            save_ctd(path, doc).map_err(|err| format!("save ctd: {err}"))?;
            load_ctd(path)
                .map(|result| result.document)
                .map_err(|err| format!("reload ctd: {err}"))
        }
        RoundtripFormat::Ctx | RoundtripFormat::Ctz => {
            save_encrypted(path, doc, TEST_PASSWORD)
                .map_err(|err| format!("save encrypted: {err}"))?;
            load_encrypted(path, TEST_PASSWORD)
                .map(|result| result.document)
                .map_err(|err| format!("reload encrypted: {err}"))
        }
        RoundtripFormat::Multifile => {
            save_multifile(path, doc).map_err(|err| format!("save multifile: {err}"))?;
            load_multifile(path)
                .map(|result| result.document)
                .map_err(|err| format!("reload multifile: {err}"))
        }
    }
}

fn property_summary(
    seed: u64,
    cases: usize,
    failures: Vec<PropertyFailure>,
    coverage: Coverage,
) -> PropertySummary {
    PropertySummary {
        seed,
        cases,
        passed: cases - failures.len(),
        failed: failures.len(),
        generator: GENERATOR_ID,
        coverage,
        failures,
    }
}

fn accumulate_coverage(acc: &mut Coverage, delta: &Coverage) {
    generator::accumulate(acc, delta);
}

/// Validate the CLI `--cases` bound (spec §1.1): lower bound 100, generator
/// upper bound otherwise.
pub fn validate_cases(cases: usize) -> Result<(), String> {
    if cases < MIN_CASES {
        return Err(format!("--cases must be at least {MIN_CASES}, got {cases}"));
    }
    if cases > MAX_CASES {
        return Err(format!("--cases must be at most {MAX_CASES}, got {cases}"));
    }
    Ok(())
}
