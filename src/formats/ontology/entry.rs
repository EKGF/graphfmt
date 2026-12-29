//! [`Entry`] — one line of a document, or what stands for one.

use {
    iri_rfc3987::Iri,
    owl_canonical_form::{OntologyPart, PartComments},
    rdf_structural_model::DocumentPosition,
};

/// A part of a document, with the comments that belong to it.
pub(in crate::formats) struct Entry {
    pub(in crate::formats) item:     Item,
    pub(in crate::formats) comments: PartComments,
    pub(in crate::formats) position: DocumentPosition,
}

/// What a document is made of.
pub(crate) enum Item {
    Prefix {
        name:      String,
        namespace: Iri<String>,
    },
    Part(OntologyPart),
    /// The end of the ontology.
    End,
}
