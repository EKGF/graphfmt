//! [`DocumentGraph`] — how a message calls a graph.

use {
    rdf_structural_model::{BlankNodeLabel, GraphName},
    std::fmt,
};

/// A named graph, as a person finds it in the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentGraph {
    /// Its name: an IRI in `<` and `>`, or a label such as `_:b1`.
    Named(String),
    /// The document gives it no name, such as `[] { … }` in TriG, or an object
    /// with `@graph` and without `@id` in JSON-LD.
    Nameless,
}

impl DocumentGraph {
    /// The graph that a reader calls `name`, as N-Quads writes it. This is not
    /// for the readers of N-Triples and N-Quads: they keep every label as it
    /// is, also one that another reader would have made.
    pub(crate) fn from_name(name: String) -> Self {
        let Some(label) = name.strip_prefix("_:") else {
            return Self::Named(name);
        };
        BlankNodeLabel::document_label(label).map_or(Self::Nameless, |own| {
            Self::Named(format!("_:{own}"))
        })
    }

    /// The name of `graph` as N-Quads writes it, if it has one.
    pub(crate) fn name(graph: &GraphName) -> Option<String> {
        match graph {
            GraphName::Default => None,
            GraphName::Iri(iri) => Some(format!("<{iri}>")),
            GraphName::BlankNode(node) => Some(format!("_:{}", node.label())),
            GraphName::Extension(never) => match *never {},
        }
    }
}

impl From<&GraphName> for DocumentGraph {
    fn from(graph: &GraphName) -> Self {
        Self::name(graph).map_or(Self::Nameless, Self::from_name)
    }
}

impl fmt::Display for DocumentGraph {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Named(name) => write!(out, "the graph {name}"),
            Self::Nameless => {
                out.write_str("a named graph without a name of its own")
            },
        }
    }
}
