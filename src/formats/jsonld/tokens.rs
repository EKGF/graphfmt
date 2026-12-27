//! [`Tokens`] — the tokens of a JSON document, with the errors of graphfmt.

use {
    crate::{FormatBudget, FormatError},
    rdf_jsonld_codec::{DecodeError, JsonTokenReader, PlacedToken},
    rdf_structural_model::DocumentPosition,
    tokio::io::AsyncRead,
};

/// Reads the tokens of a JSON document.
pub(super) struct Tokens<R>(JsonTokenReader<R>);

impl<R: AsyncRead + Unpin> Tokens<R> {
    pub(super) fn new(source: R, budget: &FormatBudget) -> Self {
        Self(budget.json_reader(source))
    }

    /// The next token, or `None` after the only value of the document.
    pub(super) async fn next(
        &mut self,
    ) -> Result<Option<PlacedToken>, FormatError> {
        self.decode().await.map_err(|error| {
            FormatError::Read {
                position: self.error_position(),
                error:    error.into(),
            }
        })
    }

    /// The same with the error of the codec.
    pub(super) async fn decode(
        &mut self,
    ) -> Result<Option<PlacedToken>, DecodeError> {
        self.0.next_token().await
    }

    pub(super) const fn error_position(&self) -> Option<DocumentPosition> {
        self.0.error_position()
    }
}
