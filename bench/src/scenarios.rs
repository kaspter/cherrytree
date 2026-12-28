//! T6.6 benchmark scenarios: S1 open, S2 tree build/traverse, S3 search, S4 save.
//!
//! Every scenario rebuilds its document per sample; the rebuild (setup) runs
//! outside the timed body, so only the measured operation enters the timing
//! (spec §3.1: the generator cost belongs to the S2 build phase, not traversal).
//! Oracle baselines are not collected here: the upstream binary is a GTK GUI
//! app without a headless open/save path, and the sandbox lacks the GTK3/gtkmm
//! shared libraries, so baselines are N/A (spec §2, D-T6.6-01).

use std::time::Instant;

use ct_search::{SearchOptions, count_matches};
use ct_storage::ctb::{load_ctb, save_ctb as storage_save_ctb};
use ct_storage::ctd::{load_ctd, save_ctd as storage_save_ctd};

use crate::fixtures;
use crate::metrics::{ScenarioOutcome, median, read_rss_kib, verdict};
use crate::synthetic;

/// Sampling parameters for one harness run.
#[derive(Debug, Clone, Copy)]
pub struct HarnessConfig {
    /// Formal samples per scenario.
    pub samples: usize,
    /// Synthetic tree size (nodes).
    pub node_count: usize,
}

/// Why the oracle baseline cannot be collected in this environment.
fn oracle_note() -> String {
    let bin = fixtures::oracle_binary();
    if !bin.exists() {
        return format!("oracle binary missing in worktree: {}", bin.display());
    }
    "oracle binary present but not executed in this sandbox: GTK3/gtkmm shared \
     libraries are unavailable, and the GUI app has no headless open/save CLI path"
        .to_string()
}

/// Measure one scenario over `samples` fresh samples.
///
/// `setup` rebuilds per-sample state (outside the timer) and returns it; `op`
/// runs the measured body against that state and returns a short detail
/// string. The warmup sample is excluded from statistics. Any error is
/// propagated to the caller.
fn measure<S>(
    id: &str,
    label: &str,
    input: &str,
    samples: usize,
    mut setup: impl FnMut() -> Result<S, String>,
    mut op: impl FnMut(&mut S) -> Result<String, String>,
) -> Result<ScenarioOutcome, String> {
    let mut state = setup()?;
    op(&mut state)?;
    let mut times_ms: Vec<f64> = Vec::with_capacity(samples);
    let mut detail = String::new();
    for _ in 0..samples {
        state = setup()?;
        let start = Instant::now();
        detail = op(&mut state)?;
        times_ms.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let median_ms = median(&times_ms);
    let min_ms = times_ms.iter().copied().fold(f64::INFINITY, f64::min);
    let max_ms = times_ms.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let rss_kib = read_rss_kib();
    let verdict = verdict(median_ms, None, rss_kib, times_ms.len());

    Ok(ScenarioOutcome {
        id: id.to_string(),
        label: label.to_string(),
        input: input.to_string(),
        samples_ms: times_ms,
        median_ms,
        min_ms,
        max_ms,
        rss_kib,
        baseline_ms: None,
        baseline_note: oracle_note(),
        ratio: None,
        verdict,
        detail,
    })
}

/// S1a: open a `.ctb` fixture.
pub fn open_ctb(cfg: HarnessConfig) -> Result<ScenarioOutcome, String> {
    let path = fixtures::fixture("test_документ.ctb");
    measure(
        "S1a",
        "Open .ctb fixture",
        &path.display().to_string(),
        cfg.samples,
        || Ok(()),
        |_| {
            let result = load_ctb(path.as_path()).map_err(|e| e.to_string())?;
            Ok(format!("{} nodes", result.document.tree.nodes().count()))
        },
    )
}

/// S1b: open a `.ctd` fixture.
pub fn open_ctd(cfg: HarnessConfig) -> Result<ScenarioOutcome, String> {
    let path = fixtures::fixture("MULTI_NODE_TEST_FIXTURE.ctd");
    measure(
        "S1b",
        "Open .ctd fixture",
        &path.display().to_string(),
        cfg.samples,
        || Ok(()),
        |_| {
            let result = load_ctd(path.as_path()).map_err(|e| e.to_string())?;
            Ok(format!("{} nodes", result.document.tree.nodes().count()))
        },
    )
}

/// S2a: build the synthetic tree.
pub fn tree_build(cfg: HarnessConfig) -> Result<ScenarioOutcome, String> {
    let input = format!(
        "synthetic tree, {} nodes, branch {}",
        cfg.node_count,
        synthetic::BRANCH_FACTOR
    );
    measure(
        "S2a",
        "Synthetic tree build",
        &input,
        cfg.samples,
        || Ok(()),
        |_| {
            let doc = synthetic::build_tree(cfg.node_count);
            Ok(format!("{} nodes", doc.tree.nodes().count()))
        },
    )
}

/// S2b: traverse a freshly built synthetic tree (build excluded from timing).
pub fn tree_traverse(cfg: HarnessConfig) -> Result<ScenarioOutcome, String> {
    let input = format!(
        "synthetic tree, {} nodes, branch {}",
        cfg.node_count,
        synthetic::BRANCH_FACTOR
    );
    measure(
        "S2b",
        "Synthetic tree traverse",
        &input,
        cfg.samples,
        || Ok(synthetic::build_tree(cfg.node_count)),
        |doc| {
            let acc = synthetic::traverse(doc);
            Ok(format!("traversal chars {acc}"))
        },
    )
}

/// S3: content search for the fixed hit query on the synthetic tree.
pub fn search(cfg: HarnessConfig) -> Result<ScenarioOutcome, String> {
    let input = format!(
        "query \"cherrytree\" on synthetic tree ({} nodes)",
        cfg.node_count
    );
    measure(
        "S3",
        "Content search",
        &input,
        cfg.samples,
        || Ok(synthetic::build_tree(cfg.node_count)),
        |doc| {
            let options = SearchOptions::default();
            let count = count_matches(doc, "cherrytree", &options).map_err(|e| e.to_string())?;
            Ok(format!("{count} matches"))
        },
    )
}

/// S4a: save a synthetic tree to a `.ctb` in a temp directory.
pub fn save_ctb(cfg: HarnessConfig, out_dir: &std::path::Path) -> Result<ScenarioOutcome, String> {
    let path = out_dir.join("bench_save.ctb");
    let input = format!("synthetic tree, {} nodes, save .ctb", cfg.node_count);
    measure(
        "S4a",
        "Save .ctb",
        &input,
        cfg.samples,
        || Ok(synthetic::build_tree(cfg.node_count)),
        |doc| {
            storage_save_ctb(&path, doc).map_err(|e| e.to_string())?;
            Ok(format!("wrote {}", path.display()))
        },
    )
}

/// S4b: save a synthetic tree to a `.ctd` in a temp directory.
pub fn save_ctd(cfg: HarnessConfig, out_dir: &std::path::Path) -> Result<ScenarioOutcome, String> {
    let path = out_dir.join("bench_save.ctd");
    let input = format!("synthetic tree, {} nodes, save .ctd", cfg.node_count);
    measure(
        "S4b",
        "Save .ctd",
        &input,
        cfg.samples,
        || Ok(synthetic::build_tree(cfg.node_count)),
        |doc| {
            storage_save_ctd(&path, doc).map_err(|e| e.to_string())?;
            Ok(format!("wrote {}", path.display()))
        },
    )
}
