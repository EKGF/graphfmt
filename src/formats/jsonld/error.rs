//! The exit codes for the errors of the JSON reader.

use {
    crate::ExitCode,
    rdf_jsonld_codec::{DecodeError, JsonSyntaxError},
};

/// The exit code for an error of the JSON reader.
pub(crate) const fn exit_code(error: &DecodeError) -> ExitCode {
    match error {
        DecodeError::Io(_) => ExitCode::Io,
        DecodeError::Json(
            JsonSyntaxError::ValueLimit { .. } |
            JsonSyntaxError::DepthLimit { .. },
        ) => ExitCode::Budget,
        _ => ExitCode::Parse,
    }
}
