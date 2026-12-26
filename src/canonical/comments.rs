//! [`Comments`] — what happens to the comments of a document.

/// What happens to the comments of a document. They are not part of the
/// graph, and nobody who only sees the graph sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comments {
    /// A remark above a named subject becomes a `skos:editorialNote` of that
    /// subject, and one at the top of the document a note of its ontology.
    /// This is the only case in which formatting changes the graph: it adds
    /// these notes. The comments that the OWL API writes into every file are
    /// left out: the banners of its sections, its own name and version, and the
    /// IRI of a subject above that subject. All other comments stay, as with
    /// [`Self::Keep`].
    ToNotes,
    /// Each one stays with what it belongs to: what follows it if it has a
    /// line of its own, and else what stands before it on its line.
    Keep,
    /// The new document has none.
    Remove,
}
