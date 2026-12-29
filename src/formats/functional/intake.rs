//! [`Intake`] — reads the entries of a document with their comments.

use {
    super::{
        entry::{Entry, Item},
        error::unreadable,
    },
    crate::{FormatBudget, FormatError},
    owl_canonical_form::PartComments,
    owl_functional_codec::{
        Comment,
        CommentPlace,
        Event,
        EventNumber,
        FunctionalReader,
    },
    rdf_structural_model::DocumentPosition,
    tokio::io::AsyncRead,
};

/// Reads a document one entry at a time. A comment at the end of a line comes
/// after its axiom, so one more entry is always read ahead.
pub(super) struct Intake<R> {
    reader:  FunctionalReader<R>,
    ahead:   Option<(Event, DocumentPosition)>,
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

impl<R: AsyncRead + Unpin + Send> Intake<R> {
    pub(super) fn new(
        source: R,
        budget: &FormatBudget,
        keeps_comments: bool,
    ) -> Self {
        let reader = budget.functional_reader(source);
        let limit = budget.comment_bytes();
        let reader = if keeps_comments {
            reader.with_comments(limit)
        } else {
            reader
        };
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
                limit: limit.get(),
            },
        }
    }

    /// The next entry, with all its comments.
    pub(super) async fn next(&mut self) -> Result<Option<Entry>, FormatError> {
        if !self.has_any {
            self.has_any = true;
            self.ahead = self.read().await?;
        }
        let Some((event, position)) = self.ahead.take() else {
            return Ok(None);
        };
        self.ahead = self.read().await?;
        let comments = self.comments_of(EventNumber::new(self.count));
        self.count += 1;
        Ok(Some(Entry {
            item: Item::from(event),
            comments,
            position,
        }))
    }

    /// The comments at the top. They are all there with the first entry.
    pub(super) fn take_start(&mut self) -> Vec<Comment> {
        std::mem::take(&mut self.around.start)
    }

    /// The comments below the ontology, after the last entry.
    pub(super) fn take_end(&mut self) -> Vec<Comment> {
        std::mem::take(&mut self.around.end)
    }

    /// All comments that were read and that no entry had yet, also those before
    /// an error.
    #[cfg(feature = "lsp")]
    pub(super) fn take_rest(&mut self) -> Vec<Comment> {
        // bounded: as the parts.
        let mut rest = self.take_start();
        rest.append(&mut self.around.end);
        let waiting = std::mem::take(&mut self.waiting);
        let unread = self.reader.take_comments();
        rest.extend(waiting.into_iter().chain(unread).map(|(_, it)| it));
        rest
    }

    /// The comments that were read, kept or not.
    pub(super) const fn comments(&self) -> u64 {
        self.reader.comments().count()
    }

    async fn read(
        &mut self,
    ) -> Result<Option<(Event, DocumentPosition)>, FormatError> {
        let event = match self.reader.next_event().await {
            Ok(event) => event,
            Err(error) => {
                return Err(unreadable(error, self.reader.error_position()));
            },
        };
        for (place, comment) in self.reader.take_comments() {
            match place {
                CommentPlace::Start | CommentPlace::End => {
                    self.around.add(place, comment)?;
                },
                _ => self.waiting.push((place, comment)),
            }
        }
        let position = self.reader.event_position();
        Ok(event.map(|it| (it, position.unwrap_or(DocumentPosition::START))))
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
