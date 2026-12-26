//! Core model error types.

use thiserror::Error;

use crate::NodeId;

/// Errors returned by fallible core-model operations.
///
/// This type is deliberately free of storage or UI context: callers map their
/// own IO/parse failures into their layer's error type.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    /// The requested node does not exist in the tree.
    #[error("node {0:?} not found")]
    NodeNotFound(NodeId),

    /// A node with this id already exists in the tree.
    #[error("node {0:?} already exists")]
    DuplicateNodeId(NodeId),

    /// A node id outside the valid range was supplied.
    ///
    /// Id `0` is reserved for the document root; negative ids are invalid.
    #[error("invalid node id {0:?}: node ids must be positive; 0 is reserved for the root")]
    InvalidNodeId(NodeId),

    /// Moving a node below itself or one of its descendants would create a cycle.
    #[error("cannot move node {node:?} below its descendant {new_parent:?}")]
    WouldCreateCycle {
        /// The node being moved.
        node: NodeId,
        /// The proposed new parent that is the node itself or a descendant.
        new_parent: NodeId,
    },

    /// A child insertion index is outside `0..=len` for the parent's children.
    #[error("child index {index} out of bounds for parent {parent:?} (len {len})")]
    ChildIndexOutOfBounds {
        /// Parent whose child list was indexed.
        parent: NodeId,
        /// Supplied index (or index after the proposed move).
        index: usize,
        /// Number of children currently attached to the parent.
        len: usize,
    },

    /// The document root is implicit and cannot be inserted, moved, or removed.
    #[error("the document root cannot be mutated as a node")]
    RootNotMutable,
}
