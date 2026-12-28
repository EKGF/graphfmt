//! [`Printer`] — writes the entries in their new order.

use {
    super::{declarations::Declarations, digest::Digest, entry::Item},
    crate::{FormatBudget, FormatError},
    owl_canonical_form::{OrderedOntology, OrderingLimits, PartComments},
    owl_functional_codec::{Comment, Event, FunctionalWriter},
    std::num::NonZeroUsize,
    tokio::io::AsyncWrite,
};

/// Writes a document, and sums up what it writes.
pub(super) struct Printer<W> {
    writer: FunctionalWriter<W>,
    digest: Digest,
    /// The axioms, imports and annotations that were written.
    parts:  u64,
}

/// What was written.
pub(super) struct Printed {
    pub(super) digest: Digest,
    pub(super) parts:  u64,
}

impl<W: AsyncWrite + Unpin + Send> Printer<W> {
    /// The most characters of a line, if its axiom can be opened.
    const LINE_WIDTH: NonZeroUsize = NonZeroUsize::new(120).unwrap();

    pub(super) fn new(
        sink: W,
        budget: &FormatBudget,
        limits: OrderingLimits,
    ) -> Self {
        let writer = budget
            .functional_writer(sink)
            .with_line_width(Self::LINE_WIDTH);
        Self { writer, digest: Digest::new(limits), parts: 0 }
    }

    /// Write the whole document. `above_end` stands before the closing
    /// parenthesis, and `below` after it.
    pub(super) async fn print(
        mut self,
        mut declarations: Declarations,
        ontology: &mut OrderedOntology,
        above_end: PartComments,
        below: &[Comment],
    ) -> Result<Printed, FormatError> {
        let start = std::mem::take(&mut declarations.start);
        self.loose(&start).await?;
        for (item, comments) in declarations.sorted() {
            self.write(item, &comments).await?;
        }
        while let Some(part) = ontology.next_part().await? {
            if part.starts_group() {
                self.writer.write_empty_line().await?;
            }
            let (part, comments) = part.into_parts();
            self.write(Item::Part(part), &comments).await?;
            self.parts += 1;
        }
        self.write(Item::End, &above_end).await?;
        self.loose(below).await?;
        Ok(Printed { digest: self.digest, parts: self.parts })
    }

    async fn write(
        &mut self,
        item: Item,
        comments: &PartComments,
    ) -> Result<(), FormatError> {
        let comments = comments.as_event_comments();
        self.digest.add(&item, comments)?;
        let event = Event::from(item);
        self.writer.write_commented(&event, comments).await?;
        Ok(())
    }

    async fn loose(&mut self, comments: &[Comment]) -> Result<(), FormatError> {
        for comment in comments {
            self.digest.comment(comment);
        }
        self.writer.write_comments(comments).await?;
        Ok(())
    }
}
