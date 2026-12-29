//! Whether a document can be read at all.

use {
    super::{CanonicalFormatter, Comments},
    crate::{
        DirectedComments,
        FormatError,
        Syntax,
        formats::{ReadSettings, Reader, Source, n3::N3Formatter},
    },
    tokio::io::AsyncRead,
};

impl CanonicalFormatter {
    /// Read the document in `source`, of `length` bytes, and keep nothing. The
    /// comments that can look different from what they say are added to
    /// `directed`, up to the first error, unless `comments` removes them.
    pub(crate) async fn check(
        &self,
        (source, length): (impl AsyncRead + Unpin + Send, u64),
        syntax: Syntax,
        comments: Comments,
        directed: &mut DirectedComments,
    ) -> Result<(), FormatError> {
        if syntax == Syntax::N3 {
            let budget = &self.budget;
            let keeps_comments = comments != Comments::Remove;
            return N3Formatter::check(source, budget, keeps_comments, directed)
                .await;
        }
        // Only JSON-LD asks it, which has a check of its own.
        let project = crate::ProjectPrefixes::default();
        let settings = ReadSettings {
            length: Some(length),
            budget: &self.budget,
            comments,
            base: None,
            project: &project,
            sorter: &self.sorter,
            scratch: &self.scratch,
            needs_keyword: false,
        };
        let mut source = Source::open(source, syntax, settings).await?;
        loop {
            let item = source.next().await;
            for (_, comment) in source.take_comments() {
                let (text, position) = (comment.text(), comment.position());
                directed.add(DirectedComments::of(text, position));
            }
            if item?.is_none() {
                return Ok(());
            }
        }
    }
}
