//! The errors of the XML syntax of OWL 2, and their exit codes.

use {
    crate::{ExitCode, FormatError},
    owl_xml_codec::{EncodingError, Error, PrefixDeclarationError},
    rdf_structural_model::DocumentPosition,
};

/// The element of a rule in SWRL, which is no axiom of OWL 2.
const RULE: &str = "DLSafeRule";

/// Why the source could not be read, and where.
pub(super) fn unreadable(
    error: Error,
    position: Option<DocumentPosition>,
) -> FormatError {
    match (error, position) {
        (Error::UnsupportedElement { name, .. }, Some(position))
            if name.as_str() == RULE =>
        {
            FormatError::Rule { position }
        },
        // The file does not tell which of the two its author has in mind.
        (Error::IriReadings(readings), _) => FormatError::TwoReadings(readings),
        (Error::InvalidOwlApiIri(readings), _) => {
            FormatError::NoReading(readings)
        },
        // The place of the wrong byte itself. A text can start long before.
        (
            Error::Encoding(
                error @ EncodingError::Malformed { byte_offset, line, .. },
            ),
            _,
        ) => {
            FormatError::Read {
                error:    Error::Encoding(error).into(),
                position: Some(DocumentPosition::new(byte_offset, line)),
            }
        },
        (error, position) => {
            FormatError::Read { error: error.into(), position }
        },
    }
}

/// The exit code for an error of the reader.
pub(crate) const fn exit_code(error: &Error) -> ExitCode {
    match error {
        Error::Io(_) => ExitCode::Io,
        Error::InputLimit { .. } |
        Error::EventLimit { .. } |
        Error::TextLimit { .. } |
        Error::BaseLimit { .. } |
        Error::ClassOperandLimit { .. } |
        Error::IndividualOperandLimit { .. } |
        Error::PropertyChainLimit { .. } |
        Error::DepthLimit { .. } |
        Error::AxiomNodeLimit { .. } |
        Error::AxiomTextLimit { .. } |
        Error::ExpansionLimit { .. } |
        Error::EntityDepthLimit { .. } |
        Error::EntityExpansionLimit { .. } |
        Error::CommentLimit { .. } |
        Error::BlankNodeScopeLimit { .. } |
        Error::Prefix(PrefixDeclarationError::Limit { .. }) => ExitCode::Budget,
        // The document is valid, and says other things to other programs.
        Error::TwoBases(_) | Error::EntityBase { .. } => ExitCode::Form,
        _ => ExitCode::Parse,
    }
}

/// The relative IRI that needs the address of the document, if that is the
/// error.
pub(crate) fn unresolved(error: &Error) -> Option<&str> {
    match error {
        Error::RelativeIri { reference } => Some(reference),
        _ => None,
    }
}
