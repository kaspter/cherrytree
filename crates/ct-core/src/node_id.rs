//! Stable node identifier with the document root sentinel.

use std::fmt;

/// Identifier of a node in a [`crate::Document`] tree.
///
/// `NodeId(0)` ([`NodeId::ROOT`]) is the implicit document root: it exists in
/// every tree, cannot be inserted, moved, or removed, and owns the top-level
/// nodes. Real nodes use positive ids matching the upstream `node.node_id`
/// and `children.node_id` columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct NodeId(i64);

impl NodeId {
    /// The implicit document root (`0`).
    pub const ROOT: Self = Self(0);

    /// Wrap a raw SQLite/XML node id without validating it.
    pub const fn new(raw: i64) -> Self {
        Self(raw)
    }

    /// Return the raw id as stored in SQLite/XML.
    pub const fn raw(self) -> i64 {
        self.0
    }

    /// Whether this id denotes the implicit document root.
    pub const fn is_root(self) -> bool {
        self.0 == 0
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<i64> for NodeId {
    fn from(raw: i64) -> Self {
        Self::new(raw)
    }
}

impl From<NodeId> for i64 {
    fn from(id: NodeId) -> Self {
        id.raw()
    }
}

#[cfg(test)]
mod tests {
    use super::NodeId;

    #[test]
    fn root_is_zero_and_display_is_raw() {
        let root = NodeId::ROOT;
        assert!(root.is_root());
        assert_eq!(root.raw(), 0);
        assert_eq!(root.to_string(), "0");

        let id = NodeId::new(42);
        assert!(!id.is_root());
        assert_eq!(id.raw(), 42);
        assert_eq!(42, i64::from(id));
    }
}
