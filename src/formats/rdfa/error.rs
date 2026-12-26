//! What the errors of the RDFa reader mean.

use {crate::ExitCode, rdf_rdfa_codec::Error};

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
        Error::ExpansionLimit { .. } => ExitCode::Budget,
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
