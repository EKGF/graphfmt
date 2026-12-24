//! Finds relative IRIs that nothing resolves.

use {
    super::FormError,
    iri_rfc3987::Iri,
    rdf_structural_model::{Subject, Term, Triple},
};

/// The IRI references of a document.
pub(crate) struct References;

impl References {
    /// The base for a document that sets none. Its scheme is not used for
    /// anything else, so an IRI that has it was relative.
    const UNRESOLVED: &str = "graphfmt-unresolved://document/";

    /// The scope of the blank nodes of a document.
    pub(crate) fn scope() -> Iri<String> {
        Iri::parse("urn:graphfmt:document")
            .expect("the scope is an IRI")
            .into()
    }

    pub(crate) fn unresolved_base() -> Iri<String> {
        Iri::parse(Self::UNRESOLVED)
            .expect("the base is an IRI")
            .into()
    }

    /// Refuse a statement with an IRI that was resolved against no real base.
    pub(crate) fn check(triple: &Triple) -> Result<(), FormError> {
        if let Subject::Iri(iri) = triple.subject() {
            Self::check_iri(iri)?;
        }
        Self::check_iri(triple.predicate())?;
        match triple.object() {
            Term::Iri(iri) => Self::check_iri(iri),
            Term::Literal(literal) => {
                Self::check_iri(literal.metadata().datatype())
            },
            _ => Ok(()),
        }
    }

    fn check_iri(iri: &Iri<String>) -> Result<(), FormError> {
        let scheme = "graphfmt-unresolved:";
        match iri.as_str().strip_prefix(scheme) {
            None => Ok(()),
            Some(rest) => {
                let document = &Self::UNRESOLVED[scheme.len()..];
                let reference = rest.strip_prefix(document).unwrap_or(rest);
                let reference = reference.to_owned();
                Err(FormError::RelativeIri { reference })
            },
        }
    }
}
