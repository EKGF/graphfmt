//! [`Digest`] — whether a document has what was to be written.

use {
    super::entry::Item,
    crate::FormatError,
    blake3::{Hash, Hasher},
    owl_canonical_form::{OntologyPart, OrderingLimits},
    owl_structural_model::{Comment, EventComments},
};

/// Sums up a document: its prefixes, what each axiom says, and its comments,
/// in their order. An axiom counts with sorted operands, because their order
/// in a set means nothing. Empty lines and line breaks do not count.
pub(in crate::formats) struct Digest {
    hasher:   Hasher,
    limits:   OrderingLimits,
    comments: u64,
}

impl Digest {
    pub(in crate::formats) fn new(limits: OrderingLimits) -> Self {
        Self { hasher: Hasher::new(), limits, comments: 0 }
    }

    /// Add an entry with the comments above and beside it.
    pub(in crate::formats) fn add(
        &mut self,
        item: &Item,
        comments: EventComments<'_>,
    ) -> Result<(), FormatError> {
        for comment in comments.on_own_lines() {
            self.comment(comment);
        }
        match item {
            Item::Prefix { name, namespace } => {
                self.text(b'p', name.as_bytes());
                self.text(b'n', namespace.as_str().as_bytes());
            },
            Item::Part(part) => self.part(part)?,
            Item::End => self.text(b'e', &[]),
        }
        if let Some(comment) = comments.at_line_end() {
            self.comment(comment);
        }
        Ok(())
    }

    /// Add a comment that belongs to no entry.
    pub(in crate::formats) fn comment(&mut self, comment: &Comment) {
        self.comments += 1;
        self.text(b'c', comment.text().as_bytes());
    }

    /// The comments that were added.
    pub(in crate::formats) const fn comments(&self) -> u64 { self.comments }

    pub(in crate::formats) fn finish(&self) -> Hash { self.hasher.finalize() }

    fn part(&mut self, part: &OntologyPart) -> Result<(), FormatError> {
        let content = part.content(self.limits)?;
        self.text(b'a', &content);
        Ok(())
    }

    fn text(&mut self, tag: u8, text: &[u8]) {
        self.hasher
            .update(&[tag])
            .update(&(text.len() as u64).to_le_bytes())
            .update(text);
    }
}
