//! [`Intake`] — reads the entries of a document with their comments.

use {
    super::{
        entry::{Entry, Item},
        syntax::OntologyReader,
    },
    crate::{FormatBudget, FormatError},
    owl_canonical_form::PartComments,
    owl_structural_model::{Comment, CommentPlace, EventNumber},
    rdf_structural_model::DocumentPosition,
};

/// Reads a document one entry at a time. A comment at the end of a line comes
/// after its axiom, so one more entry is always read ahead.
pub(in crate::formats) struct Intake<R> {
    reader:  R,
    ahead:   Option<(Item, DocumentPosition)>,
    has_any: bool,
    /// The entries that were returned.
    count:   u64,
    // bounded: `comment_bytes` for each of two entries.
    waiting: Vec<(CommentPlace, Comment)>,
    around:  Around,
}

/// The comments before and after everything else.
struct Around {
    // bounded: `limit` bytes, together with `end`.
    start: Vec<Comment>,
    // bounded: see `start`.
    end:   Vec<Comment>,
    bytes: usize,
    limit: usize,
}

impl<R: OntologyReader> Intake<R> {
    pub(in crate::formats) fn new(reader: R, budget: &FormatBudget) -> Self {
        Self {
            reader,
            ahead: None,
            has_any: false,
            count: 0,
            waiting: Vec::new(),
            around: Around {
                start: Vec::new(),
                end:   Vec::new(),
                bytes: 0,
                limit: budget.comment_bytes().get(),
            },
        }
    }

    /// The next entry, with all its comments.
    pub(in crate::formats) async fn next(
        &mut self,
    ) -> Result<Option<Entry>, FormatError> {
        if !self.has_any {
            self.has_any = true;
            self.ahead = self.read().await?;
        }
        let Some((item, position)) = self.ahead.take() else {
            return Ok(None);
        };
        self.ahead = self.read().await?;
        let comments = self.comments_of(EventNumber::new(self.count));
        self.count += 1;
        Ok(Some(Entry { item, comments, position }))
    }

    /// The comments at the top. They are all there with the first entry.
    pub(in crate::formats) fn take_start(&mut self) -> Vec<Comment> {
        std::mem::take(&mut self.around.start)
    }

    /// The comments below the ontology, after the last entry.
    pub(in crate::formats) fn take_end(&mut self) -> Vec<Comment> {
        std::mem::take(&mut self.around.end)
    }

    /// All comments that were read and that no entry had yet, also those before
    /// an error.
    #[cfg(feature = "lsp")]
    pub(in crate::formats) fn take_rest(&mut self) -> Vec<Comment> {
        // bounded: as the parts.
        let mut rest = self.take_start();
        rest.append(&mut self.around.end);
        let waiting = std::mem::take(&mut self.waiting);
        let unread = self.reader.take_comments();
        rest.extend(waiting.into_iter().chain(unread).map(|(_, it)| it));
        rest
    }

    /// The comments that were read, kept or not.
    pub(in crate::formats) fn comments(&self) -> u64 { self.reader.comments() }

    /// The reader, for what it knows about the document as a whole.
    pub(in crate::formats) const fn reader(&self) -> &R { &self.reader }

    async fn read(
        &mut self,
    ) -> Result<Option<(Item, DocumentPosition)>, FormatError> {
        let item = self.reader.next().await?;
        for (place, comment) in self.reader.take_comments() {
            match place {
                CommentPlace::Start | CommentPlace::End => {
                    self.around.add(place, comment)?;
                },
                _ => self.waiting.push((place, comment)),
            }
        }
        Ok(item)
    }

    fn comments_of(&mut self, number: EventNumber) -> PartComments {
        let mut comments = PartComments::default();
        for (place, comment) in std::mem::take(&mut self.waiting) {
            match place {
                // The operands may change places, so a comment between them
                // has no place there.
                CommentPlace::Above(at) | CommentPlace::Within(at)
                    if at == number =>
                {
                    comments.above.push(comment);
                },
                CommentPlace::Beside(at) if at == number => {
                    comments.beside.push(comment);
                },
                _ => self.waiting.push((place, comment)),
            }
        }
        comments
    }
}

impl Around {
    fn add(
        &mut self,
        place: CommentPlace,
        comment: Comment,
    ) -> Result<(), FormatError> {
        self.bytes += comment.bytes();
        if self.bytes > self.limit {
            return Err(FormatError::DocumentComments { limit: self.limit });
        }
        if place == CommentPlace::End {
            self.end.push(comment);
        } else {
            self.start.push(comment);
        }
        Ok(())
    }
}
