//! The exit codes for the errors of the line reader.

use {
    crate::ExitCode,
    rdf_line_codec::{LineError, RecordError},
};

/// The exit code for an error of the line reader.
pub(crate) const fn exit_code(error: &LineError) -> ExitCode {
    match error {
        LineError::Record(RecordError::TooLong { .. }) |
        LineError::NestingLimit { .. } |
        LineError::CommentLimit { .. } => ExitCode::Budget,
        LineError::Record(RecordError::Io(_) | RecordError::Stopped) => {
            ExitCode::Io
        },
        LineError::Syntax(_) | LineError::UnsupportedVersion(_) => {
            ExitCode::Parse
        },
    }
}
