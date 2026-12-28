//! [`Entry`] — one line of a document, or what stands for one.

use {
    iri_rfc3987::Iri,
    owl_canonical_form::{OntologyPart, PartComments},
    owl_functional_codec::Event,
    rdf_structural_model::DocumentPosition,
};

/// A part of a document, with the comments that belong to it.
pub(super) struct Entry {
    pub(super) item:     Item,
    pub(super) comments: PartComments,
    pub(super) position: DocumentPosition,
}

/// What a document is made of.
pub(super) enum Item {
    Prefix {
        name:      String,
        namespace: Iri<String>,
    },
    Part(OntologyPart),
    /// The end of the ontology.
    End,
}

impl From<Event> for Item {
    fn from(event: Event) -> Self {
        Self::Part(match event {
            Event::Prefix { name, namespace } => {
                return Self::Prefix { name, namespace };
            },
            Event::End => return Self::End,
            Event::Ontology(id) => OntologyPart::Header(id),
            Event::Import(iri) => OntologyPart::Import(iri),
            Event::OntologyAnnotation(it) => OntologyPart::Annotation(it),
            Event::Axiom(axiom) => OntologyPart::Axiom(axiom),
        })
    }
}

impl From<Item> for Event {
    fn from(item: Item) -> Self {
        match item {
            Item::Prefix { name, namespace } => {
                Self::Prefix { name, namespace }
            },
            Item::End => Self::End,
            Item::Part(OntologyPart::Header(id)) => Self::Ontology(id),
            Item::Part(OntologyPart::Import(iri)) => Self::Import(iri),
            Item::Part(OntologyPart::Annotation(it)) => {
                Self::OntologyAnnotation(it)
            },
            Item::Part(OntologyPart::Axiom(axiom)) => Self::Axiom(axiom),
        }
    }
}
