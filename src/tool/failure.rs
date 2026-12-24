//! [`Failure`] — why one input was not formatted.

use {
    super::{ExitCode, column::Place},
    crate::{FormatError, ProjectError, Syntax},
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
    Project(#[from] ProjectError),
    #[error(
        "the file name does not tell the syntax; pass --syntax turtle or \
         --syntax rdf-xml"
    )]
    UnknownSyntax,
    #[error(
        "the canonical form is not available for {0} yet; pass --fibo for the \
         layout that rdf-toolkit 2.0 writes for FIBO"
    )]
    FormNotAvailable(Syntax),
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
            Self::Project(error) => error.exit_code(),
            Self::UnknownSyntax | Self::FormNotAvailable(_) => ExitCode::Usage,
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
            Self::Format {
                place: Some(place),
                error: FormatError::Comments { .. },
            } => {
                format!(
                    "{name}:{place}: error: {self}; --remove-comments formats \
                     it without them\n"
                )
            },
            Self::Format { place: Some(place), .. } => {
                format!("{name}:{place}: error: {self}\n")
            },
            _ => format!("{name}: error: {self}\n"),
        }
    }
}
