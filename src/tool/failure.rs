//! [`Failure`] — why one input was not formatted.

use {
    super::{ExitCode, column::Place},
    crate::FormatError,
    async_fs_io::FsError,
    std::{io, path::Path},
};

/// Why one input was not formatted.
#[derive(Debug, thiserror::Error)]
pub(super) enum Failure {
    #[error("{error}")]
    Format {
        #[source]
        error: FormatError,
        place: Option<Place>,
    },
    #[error(transparent)]
    File(#[from] FsError),
    #[error(transparent)]
    Stream(#[from] io::Error),
    #[error("not a regular file")]
    NotAFile,
    #[error("changed by another program while it was being formatted")]
    ChangedMeanwhile,
}

impl Failure {
    pub(super) const fn exit_code(&self) -> ExitCode {
        match self {
            Self::Format { error, .. } => error.exit_code(),
            Self::File(_) |
            Self::Stream(_) |
            Self::NotAFile |
            Self::ChangedMeanwhile => ExitCode::Io,
        }
    }

    /// The line for standard error: file, line and column, message.
    pub(super) fn report(&self, name: &Path) -> String {
        let name = name.display();
        match self {
            Self::Format { place: Some(place), .. } => {
                format!("{name}:{place}: error: {self}\n")
            },
            _ => format!("{name}: error: {self}\n"),
        }
    }
}
