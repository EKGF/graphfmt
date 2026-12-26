//! Whether a document can be read at all.

use {
    super::{CanonicalFormatter, Comments, source::Source},
    crate::{FormatBudget, FormatError, Syntax},
    tokio::io::AsyncRead,
};

impl CanonicalFormatter {
    /// Read the document in `source`, of `length` bytes, and keep nothing.
    pub(crate) async fn check(
        source: impl AsyncRead + Unpin + Send,
        length: u64,
        syntax: Syntax,
        budget: &FormatBudget,
    ) -> Result<(), FormatError> {
        let comments = Comments::Remove;
        let mut source =
            Source::new(source, syntax, Some(length), budget, comments);
        while source.next().await?.is_some() {}
        Ok(())
    }
}
