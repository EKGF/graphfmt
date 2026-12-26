//! The exit codes for the errors of the N3 reader.

use {crate::ExitCode, rdf_n3_codec::ReadError};

/// The exit code for an error of the N3 reader.
pub(crate) const fn exit_code(error: &ReadError) -> ExitCode {
    match error {
        ReadError::Io(_) => ExitCode::Io,
        ReadError::TokenLimit { .. } |
        ReadError::PrefixLimit { .. } |
        ReadError::NestingLimit { .. } |
        ReadError::HeldTextLimit { .. } |
        ReadError::QuantifierLimit { .. } |
        ReadError::KeywordLimit { .. } |
        ReadError::CommentLimit { .. } => ExitCode::Budget,
        _ => ExitCode::Parse,
    }
}
