//! The exit codes for the errors of the RDFa reader.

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
