//! [`Ontologies`] — the ontology that a document is about.

use {
    iri_rfc3987::Iri,
    rdf_structural_model::{Subject, Term, Triple},
};

/// The ontologies in a document.
#[derive(Debug, Default)]
pub(super) enum Ontologies {
    #[default]
    None,
    One(Subject),
    Several,
}

impl Ontologies {
    const ONTOLOGY: &str = "http://www.w3.org/2002/07/owl#Ontology";
    const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

    pub(super) fn see(&mut self, triple: &Triple) {
        let is_ontology = triple.predicate().as_str() == Self::TYPE &&
            matches!(
                triple.object(),
                Term::Iri(kind) if kind.as_str() == Self::ONTOLOGY
            );
        if !is_ontology {
            return;
        }
        match self {
            Self::None => *self = Self::One(triple.subject().clone()),
            Self::One(known) if known != triple.subject() => {
                *self = Self::Several;
            },
            Self::One(_) | Self::Several => {},
        }
    }

    /// The only ontology, if it has a name.
    pub(super) fn only(&self) -> Option<&Iri<String>> {
        match self {
            Self::One(Subject::Iri(iri)) => Some(iri),
            _ => None,
        }
    }
}
