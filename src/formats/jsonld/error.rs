//! The errors of JSON-LD, and their exit codes.

use {
    crate::ExitCode,
    async_fs_io::FsError,
    iri_rfc3987::Iri,
    rdf_jsonld_codec::{
        ContextLoadError,
        DecodeError,
        JsonSyntaxError,
        LossKind,
    },
    rdf_structural_model::DocumentPosition,
    std::path::PathBuf,
};

/// The exit code for an error of the JSON reader.
pub(crate) const fn exit_code(error: &DecodeError) -> ExitCode {
    match error {
        DecodeError::Io(_) |
        DecodeError::ContextLoad {
            source: ContextLoadError::Io(_), ..
        } => ExitCode::Io,
        DecodeError::Json(
            JsonSyntaxError::ValueLimit { .. } |
            JsonSyntaxError::DepthLimit { .. },
        ) |
        DecodeError::ResourceLimit(_) |
        DecodeError::InputLimit { .. } |
        DecodeError::QuadLimit { .. } |
        DecodeError::ContextLoad {
            source:
                ContextLoadError::TooLarge { .. } |
                ContextLoadError::LoadLimit { .. },
            ..
        } => ExitCode::Budget,
        DecodeError::DataLoss(lost) => loss_exit_code(lost.kind()),
        _ => ExitCode::Parse,
    }
}

/// Some of what a graph cannot have is not valid JSON-LD either.
const fn loss_exit_code(kind: LossKind) -> ExitCode {
    match kind {
        LossKind::RelativeIri |
        LossKind::InvalidIri |
        LossKind::InvalidBase |
        LossKind::InvalidTerm |
        LossKind::InvalidLanguage |
        LossKind::MissingLanguage |
        LossKind::RepeatedMember => ExitCode::Parse,
        _ => ExitCode::Form,
    }
}

/// The relative IRI that needs the address of the document, if that is the
/// error.
pub(crate) fn unresolved(error: &DecodeError) -> Option<&str> {
    match error {
        DecodeError::DataLoss(lost) if lost.kind() == LossKind::RelativeIri => {
            Some(lost.text())
        },
        _ => None,
    }
}

/// Why a context that a document has only the address of cannot be used.
#[derive(Debug, thiserror::Error)]
#[error("cannot use the context <{iri}>: {problem}")]
pub struct ContextError {
    /// The address of the context.
    pub iri:     String,
    /// What is wrong. It is in a box because an error of the reader and a path
    /// take much room, on Windows more than elsewhere.
    #[source]
    pub problem: Box<ContextProblem>,
}

/// Clippy allows less than 128 bytes, and sees only the size on its own system.
const _: () = assert!(size_of::<ContextError>() <= 64);

/// What is wrong with a context, or with its local copy.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ContextProblem {
    /// No `.namespaces` file has a line for it.
    #[error(
        "graphfmt does not fetch it; save it as a file, and name that in a \
         .namespaces file, as in: @context {example}"
    )]
    NoCopy {
        /// What can follow `@context` on the line.
        example: String,
    },
    /// The copy could not be opened.
    #[error(transparent)]
    File(FsError),
    /// The copy is not JSON, or could not be read.
    #[error("{}{}: {error}", file.display(), Self::line(.position.as_ref()))]
    Json {
        /// The file.
        file:     PathBuf,
        /// What the reader found.
        error:    DecodeError,
        /// Where in the copy.
        position: Option<DocumentPosition>,
    },
    /// The copy is other JSON.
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
    /// No `.namespaces` file has a line for `iri`.
    pub(super) fn without_copy(iri: &Iri<String>) -> Self {
        let iri = iri.as_str().to_owned();
        let path = iri.split(['?', '#']).next().unwrap_or_default();
        let name = path.trim_end_matches('/').rsplit(['/', ':']).next();
        let name = name.unwrap_or_default();
        let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
        let is_usual =
            |it: char| it.is_ascii_alphanumeric() || "-_.".contains(it);
        let name = if name.is_empty() || !name.chars().all(is_usual) {
            "context"
        } else {
            name
        };
        let example = format!("{iri} contexts/{name}.jsonld");
        let problem = Box::new(ContextProblem::NoCopy { example });
        Self { iri, problem }
    }

    /// The exit code for this failure.
    #[must_use]
    pub const fn exit_code(&self) -> ExitCode {
        match &*self.problem {
            ContextProblem::File(_) => ExitCode::Io,
            ContextProblem::Json { error, .. } => exit_code(error),
            ContextProblem::NoCopy { .. } |
            ContextProblem::NoContext { .. } => ExitCode::Parse,
        }
    }
}
