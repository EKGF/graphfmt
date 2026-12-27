//! Whether a document can be read at all.

use {
    super::{CanonicalFormatter, Comments},
    crate::{
        FormatError,
        Syntax,
        formats::{ReadSettings, Reader, Source, n3::N3Formatter},
    },
    tokio::io::AsyncRead,
};

impl CanonicalFormatter {
    /// Read the document in `source`, of `length` bytes, and keep nothing.
    pub(crate) async fn check(
        &self,
        source: impl AsyncRead + Unpin + Send,
        length: u64,
        syntax: Syntax,
    ) -> Result<(), FormatError> {
        if syntax == Syntax::N3 {
            return N3Formatter::check(source, &self.budget).await;
        }
        // Only JSON-LD asks it, which has a check of its own.
        let project = crate::ProjectPrefixes::default();
        let settings = ReadSettings {
            length:        Some(length),
            budget:        &self.budget,
            comments:      Comments::Remove,
            base:          None,
            project:       &project,
            sorter:        &self.sorter,
            scratch:       &self.scratch,
            needs_keyword: false,
        };
        let mut source = Source::open(source, syntax, settings).await?;
        while source.next().await?.is_some() {}
        Ok(())
    }
}
