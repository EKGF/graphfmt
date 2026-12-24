//! [`LooseComments`] — comments that belong to no statement.

use {
    crate::FormatError,
    futures_util::TryStreamExt,
    rdf_canonical_form::Comment,
    rdf_structural_model::DocumentPosition,
    sort_governor::{SortOutput, SortSession, SortSpec, SorterHandle},
    std::num::NonZeroU64,
};

/// The text, where it starts and its line, and whether an empty line follows.
type Row = (String, u64, u64, bool);

/// The comments at the top or at the end of a document, in the order of the
/// source. They are kept on disk when there are many.
pub(super) struct LooseComments {
    sorter: SorterHandle,
    rows:   Option<SortSession<u64, Row>>,
    count:  u64,
}

impl LooseComments {
    /// What a row takes beside its text.
    const OVERHEAD: usize = 64;

    pub(super) const fn new(sorter: SorterHandle) -> Self {
        Self { sorter, rows: None, count: 0 }
    }

    /// Take the comments, so that none is left.
    pub(super) fn take(&mut self) -> Self {
        let empty = Self::new(self.sorter.clone());
        std::mem::replace(self, empty)
    }

    pub(super) const fn count(&self) -> u64 { self.count }

    pub(super) async fn add(
        &mut self,
        comment: &Comment,
    ) -> Result<(), FormatError> {
        // Most documents have none.
        if self.rows.is_none() {
            let spec = SortSpec::new(0, 0).labelled("comments");
            let batch = self.sorter.submit(spec).await?;
            self.rows = Some(batch.into_session(false));
        }
        let position = comment.position();
        let text = comment.text().to_owned();
        let bytes = text.len() + Self::OVERHEAD;
        let (offset, line) = (position.byte_offset(), position.line().get());
        let row = (text, offset, line, comment.is_detached());
        if let Some(rows) = &mut self.rows {
            rows.push_with_size(offset, row, bytes).await?;
        }
        self.count += 1;
        Ok(())
    }

    /// The comments in order, if there are any.
    pub(super) async fn sorted(
        self,
    ) -> Result<Option<SortedComments>, FormatError> {
        Ok(match self.rows {
            Some(mut rows) => Some(SortedComments(rows.finish().await?)),
            None => None,
        })
    }
}

/// [`LooseComments`] in the order of the source.
pub(super) struct SortedComments(SortOutput<Row>);

impl SortedComments {
    pub(super) async fn next(
        &mut self,
    ) -> Result<Option<Comment>, FormatError> {
        let Some(row) = self.0.try_next().await? else {
            return Ok(None);
        };
        let (text, offset, line, is_detached) = row;
        let line = NonZeroU64::new(line).unwrap_or(NonZeroU64::MIN);
        let position = DocumentPosition::new(offset, line);
        Ok(Some(Comment::new(text, position, is_detached)))
    }

    /// Remove the files of the sort.
    pub(super) async fn close(mut self) -> Result<(), FormatError> {
        Ok(self.0.close().await?)
    }
}
