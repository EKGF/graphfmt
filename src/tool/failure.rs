//! [`Failure`] — why one input was not formatted.

use {
    super::{ExitCode, column::Place},
    crate::{FormatError, ProjectError, Syntax},
    async_fs_io::{AsyncFile, FsError},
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
        "the name of the output does not tell the syntax; pass --to turtle or \
         --to rdf-xml"
    )]
    UnknownOutput,
    #[error(
        "graphfmt can read {0}, but not write it; name a file of another \
         format with --output, or the format with --to"
    )]
    ReadOnly(Syntax),
    #[error(
        "--base is the address of a web page; relative IRIs in {0} stay as \
         they are"
    )]
    UnusedBase(Syntax),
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
    /// A failure to format `source`, with its place.
    pub(super) async fn locate(
        error: FormatError,
        source: &mut AsyncFile,
    ) -> Result<Self, FsError> {
        let place = match error.position() {
            Some(position) => Some(Place::locate(source, position).await?),
            None => None,
        };
        Ok(Self::Format { error, place })
    }

    pub(super) const fn exit_code(&self) -> ExitCode {
        match self {
            Self::Format { error, .. } => error.exit_code(),
            Self::Project(error) => error.exit_code(),
            Self::UnknownSyntax |
            Self::UnknownOutput |
            Self::ReadOnly(_) |
            Self::UnusedBase(_) => ExitCode::Usage,
            Self::File(_) |
            Self::Stream(_) |
            Self::NotAFile |
            Self::NotAFolder |
            Self::MadeMeanwhile |
            Self::ChangedMeanwhile => ExitCode::Io,
        }
    }

    /// Why the address of a page is needed for `iri`, which is empty for the
    /// page itself.
    fn needs_address(iri: &str) -> String {
        if iri.is_empty() {
            "the page says something about itself here (a `vocab` does so \
             too), and its address on the web is not known"
                .to_owned()
        } else {
            format!(
                "\"{iri}\" is only a part of an address, and the address of \
                 the page on the web is not known"
            )
        }
    }

    /// The line for standard error: file, line and column, message.
    pub(super) fn report(&self, name: &Path) -> String {
        let name = name.display();
        match self {
            Self::Format {
                place: Some(place),
                error: FormatError::Omissions { .. },
            } => {
                format!(
                    "{name}:{place}: error: {self}; --remove-comments formats \
                     it without them, and without comments\n"
                )
            },
            Self::Format {
                place: Some(place),
                error: FormatError::Read { error, .. },
            } if let Some(iri) = error.unresolved() => {
                format!(
                    "{name}:{place}: error: {}; if you know it, add --base, \
                     as in --base https://example.com/page\n",
                    Self::needs_address(iri)
                )
            },
            Self::Format { place: Some(place), .. } => {
                format!("{name}:{place}: error: {self}\n")
            },
            _ => format!("{name}: error: {self}\n"),
        }
    }
}
