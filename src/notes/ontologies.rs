//! [`Ontologies`] — the ontology that a document is about.

use {
    iri_rfc3987::Iri,
    rdf_structural_model::{GraphName, Quad, Subject, Term},
};

/// The ontologies in a document.
#[derive(Debug, Default)]
pub(super) enum Ontologies {
    #[default]
    None,
    /// In this graph.
    One(Box<(GraphName, Subject)>),
    Several,
}

impl Ontologies {
    const ONTOLOGY: &str = "http://www.w3.org/2002/07/owl#Ontology";
    const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

    pub(super) fn see(&mut self, quad: &Quad) {
        let triple = quad.triple();
        let is_ontology = triple.predicate().as_str() == Self::TYPE &&
            matches!(
                triple.object(),
                Term::Iri(kind) if kind.as_str() == Self::ONTOLOGY
            );
        if !is_ontology {
            return;
        }
        match self {
            Self::None => {
                let graph = quad.graph().clone();
                let ontology = (graph, triple.subject().clone());
                *self = Self::One(Box::new(ontology));
            },
            Self::One(known)
                if known.1 != *triple.subject() || known.0 != *quad.graph() =>
            {
                *self = Self::Several;
            },
            Self::One(..) | Self::Several => {},
        }
    }

    /// The only ontology, if it has a name, and the graph that it is in. One
    /// in two graphs is two.
    pub(super) fn only(&self) -> Option<(&GraphName, &Iri<String>)> {
        match self {
            Self::One(known) => {
                match &**known {
                    (graph, Subject::Iri(iri)) => Some((graph, iri)),
                    _ => None,
                }
            },
            Self::None | Self::Several => None,
        }
    }
}
