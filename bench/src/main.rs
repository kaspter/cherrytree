//! T6.6 performance harness (zero third-party measurement dependency).
//!
//! Subcommands: `open`, `tree`, `search`, `save`, `all` (default `all`).
//! Flags: `--smoke` (N=3, small synthetic tree) for the gate; `--all` (N=11,
//! 10 000-node synthetic tree) for the formal run.
//!
//! Oracle baselines are collected only where the upstream binary can run in a
//! headless path; in this sandbox they are N/A (see `docs/rust/reports/perf-report.md`).

#![forbid(unsafe_code)]

mod fixtures;
mod metrics;
mod scenarios;
mod synthetic;

use std::process::ExitCode;
use std::time::SystemTime;

use serde_json::json;

use metrics::ScenarioOutcome;
use scenarios::{
    HarnessConfig, open_ctb, open_ctd, save_ctb, save_ctd, search, tree_build, tree_traverse,
};

fn parse_args() -> (String, bool) {
    let mut mode = "all".to_string();
    let mut smoke = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--smoke" => smoke = true,
            "--all" => smoke = false,
            "open" | "tree" | "search" | "save" | "all" => mode = arg,
            other => eprintln!("warning: ignoring unknown argument {other}"),
        }
    }
    (mode, smoke)
}

fn main() -> ExitCode {
    let (mode, smoke) = parse_args();
    let cfg = HarnessConfig {
        samples: if smoke {
            metrics::SMOKE_SAMPLES
        } else {
            metrics::FORMAL_SAMPLES
        },
        node_count: if smoke { 200 } else { 10_000 },
    };

    let out_dir = std::env::temp_dir().join(format!("ct-bench-{}", std::process::id()));
    if std::fs::create_dir_all(&out_dir).is_err() {
        eprintln!("error: cannot create temp dir {}", out_dir.display());
        return ExitCode::from(1);
    }

    let run: Result<Vec<_>, String> = match mode.as_str() {
        "open" => vec![open_ctb(cfg), open_ctd(cfg)],
        "tree" => vec![tree_build(cfg), tree_traverse(cfg)],
        "search" => vec![search(cfg)],
        "save" => vec![save_ctb(cfg, &out_dir), save_ctd(cfg, &out_dir)],
        _ => vec![
            open_ctb(cfg),
            open_ctd(cfg),
            tree_build(cfg),
            tree_traverse(cfg),
            search(cfg),
            save_ctb(cfg, &out_dir),
            save_ctd(cfg, &out_dir),
        ],
    }
    .into_iter()
    .collect();

    let outcomes = match run {
        Ok(outcomes) => outcomes,
        Err(err) => {
            let _ = std::fs::remove_dir_all(&out_dir);
            eprintln!("harness failed: {err}");
            return ExitCode::from(1);
        }
    };

    let _ = std::fs::remove_dir_all(&out_dir);

    print_human(&outcomes, smoke, &cfg);
    println!();
    print_json(&outcomes, smoke, &cfg);
    ExitCode::SUCCESS
}

fn print_human(outcomes: &[ScenarioOutcome], smoke: bool, cfg: &HarnessConfig) {
    println!("T6.6 Performance Benchmark");
    println!(
        "mode: {} | samples: {} | synthetic nodes: {} | date: {:#?}",
        if smoke { "smoke" } else { "formal" },
        cfg.samples,
        cfg.node_count,
        SystemTime::now()
    );
    println!();
    println!(
        "{:<5} | {:<22} | {:>9} | {:>9} | {:>9} | {:>12} | {:>8} | {:>7} | verdict",
        "id", "scenario", "median", "min", "max", "RSS KiB", "baseline", "ratio"
    );
    for o in outcomes {
        let baseline = o
            .baseline_ms
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "N/A".to_string());
        let ratio = o
            .ratio
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "N/A".to_string());
        let rss = o
            .rss_kib
            .map(|v| v.to_string())
            .unwrap_or_else(|| "N/A".to_string());
        println!(
            "{:<5} | {:<22} | {:>8.2} | {:>8.2} | {:>8.2} | {:>12} | {:>8} | {:>7} | {}",
            o.id,
            o.label,
            o.median_ms,
            o.min_ms,
            o.max_ms,
            rss,
            baseline,
            ratio,
            o.verdict.label()
        );
    }
}

fn print_json(outcomes: &[ScenarioOutcome], smoke: bool, cfg: &HarnessConfig) {
    let payload = json!({
        "mode": if smoke { "smoke" } else { "formal" },
        "samples": cfg.samples,
        "node_count": cfg.node_count,
        "scenarios": outcomes.iter().map(|o| json!({
            "id": o.id,
            "label": o.label,
            "input": o.input,
            "samples_ms": o.samples_ms,
            "median_ms": o.median_ms,
            "min_ms": o.min_ms,
            "max_ms": o.max_ms,
            "rss_kib": o.rss_kib,
            "baseline_ms": o.baseline_ms,
            "baseline_note": o.baseline_note,
            "ratio": o.ratio,
            "verdict": o.verdict.label(),
            "detail": o.detail,
        })).collect::<Vec<_>>(),
    });
    println!("{payload}");
}
