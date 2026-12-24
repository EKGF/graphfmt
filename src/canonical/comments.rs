//! [`Comments`] — what happens to the comments of a document.

/// What happens to the comments of a document. They are not part of the
/// graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comments {
    /// Each one stays with what it belongs to: what follows it if it has a
    /// line of its own, and else what stands before it on its line.
    Keep,
    /// The new document has none.
    Remove,
}
