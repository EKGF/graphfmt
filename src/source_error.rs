//! [`SourceError`] — why a source could not be read.

use {
    crate::{
        ExitCode,
        formats::{functional, jsonld, lines, n3, rdf_xml, rdfa, turtle},
    },
    owl_functional_codec::ReadError as FunctionalReadError,
    rdf_jsonld_codec::DecodeError as JsonLdReadError,
    rdf_line_codec::LineError,
    rdf_n3_codec::ReadError as N3ReadError,
    rdf_rdfa_codec::Error as RdfaReadError,
    rdf_turtle_codec::ReadError as TurtleReadError,
    rdf_xml_codec::Error as RdfXmlReadError,
};

/// Why a source could not be read.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SourceError {
    /// It is not Turtle, or reading failed.
    #[error(transparent)]
    Turtle(#[from] TurtleReadError),
    /// It is not RDF/XML, or reading failed.
    #[error(transparent)]
    RdfXml(#[from] RdfXmlReadError),
    /// It is not Notation3, or reading failed.
    #[error(transparent)]
    N3(#[from] N3ReadError),
    /// It is not N-Triples or N-Quads, or reading failed.
    #[error(transparent)]
    Lines(#[from] LineError),
    /// It is not JSON, or reading failed.
    #[error(transparent)]
    JsonLd(#[from] JsonLdReadError),
    /// It is not in the functional syntax of OWL, or reading failed.
    #[error(transparent)]
    OwlFunctional(Box<FunctionalReadError>),
    /// The page or its RDFa is not valid, or reading failed.
    #[error(transparent)]
    Rdfa(#[from] RdfaReadError),
}

impl From<FunctionalReadError> for SourceError {
    fn from(error: FunctionalReadError) -> Self {
        Self::OwlFunctional(Box::new(error))
    }
}

impl SourceError {
    /// The exit code for this failure.
    #[must_use]
    pub const fn exit_code(&self) -> ExitCode {
        match self {
            Self::Turtle(error) => turtle::exit_code(error),
            Self::RdfXml(error) => rdf_xml::exit_code(error),
            Self::N3(error) => n3::exit_code(error),
            Self::Lines(error) => lines::exit_code(error),
            Self::JsonLd(error) => jsonld::exit_code(error),
            Self::OwlFunctional(error) => functional::exit_code(error),
            Self::Rdfa(error) => rdfa::exit_code(error),
        }
    }

    /// The relative IRI that needs the address of the document, if that is
    /// why it could not be read. It is empty for the document itself.
    #[must_use]
    pub fn unresolved(&self) -> Option<&str> {
        match self {
            Self::Turtle(error) => turtle::unresolved(error),
            Self::RdfXml(error) => rdf_xml::unresolved(error),
            Self::Rdfa(error) => rdfa::unresolved(error),
            Self::JsonLd(error) => jsonld::unresolved(error),
            Self::Lines(_) | Self::N3(_) | Self::OwlFunctional(_) => None,
        }
    }
}
