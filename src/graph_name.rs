//! [`ToGraphName`] — names of graphs.

use rdf_structural_model::{GraphName, Subject};

/// The name of a graph is an IRI or a blank node, as a subject is.
pub(crate) trait ToGraphName {
    /// The graph that this is the name of.
    fn to_graph_name(&self) -> GraphName;
}

impl ToGraphName for Subject {
    fn to_graph_name(&self) -> GraphName {
        match self.clone() {
            Self::Iri(iri) => GraphName::Iri(iri),
            Self::BlankNode(node) => GraphName::BlankNode(node),
            Self::Extension(never) => match never {},
        }
    }
}
