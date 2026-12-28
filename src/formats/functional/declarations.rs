//! [`Declarations`] — the prefixes of a document.

use {
    super::entry::Item,
    crate::FormatError,
    iri_rfc3987::Iri,
    owl_canonical_form::PartComments,
    owl_functional_codec::Comment,
};

/// The declarations of prefixes, and the comments at the top. The names and
/// their number are limited by the reader.
pub(super) struct Declarations {
    // bounded: by the number of prefixes that the reader allows.
    prefixes:         Vec<Declaration>,
    /// Above everything.
    // bounded: by the limit of the reader, and `limit` more bytes.
    pub(super) start: Vec<Comment>,
    bytes:            usize,
    limit:            usize,
}

struct Declaration {
    name:      String,
    namespace: Iri<String>,
    comments:  PartComments,
}

impl Declarations {
    /// Every document has these, and OWL 2 forbids to declare them. Many
    /// programs do so anyway. The reader allows only their own namespaces.
    const STANDARD: [&str; 4] = ["owl", "rdf", "rdfs", "xsd"];

    /// With at most `limit` bytes of comments on prefixes.
    pub(super) const fn new(limit: usize) -> Self {
        Self {
            prefixes: Vec::new(),
            start: Vec::new(),
            bytes: 0,
            limit,
        }
    }

    pub(super) fn add(
        &mut self,
        name: String,
        namespace: Iri<String>,
        comments: PartComments,
    ) -> Result<(), FormatError> {
        let all = comments.above.iter().chain(&comments.beside);
        self.bytes += all.map(Comment::bytes).sum::<usize>();
        if self.bytes > self.limit {
            return Err(FormatError::PrefixComments { limit: self.limit });
        }
        if Self::STANDARD.contains(&name.as_str()) {
            // The declaration goes, but what a person wrote stays.
            self.start.extend(comments.above);
            self.start.extend(comments.beside);
        } else {
            self.prefixes
                .push(Declaration { name, namespace, comments });
        }
        Ok(())
    }

    /// The declarations by their names, without the comments at the top.
    pub(super) fn sorted(self) -> impl Iterator<Item = (Item, PartComments)> {
        let mut prefixes = self.prefixes;
        prefixes.sort_unstable_by(|left, right| left.name.cmp(&right.name));
        prefixes.into_iter().map(|it| {
            let Declaration { name, namespace, comments } = it;
            (Item::Prefix { name, namespace }, comments)
        })
    }
}
