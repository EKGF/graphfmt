//! What the errors of the RDF/XML reader mean.

use {crate::ExitCode, rdf_xml_codec::Error};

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
        Error::DepthLimit { .. } |
        Error::EntityDepthLimit { .. } |
        Error::EntityExpansionLimit { .. } => ExitCode::Budget,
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
