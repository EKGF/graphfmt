//! The exit codes for the errors of the N3 reader.

use {crate::ExitCode, rdf_n3_codec::ReadError};

/// The exit code for an error of the N3 reader.
pub(crate) const fn exit_code(error: &ReadError) -> ExitCode {
    match error {
        ReadError::Io(_) => ExitCode::Io,
        error if error.is_limit() => ExitCode::Budget,
        _ => ExitCode::Parse,
    }
}
