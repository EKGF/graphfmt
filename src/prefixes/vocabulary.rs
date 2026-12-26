//! [`Vocabulary`] — where an IRI stands for a term of a vocabulary.

use {iri_rfc3987::Iri, rdf_turtle_codec::NameRole};

/// Decides which IRIs of a statement deserve a generated prefix: the terms of
/// a vocabulary, and not the links to other documents. This is the only place
/// that knows, apart from
/// [`SubjectNamespaces`](super::subjects::SubjectNamespaces), which knows the
/// ontologies. It looks at one statement at a time, so the order of the
/// statements makes no difference.
///
/// A term is
///
/// - every subject that is not an ontology, every property and every datatype
///   that is written;
/// - the value of a property that OWL, RDFS or RDF define to take a class, a
///   datatype or a property, such as `rdf:type` or `owl:onProperty`;
/// - a member of an RDF list, for the lists of `owl:unionOf` and
///   `owl:propertyChainAxiom`. One statement does not tell what a list is for,
///   so this includes the individuals of `owl:oneOf`.
pub(super) struct Vocabulary;

impl Vocabulary {
    /// The properties whose values are terms.
    const TAKE_TERMS: [&str; 22] = [
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#first",
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#predicate",
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
        "http://www.w3.org/2000/01/rdf-schema#domain",
        "http://www.w3.org/2000/01/rdf-schema#range",
        "http://www.w3.org/2000/01/rdf-schema#subClassOf",
        "http://www.w3.org/2000/01/rdf-schema#subPropertyOf",
        "http://www.w3.org/2002/07/owl#allValuesFrom",
        "http://www.w3.org/2002/07/owl#annotatedProperty",
        "http://www.w3.org/2002/07/owl#assertionProperty",
        "http://www.w3.org/2002/07/owl#complementOf",
        "http://www.w3.org/2002/07/owl#datatypeComplementOf",
        "http://www.w3.org/2002/07/owl#disjointWith",
        "http://www.w3.org/2002/07/owl#equivalentClass",
        "http://www.w3.org/2002/07/owl#equivalentProperty",
        "http://www.w3.org/2002/07/owl#inverseOf",
        "http://www.w3.org/2002/07/owl#onClass",
        "http://www.w3.org/2002/07/owl#onDataRange",
        "http://www.w3.org/2002/07/owl#onDatatype",
        "http://www.w3.org/2002/07/owl#onProperty",
        "http://www.w3.org/2002/07/owl#propertyDisjointWith",
        "http://www.w3.org/2002/07/owl#someValuesFrom",
    ];

    /// Whether an IRI in `role` in a statement with `predicate` is a term.
    pub(super) fn has(role: NameRole, predicate: &Iri<String>) -> bool {
        match role {
            NameRole::Subject | NameRole::Property | NameRole::Datatype => true,
            NameRole::Object => {
                Self::TAKE_TERMS.binary_search(&predicate.as_str()).is_ok()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Vocabulary;

    #[test]
    fn the_table_is_sorted() {
        assert!(Vocabulary::TAKE_TERMS.is_sorted());
    }
}
