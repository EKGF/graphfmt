//! [`ProjectError`] — why a `.namespaces` file cannot be used.

use {
    crate::ExitCode,
    async_fs_io::FsError,
    iri_namespace::NamespacesError,
    std::path::PathBuf,
};

/// Why the `.namespaces` files of a project cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// A file could not be read.
    #[error(transparent)]
    File(#[from] FsError),
    /// A line of a file is not valid.
    #[error("{}:{}: {}", path.display(), error.line(), error.kind())]
    Line {
        /// The file.
        path:  PathBuf,
        /// What is wrong.
        error: Box<NamespacesError>,
    },
    /// The pattern of a path exclusion is not valid.
    #[error("{}: '!{pattern}' is not a path pattern: {error}", path.display())]
    Pattern {
        /// The file.
        path:    PathBuf,
        /// The pattern.
        pattern: String,
        /// What is wrong.
        error:   Box<ignore::Error>,
    },
}

impl ProjectError {
    /// The exit code for this failure.
    #[must_use]
    pub const fn exit_code(&self) -> ExitCode {
        match self {
            Self::File(_) => ExitCode::Io,
            Self::Line { .. } | Self::Pattern { .. } => ExitCode::Parse,
        }
    }
}
