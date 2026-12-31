//! What the errors of the RDF/XML reader mean.

use {
    crate::{ExitCode, FormatError, SourceError},
    rdf_xml_codec::{DocumentPosition, EncodingError, Error},
};

/// The failure for an error of the RDF/XML reader, which stopped at this tag
/// or text.
pub(crate) fn failure(
    error: Error,
    position: Option<DocumentPosition>,
) -> FormatError {
    let position = match &error {
        // The place of the wrong byte itself. A text can start long before.
        Error::Encoding(EncodingError::Malformed {
            byte_offset, line, ..
        }) => Some(DocumentPosition::new(*byte_offset, *line)),
        _ => position,
    };
    FormatError::Read { error: SourceError::RdfXml(error), position }
}

/// The exit code for an error of the RDF/XML reader.
pub(crate) const fn exit_code(error: &Error) -> ExitCode {
    match error {
        Error::Io(_) => ExitCode::Io,
        Error::InputLimit { .. } |
        Error::IdLimit { .. } |
        Error::PrefixLimit { .. } |
        Error::EventLimit { .. } |
        Error::CommentLimit { .. } |
        Error::LiteralLimit { .. } |
        Error::XmlLiteralLimit { .. } |
        Error::DepthLimit { .. } |
        Error::TripleTermLimit { .. } |
        Error::EntityDepthLimit { .. } |
        Error::EntityExpansionLimit { .. } |
        Error::Encoding(EncodingError::DeclarationLimit { .. }) => {
            ExitCode::Budget
        },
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
