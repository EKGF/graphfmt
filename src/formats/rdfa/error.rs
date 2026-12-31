//! What the errors of the RDFa reader mean.

use {
    crate::{ExitCode, FormatError, SourceError},
    rdf_rdfa_codec::{DocumentPosition, EncodingError, Error},
};

/// The failure for an error of the RDFa reader, which stopped at this tag or
/// text.
pub(super) fn failure(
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
    FormatError::Read { error: SourceError::Rdfa(error), position }
}

/// The exit code for an error of the RDFa reader.
pub(crate) const fn exit_code(error: &Error) -> ExitCode {
    match error {
        Error::Io(_) => ExitCode::Io,
        Error::InputLimit { .. } |
        Error::DepthLimit { .. } |
        Error::ListLimit { .. } |
        Error::PatternLimit { .. } |
        Error::AttributeLimit { .. } |
        Error::PrefixLimit { .. } |
        Error::DeclaredPrefixLimit { .. } |
        Error::DeclaredIriLimit { .. } |
        Error::HeadLimit { .. } |
        Error::ElementLimit { .. } |
        Error::ExpansionLimit { .. } |
        Error::EntityDepthLimit { .. } |
        Error::Encoding(EncodingError::DeclarationLimit { .. }) => {
            ExitCode::Budget
        },
        _ => ExitCode::Parse,
    }
}

/// The relative IRI that needs the address of the page, if that is the error.
/// It is empty for the page itself.
pub(crate) fn unresolved(error: &Error) -> Option<&str> {
    match error {
        Error::RelativeIri { reference } => Some(reference),
        _ => None,
    }
}
