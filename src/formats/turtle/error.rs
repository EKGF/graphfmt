//! What the errors of the Turtle reader mean.

use {crate::ExitCode, rdf_turtle_codec::ReadError};

/// The exit code for an error of the Turtle reader.
pub(crate) const fn exit_code(error: &ReadError) -> ExitCode {
    match error {
        ReadError::Io(_) => ExitCode::Io,
        ReadError::TokenLimit { .. } |
        ReadError::PrefixLimit { .. } |
        ReadError::NamespaceLimit { .. } |
        ReadError::BaseLimit { .. } |
        ReadError::NestingLimit { .. } |
        ReadError::NestedTextLimit { .. } |
        ReadError::CommentLimit { .. } |
        ReadError::BlankNodeExhausted => ExitCode::Budget,
        _ => ExitCode::Parse,
    }
}

/// The relative IRI that needs the address of the document, if that is the
/// error.
pub(crate) fn unresolved(error: &ReadError) -> Option<&str> {
    match error {
        ReadError::RelativeIri { reference } => Some(reference),
        _ => None,
    }
}
