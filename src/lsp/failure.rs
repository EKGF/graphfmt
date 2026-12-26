//! [`Failure`] — why a request got no answer.

use {
    super::{document::Unfollowed, settings::SettingsError},
    crate::{FormatError, ProjectError, Syntax},
    async_fs_io::FsError,
    async_lsp::{ErrorCode, ResponseError},
    std::fmt,
};

/// Why a request got no answer. None of them changes the text.
#[derive(Debug, thiserror::Error)]
pub(super) enum Failure {
    #[error("the document changed while it was being formatted")]
    Outdated,
    #[error("the document is not open")]
    NotOpen,
    #[error("too many requests are waiting")]
    Busy,
    #[error("formatting stopped because of a fault; please report this")]
    Stopped,
    #[error(
        "the setting 'layout' is 'fibo', which is only for RDF/XML; this is \
         {0}"
    )]
    OnlyRdfXml(Syntax),
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Unfollowed(#[from] Unfollowed),
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    File(#[from] FsError),
    #[error("{place}{error}{}", Self::advice(.error))]
    Format { place: Place, error: FormatError },
}

/// A line and a column in characters, from one, as the command prints them.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place(Option<(u64, usize)>);

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some((line, column)) => {
                write!(f, "line {line}, column {column}: ")
            },
            None => Ok(()),
        }
    }
}

impl Failure {
    /// The failure to format `text`.
    pub(super) fn format(error: FormatError, text: &str) -> Self {
        let place = error.position().map(|position| {
            let offset = usize::try_from(position.byte_offset());
            let offset = offset.unwrap_or(usize::MAX);
            let before = &text[..text.floor_char_boundary(offset)];
            let line = before.rfind('\n').map_or(0, |end| end + 1);
            let column = before[line..].chars().count() + 1;
            (position.line().get(), column)
        });
        Self::Format { place: Place(place), error }
    }

    const fn advice(error: &FormatError) -> &'static str {
        match error {
            FormatError::Omissions { .. } => {
                "; with the setting 'comments': 'remove' it is formatted \
                 without them, and without comments"
            },
            _ => "",
        }
    }

    /// Whether a person has to know. The others are part of typing on.
    pub(super) const fn is_for_a_person(&self) -> bool {
        !matches!(self, Self::Outdated | Self::NotOpen)
    }

    pub(super) fn response(&self) -> ResponseError {
        let code = match self {
            Self::Outdated => ErrorCode::CONTENT_MODIFIED,
            Self::NotOpen => ErrorCode::INVALID_PARAMS,
            Self::Stopped => ErrorCode::INTERNAL_ERROR,
            _ => ErrorCode::REQUEST_FAILED,
        };
        ResponseError::new(code, self)
    }
}
