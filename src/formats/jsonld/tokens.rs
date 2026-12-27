//! [`Tokens`] — the tokens of a JSON document, with the errors of graphfmt.

use {
    crate::{FormatBudget, FormatError},
    rdf_jsonld_codec::{JsonTokenReader, PlacedToken},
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
        self.0.next_token().await.map_err(|error| {
            FormatError::Read {
                position: self.0.error_position(),
                error:    error.into(),
            }
        })
    }
}
