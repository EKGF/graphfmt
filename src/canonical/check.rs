//! Whether a document can be read at all.

use {
    super::{CanonicalFormatter, Comments},
    crate::{
        FormatBudget,
        FormatError,
        Syntax,
        formats::{ReadSettings, Reader, Source},
    },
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
        let settings = ReadSettings {
            length: Some(length),
            budget,
            comments: Comments::Remove,
            base: None,
        };
        let mut source = Source::open(source, syntax, settings)?;
        while source.next().await?.is_some() {}
        Ok(())
    }
}
