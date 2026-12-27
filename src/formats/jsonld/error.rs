//! The errors of JSON-LD, and their exit codes.

use {
    crate::ExitCode,
    async_fs_io::FsError,
    rdf_jsonld_codec::{DecodeError, JsonSyntaxError},
    rdf_structural_model::DocumentPosition,
    std::path::PathBuf,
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

/// Why the local copy of a context cannot be used.
#[derive(Debug, thiserror::Error)]
#[error("cannot use the local copy of the context <{iri}>: {problem}")]
pub struct ContextError {
    /// The address of the context.
    pub iri:     String,
    /// The local copy, which a line of a `.namespaces` file names.
    pub file:    PathBuf,
    /// What is wrong with it.
    #[source]
    pub problem: ContextProblem,
}

/// What is wrong with the local copy of a context.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ContextProblem {
    /// It could not be opened.
    #[error(transparent)]
    File(FsError),
    /// It is not JSON, or could not be read.
    #[error("{}{}: {error}", file.display(), Self::line(.position.as_ref()))]
    Json {
        /// The file.
        file:     PathBuf,
        /// What the reader found.
        error:    DecodeError,
        /// Where in the copy.
        position: Option<DocumentPosition>,
    },
    /// It is other JSON.
    #[error("{} has no @context at its top", file.display())]
    NoContext {
        /// The file.
        file: PathBuf,
    },
}

impl ContextProblem {
    fn line(position: Option<&DocumentPosition>) -> String {
        position.map_or_else(String::new, |it| format!(":{}", it.line()))
    }
}

impl ContextError {
    /// The exit code for this failure.
    #[must_use]
    pub const fn exit_code(&self) -> ExitCode {
        match &self.problem {
            ContextProblem::File(_) => ExitCode::Io,
            ContextProblem::Json { error, .. } => exit_code(error),
            ContextProblem::NoContext { .. } => ExitCode::Parse,
        }
    }
}
