//! The exit codes for the errors of the Turtle reader.

use {crate::ExitCode, rdf_turtle_codec::ReadError};

/// The exit code for an error of the Turtle reader.
pub(crate) const fn exit_code(error: &ReadError) -> ExitCode {
    match error {
        ReadError::Io(_) => ExitCode::Io,
        ReadError::TokenLimit { .. } |
        ReadError::PrefixLimit { .. } |
        ReadError::NestingLimit { .. } |
        ReadError::NestedTextLimit { .. } |
        ReadError::CommentLimit { .. } |
        ReadError::BlankNodeExhausted => ExitCode::Budget,
        _ => ExitCode::Parse,
    }
}
