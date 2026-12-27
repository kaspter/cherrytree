//! T4.2 tree sidebar: large-tree projection performance benchmark (headless).
//!
//! Builds a 10,000-node synthetic tree and measures the visible-row projection
//! CPU time. The pure projection runs without any display; the GPUI virtual
//! list itself is covered by the Xvfb smoke script. Threshold: the projection
//! must stay under the budget below; the measured value is printed for the
//! T4.2 report.

#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::time::Instant;

use ct_core::{Document, NodeContent, NodeData, NodeId};
use ct_ui::tree::{TreeIconConfig, visible_rows};

/// Projection budget for 10,000 rows (CPU time, one core).
const PERF_BUDGET_MS: u128 = 500;

fn synthetic_tree(node_count: usize) -> Document {
    let mut doc = Document::new();
    for index in 0..node_count {
        let name = format!("node-{index:05}");
        doc.create_node(
            NodeId::ROOT,
            NodeData::new(name),
            NodeContent::from_plain_text("perf"),
        )
        .unwrap();
    }
    doc
}

#[test]
fn ten_thousand_node_projection_stays_within_budget() {
    const NODE_COUNT: usize = 10_000;
    let doc = synthetic_tree(NODE_COUNT);
    let expanded: HashSet<NodeId> = doc.tree.node_ids().collect();
    let cfg = TreeIconConfig::default();

    let started = Instant::now();
    let rows = visible_rows(&doc, &expanded, &cfg);
    let elapsed = started.elapsed();

    assert_eq!(rows.len(), NODE_COUNT);
    println!(
        "tree projection: {NODE_COUNT} rows in {} ms",
        elapsed.as_millis()
    );
    assert!(
        elapsed.as_millis() < PERF_BUDGET_MS,
        "projection exceeded the {PERF_BUDGET_MS} ms budget: {} ms",
        elapsed.as_millis()
    );
}
