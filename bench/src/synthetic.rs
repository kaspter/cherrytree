//! Deterministic synthetic tree for the S2/S3 scenarios.
//!
//! The tree is generated from a fixed seed and fixed branch factor; no wall
//! clock or random source participates. Two builds of the same node count
//! produce byte-equivalent node names and body text (covered by the unit test).

use ct_core::{Document, NodeContent, NodeData, NodeId, PLAIN_TEXT_SYNTAX};

/// Fixed branching factor for the synthetic tree (frozen for cross-run comparison, OBS-04).
pub const BRANCH_FACTOR: usize = 5;

/// Fixed generator seed (frozen, OBS-04).
pub const SEED: u64 = 20_261_228;

/// Deterministic LCG so the generator is explicitly seeded even though node
/// names/body text are index-derived.
struct Lcg {
    state: u64,
}

impl Lcg {
    fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(1),
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.state
    }
}

/// Build a synthetic document with `node_count` nodes.
///
/// Nodes are appended breadth-first under the root, `BRANCH_FACTOR` children
/// per parent. Every seventh node carries a body containing the search hit
/// word "cherrytree" so S3 has a reproducible hit set.
#[must_use]
pub fn build_tree(node_count: usize) -> Document {
    let mut doc = Document::new();
    let mut lcg = Lcg::new(SEED);
    let mut queue = vec![NodeId::ROOT];
    let mut created = 0usize;

    while created < node_count && !queue.is_empty() {
        let parent = queue.remove(0);
        for _ in 0..BRANCH_FACTOR {
            if created >= node_count {
                break;
            }
            created += 1;
            let salt = lcg.next_u64() % 100;
            let body = if created % 7 == 0 {
                format!("cherrytree anchor node {created} salt {salt}")
            } else {
                format!("body node {created} salt {salt}")
            };
            let mut data = NodeData::new(format!("Node {created}"));
            data.syntax = PLAIN_TEXT_SYNTAX.to_string();
            let content = NodeContent::from_plain_text(body);
            if let Ok(id) = doc.create_node(parent, data, content) {
                queue.push(id);
            }
        }
    }
    doc
}

/// Traverse the tree: preorder ids, node entries, and per-node child lists.
/// Returns the accumulated plain-text length as a side effect so the traversal
/// is not optimized away.
#[must_use]
pub fn traverse(doc: &Document) -> usize {
    let mut acc = 0usize;
    for id in doc.tree.preorder() {
        if let Some(entry) = doc.tree.get(id) {
            acc += entry.content.plain_text().len();
        }
    }
    for (_id, entry) in doc.tree.nodes() {
        acc += entry.content.plain_text().len();
    }
    for id in doc.tree.node_ids() {
        if let Ok(children) = doc.tree.children_of(id) {
            acc += children.len();
        }
    }
    acc
}

/// Concatenated plain text of every node, in preorder, for determinism checks.
#[cfg(test)]
fn fingerprint(doc: &Document) -> String {
    let mut out = String::new();
    for id in doc.tree.preorder() {
        if let Some(entry) = doc.tree.get(id) {
            out.push_str(&entry.data.name);
            out.push('\n');
            out.push_str(&entry.content.plain_text());
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_requested_node_count() {
        let doc = build_tree(200);
        assert_eq!(doc.tree.nodes().count(), 200);
    }

    #[test]
    fn generator_is_deterministic() {
        let first = build_tree(200);
        let second = build_tree(200);
        assert_eq!(fingerprint(&first), fingerprint(&second));
        assert_eq!(first.tree.nodes().count(), second.tree.nodes().count());
    }

    #[test]
    fn traversal_runs_over_full_tree() {
        let doc = build_tree(120);
        let acc = traverse(&doc);
        assert!(acc > 0);
    }
}
