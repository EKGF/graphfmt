//! [`Failure`] — why a request got no answer.

use {
    super::{document::Unfollowed, settings::SettingsError},
    crate::{
        DocumentBaseError,
        FormatError,
        ProjectError,
        Syntax,
        relative_iris::ChoiceAdvice,
    },
    async_fs_io::FsError,
    async_lsp::{ErrorCode, ResponseError},
    serde::Serialize,
    std::fmt,
};

/// Why a request got no answer. None of them changes the text.
#[derive(Debug, thiserror::Error)]
pub(super) enum Failure {
    #[error("the document changed while it was being formatted")]
    Outdated,
    #[error("the document is not open")]
    NotOpen,
    #[error(
        "graphfmt does not know the format of this document; save it with an \
         extension that tells, such as .ttl"
    )]
    UnknownSyntax,
    #[error("graphfmt formats {0}, but does not convert it")]
    OnlyFormatted(Syntax),
    #[error("graphfmt cannot convert to a format with the name '{0}'")]
    NoTarget(String),
    #[error("the document is longer than 64 MiB; use the command")]
    LongText,
    #[error(transparent)]
    Base(#[from] DocumentBaseError),
    #[error(
        "the first line names the encoding {0}, and graphfmt writes UTF-8; if \
         your editor saves the file in {0}, characters such as é break. Run \
         the command graphfmt on the file once, which makes it UTF-8"
    )]
    Encoding(Box<str>),
    #[error(
        "the file is in UTF-16, and graphfmt names UTF-8 in the first line; \
         other programs cannot read a file with both. Save it as UTF-8, and \
         format it again"
    )]
    Utf16,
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
    #[error("{place}{error}{}", Self::advice(.error, *.syntax))]
    Format { place: Place, error: FormatError, syntax: Syntax },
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

/// What an editor can do about a failure.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct Hint {
    /// Ask a person for the address of the document, and send it as `base`.
    needs_base: bool,
}

impl Hint {
    const NEEDS_BASE: Self = Self { needs_base: true };
}

impl Failure {
    /// The failure to format `text`, which is in `syntax`.
    pub(super) fn format(
        error: FormatError,
        text: &str,
        syntax: Syntax,
    ) -> Self {
        let place = error.position().map(|position| {
            let offset = usize::try_from(position.byte_offset());
            let offset = offset.unwrap_or(usize::MAX);
            let before = &text[..text.floor_char_boundary(offset)];
            let line = before.rfind('\n').map_or(0, |end| end + 1);
            let column = before[line..].chars().count() + 1;
            (position.line().get(), column)
        });
        Self::Format { place: Place(place), error, syntax }
    }

    fn advice(error: &FormatError, syntax: Syntax) -> String {
        match error {
            FormatError::Omissions { .. } => {
                "; with the setting 'comments': 'remove' it is formatted \
                 without them, and without comments"
                    .to_owned()
            },
            _ => Self::advice_while_typing(error, syntax),
        }
    }

    /// What to do about an error in a document that nobody formats yet.
    pub(super) fn advice_while_typing(
        error: &FormatError,
        syntax: Syntax,
    ) -> String {
        error
            .base_advice(syntax)
            .or_else(|| {
                let advice = error.choice_advice(ChoiceAdvice::EDITOR);
                advice.map(str::to_owned)
            })
            .unwrap_or_default()
    }

    /// Whether the address of the document would help.
    fn is_unresolved(error: &FormatError) -> bool {
        matches!(error, FormatError::Read { error, .. }
            if error.unresolved().is_some())
    }

    /// Whether a person has to know. The others are part of typing on.
    pub(super) const fn is_for_a_person(&self) -> bool {
        !matches!(self, Self::Outdated | Self::NotOpen)
    }

    pub(super) fn response(&self) -> ResponseError {
        let code = match self {
            Self::Outdated => ErrorCode::CONTENT_MODIFIED,
            Self::NotOpen | Self::NoTarget(_) | Self::Base(_) => {
                ErrorCode::INVALID_PARAMS
            },
            Self::Stopped => ErrorCode::INTERNAL_ERROR,
            _ => ErrorCode::REQUEST_FAILED,
        };
        let mut response = ResponseError::new(code, self);
        if let Self::Format { error, .. } = self &&
            Self::is_unresolved(error)
        {
            response.data = serde_json::to_value(Hint::NEEDS_BASE).ok();
        }
        response
    }
}
