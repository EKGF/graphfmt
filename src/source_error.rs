//! [`SourceError`] and [`ContentError`] — why a source could not be read.

use {
    crate::{
        ExitCode,
        Syntax,
        formats::{
            functional,
            jsonld,
            lines,
            manchester,
            n3,
            owl_json,
            owl_xml,
            rdf_xml,
            rdfa,
            turtle,
        },
    },
    owl_functional_codec::ReadError as FunctionalReadError,
    owl_json_codec::ReadError as OwlJsonReadError,
    owl_manchester_codec::ReadError as ManchesterReadError,
    owl_xml_codec::Error as OwlXmlReadError,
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
    /// It is not OWL/XML, or reading failed.
    #[error(transparent)]
    OwlXml(Box<OwlXmlReadError>),
    /// It is not in the Manchester syntax of OWL, or reading failed.
    #[error(transparent)]
    OwlManchester(Box<ManchesterReadError>),
    /// It is not OWL/JSON, or reading failed.
    #[error("{}", owl_json::Explained(.0))]
    OwlJson(#[from] OwlJsonReadError),
    /// The page or its RDFa is not valid, or reading failed.
    #[error(transparent)]
    Rdfa(#[from] RdfaReadError),
}

impl From<OwlXmlReadError> for SourceError {
    fn from(error: OwlXmlReadError) -> Self { Self::OwlXml(Box::new(error)) }
}

impl From<ManchesterReadError> for SourceError {
    fn from(error: ManchesterReadError) -> Self {
        Self::OwlManchester(Box::new(error))
    }
}

impl From<FunctionalReadError> for SourceError {
    fn from(error: FunctionalReadError) -> Self {
        Self::OwlFunctional(Box::new(error))
    }
}

impl SourceError {
    /// The exit code for this failure.
    #[must_use]
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Self::Turtle(error) => turtle::exit_code(error),
            Self::RdfXml(error) => rdf_xml::exit_code(error),
            Self::N3(error) => n3::exit_code(error),
            Self::Lines(error) => lines::exit_code(error),
            Self::JsonLd(error) => jsonld::exit_code(error),
            Self::OwlFunctional(error) => functional::exit_code(error),
            Self::OwlXml(error) => owl_xml::exit_code(error),
            Self::OwlManchester(error) => manchester::exit_code(error),
            Self::OwlJson(error) => owl_json::exit_code(error),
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
            Self::OwlXml(error) => owl_xml::unresolved(error),
            Self::JsonLd(error) => jsonld::unresolved(error),
            Self::Lines(_) |
            Self::N3(_) |
            Self::OwlFunctional(_) |
            Self::OwlJson(_) |
            Self::OwlManchester(_) => None,
        }
    }
}

/// Why the content of a file does not tell a format that graphfmt can read, if
/// its name does not tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ContentError {
    /// It is in UTF-16, and this format cannot be.
    #[error("this is {0} in UTF-16, but {0} is always in UTF-8; save it so")]
    Utf16(Syntax),
    /// It is no format that such a file usually has.
    #[error(
        "the start of the file does not tell its format: it is not RDF/XML, \
         OWL/XML, OWL functional syntax, OWL Manchester syntax or Turtle. If \
         it has another one, add --syntax"
    )]
    Unknown,
}
