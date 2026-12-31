//! [`StandardName`] and [`FullIris`] — the names that a syntax with frames
//! writes in a way of its own.

use {
    iri_rfc3987::Iri,
    owl_canonical_form::{IriRole, OntologyPart},
    owl_structural_model::{
        Axiom,
        BuiltInEntity,
        OwlDatatype,
        ReservedAnnotationProperty,
        VocabularyTerm,
    },
};

/// A name that OWL 2 itself defines, such as `owl:Thing` or `rdfs:label`. It
/// has its standard prefix in every document, and needs no frame.
pub(crate) struct StandardName;

impl StandardName {
    /// What all of them start with.
    const START: &str = "http://www.w3.org/";

    pub(crate) fn is(iri: &Iri<String>) -> bool {
        iri.as_str().starts_with(Self::START) &&
            (BuiltInEntity::from_iri(iri).is_some() ||
                ReservedAnnotationProperty::from_iri(iri).is_some() ||
                OwlDatatype::from_iri(iri).is_some())
    }
}

/// The IRIs of one part that Manchester syntax never writes with a prefix. The
/// OWL API reads only full IRIs as the values of annotations, and as the domain
/// and range of an annotation property. A facet has a sign, such as `<=`.
pub(crate) struct FullIris<'a>(Option<&'a Iri<String>>);

impl<'a> FullIris<'a> {
    pub(crate) fn of(part: &'a OntologyPart) -> Self {
        let OntologyPart::Axiom(axiom) = part else {
            return Self(None);
        };
        Self(match &**axiom {
            Axiom::AnnotationPropertyDomain { domain: iri, .. } |
            Axiom::AnnotationPropertyRange { range: iri, .. } => Some(iri),
            _ => None,
        })
    }

    /// Whether `iri`, which has this `role` in the part, is one of them.
    pub(crate) fn has(&self, role: IriRole, iri: &Iri<String>) -> bool {
        match role {
            IriRole::Address | IriRole::Value | IriRole::Facet => true,
            IriRole::Term => self.0.is_some_and(|it| std::ptr::eq(it, iri)),
            _ => false,
        }
    }
}
