//! [`Printer`] — writes the entries in their new order.

use {
    super::{
        declarations::Declarations,
        digest::Digest,
        entry::Item,
        syntax::OntologyWriter,
    },
    crate::FormatError,
    owl_canonical_form::{
        OrderedOntology,
        OrderedPart,
        OrderingLimits,
        PartComments,
    },
    owl_structural_model::Comment,
};

/// Writes a document, and sums up what it writes.
pub(in crate::formats) struct Printer<W> {
    writer: W,
    digest: Digest,
    /// The axioms, imports and annotations that were written.
    parts:  u64,
}

/// What was written.
pub(in crate::formats) struct Printed {
    pub(in crate::formats) digest: Digest,
    pub(in crate::formats) parts:  u64,
}

impl<W: OntologyWriter> Printer<W> {
    pub(in crate::formats) fn new(writer: W, limits: OrderingLimits) -> Self {
        Self { writer, digest: Digest::new(limits), parts: 0 }
    }

    /// Write the whole document, with the header before the prefixes if
    /// `has_header_first`. `above_end` stands before the end of the ontology,
    /// and `below` after it.
    pub(in crate::formats) async fn print(
        mut self,
        mut declarations: Declarations,
        ontology: &mut OrderedOntology,
        (above_end, below): (PartComments, &[Comment]),
        has_header_first: bool,
    ) -> Result<Printed, FormatError> {
        let start = std::mem::take(&mut declarations.start);
        self.loose(&start).await?;
        if has_header_first && let Some(header) = ontology.next_part().await? {
            self.part(header).await?;
        }
        for (item, comments) in declarations.sorted() {
            self.write(item, &comments).await?;
        }
        while let Some(part) = ontology.next_part().await? {
            if part.starts_group() {
                self.writer.write_empty_line().await?;
            }
            self.part(part).await?;
        }
        self.write(Item::End, &above_end).await?;
        self.loose(below).await?;
        Ok(Printed { digest: self.digest, parts: self.parts })
    }

    async fn part(&mut self, part: OrderedPart) -> Result<(), FormatError> {
        let (part, comments) = part.into_parts();
        self.write(Item::Part(part), &comments).await?;
        self.parts += 1;
        Ok(())
    }

    async fn write(
        &mut self,
        item: Item,
        comments: &PartComments,
    ) -> Result<(), FormatError> {
        let comments = comments.as_event_comments();
        self.digest.add(&item, comments)?;
        self.writer.write(item, comments).await
    }

    async fn loose(&mut self, comments: &[Comment]) -> Result<(), FormatError> {
        for comment in comments {
            self.digest.comment(comment);
        }
        self.writer.write_comments(comments).await
    }
}
