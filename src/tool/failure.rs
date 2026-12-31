//! [`Failure`] — why one input was not formatted.

use {
    super::{ExitCode, column::Place},
    crate::{
        FormatError,
        ProjectError,
        SourceError,
        Syntax,
        relative_iris::ChoiceAdvice,
    },
    async_fs_io::{AsyncFile, FsError},
    std::{io, path::Path},
};

/// What to do about a document that needs its address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BaseAdvice {
    /// Use the option `--base`.
    Option,
    /// Add a base to the document, which is in this syntax.
    InFile(Syntax),
    /// Nothing: the layout of `--fibo` has its own rules.
    None,
}

/// Why one input was not formatted.
#[derive(Debug, thiserror::Error)]
pub(super) enum Failure {
    #[error("{error}")]
    Format {
        #[source]
        error:  FormatError,
        place:  Option<Place>,
        advice: BaseAdvice,
    },
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(
        "the file name does not tell the syntax; pass --syntax, such as \
         --syntax turtle"
    )]
    UnknownSyntax,
    #[error(
        "the name of the output does not tell the syntax; pass --to, such as \
         --to turtle"
    )]
    UnknownOutput,
    #[error(
        "graphfmt can read {0}, but not write it; name a file of another \
         format with --output, or the format with --to"
    )]
    ReadOnly(Syntax),
    #[error("another program made this file in the meantime")]
    MadeMeanwhile,
    #[error(transparent)]
    File(#[from] FsError),
    #[error(transparent)]
    Stream(#[from] io::Error),
    #[error("not a regular file")]
    NotAFile,
    #[error("not a folder")]
    NotAFolder,
    #[error("changed by another program while it was being formatted")]
    ChangedMeanwhile,
}

impl Failure {
    /// A failure to format `source`, which is in `syntax`, with its place.
    pub(super) async fn locate(
        error: FormatError,
        (source, syntax): (&mut AsyncFile, Syntax),
        advice: BaseAdvice,
    ) -> Result<Self, FsError> {
        let place = match error.position() {
            Some(position) => {
                Some(Place::locate(source, syntax, position).await?)
            },
            None => None,
        };
        Ok(Self::Format { error, place, advice })
    }

    pub(super) fn exit_code(&self) -> ExitCode {
        match self {
            Self::Format { error, .. } => error.exit_code(),
            Self::Project(error) => error.exit_code(),
            Self::UnknownSyntax | Self::UnknownOutput | Self::ReadOnly(_) => {
                ExitCode::Usage
            },
            Self::File(_) |
            Self::Stream(_) |
            Self::NotAFile |
            Self::NotAFolder |
            Self::MadeMeanwhile |
            Self::ChangedMeanwhile => ExitCode::Io,
        }
    }

    /// Why the address is needed for `iri`, and how to give it.
    fn needs_address(error: &SourceError, iri: &str) -> String {
        let (reason, kind) = match error {
            SourceError::Rdfa(_) if iri.is_empty() => {
                (
                    "the page says something about itself here (a `vocab` \
                     does so too), and its address on the web is not known; \
                     if you know it"
                        .to_owned(),
                    "page",
                )
            },
            SourceError::JsonLd(_) => {
                (
                    format!(
                        "\"{iri}\" is only a part of an address, and the \
                         address of the file is not known; if you know it"
                    ),
                    "file",
                )
            },
            SourceError::Rdfa(_) => {
                (
                    format!(
                        "\"{iri}\" is only a part of an address, and the \
                         address of the page on the web is not known; if you \
                         know it"
                    ),
                    "page",
                )
            },
            _ => {
                (
                    format!("{error}; if you know the address of the file"),
                    "file",
                )
            },
        };
        format!("{reason}, add --base, as in --base https://example.com/{kind}")
    }

    /// The line for standard error: file, line and column, message.
    pub(super) fn report(&self, name: &Path) -> String {
        let name = name.display();
        match self {
            Self::Format {
                place: Some(place),
                error: FormatError::Omissions { .. },
                ..
            } => {
                format!(
                    "{name}:{place}: error: {self}; --remove-comments formats \
                     it without them, and without comments\n"
                )
            },
            Self::Format {
                place: Some(place),
                error: FormatError::Read { error, .. },
                advice: BaseAdvice::Option,
            } if let Some(iri) = error.unresolved() => {
                let advice = Self::needs_address(error, iri);
                format!("{name}:{place}: error: {advice}\n")
            },
            Self::Format {
                place: Some(place),
                error,
                advice: BaseAdvice::InFile(syntax),
            } => {
                let advice = error
                    .base_advice(*syntax)
                    .or_else(|| {
                        let advice = error.choice_advice(ChoiceAdvice::COMMAND);
                        advice.map(str::to_owned)
                    })
                    .unwrap_or_default();
                format!("{name}:{place}: error: {self}{advice}\n")
            },
            Self::Format { place: Some(place), error, .. } => {
                let advice = error.choice_advice(ChoiceAdvice::COMMAND);
                let advice = advice.unwrap_or_default();
                format!("{name}:{place}: error: {self}{advice}\n")
            },
            _ => format!("{name}: error: {self}\n"),
        }
    }
}
