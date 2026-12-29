//! [`Declarations`] — the prefixes of a document.

use {
    super::entry::Item,
    crate::FormatError,
    iri_namespace::{
        PrefixBinding,
        PrefixLabel,
        PrefixResolution,
        StandardPrefix,
    },
    iri_rfc3987::Iri,
    owl_canonical_form::PartComments,
    owl_functional_codec::Comment,
    std::collections::BTreeMap,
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
        // Every document has these, and OWL 2 forbids to declare them. Many
        // programs do so anyway. The reader allows only their own namespaces.
        if StandardPrefix::OWL2.iter().any(|it| it.label() == name) {
            self.release(comments);
        } else {
            self.prefixes
                .push(Declaration { name, namespace, comments });
        }
        Ok(())
    }

    /// The declaration goes, but what a person wrote stays.
    fn release(&mut self, comments: PartComments) {
        self.start.extend(comments.above);
        self.start.extend(comments.beside);
    }

    /// The prefixes that the document declares.
    pub(super) fn bindings(&self) -> Vec<PrefixBinding> {
        let bindings = self.prefixes.iter().map(|it| {
            let label = PrefixLabel::try_new(it.name.clone())
                .expect("the reader accepts no other prefix");
            PrefixBinding::new(label, it.namespace.clone())
        });
        bindings.collect()
    }

    /// Declare the prefixes of `resolution`, and no others. A comment stays
    /// with its namespace, also if that gets another prefix.
    pub(super) fn choose(&mut self, resolution: &PrefixResolution) {
        // bounded: by the names that the new document may have.
        let mut chosen: BTreeMap<&str, Declaration> = resolution
            .prefixes()
            .iter()
            .map(|prefix| {
                let binding = prefix.binding();
                let namespace = binding.namespace().as_str();
                let declaration = Declaration {
                    name:      binding.label().as_str().to_owned(),
                    namespace: Iri::parse_owned(namespace.to_owned())
                        .expect("a namespace cut from an IRI is an IRI"),
                    comments:  PartComments::default(),
                };
                (namespace, declaration)
            })
            .collect();
        for old in std::mem::take(&mut self.prefixes) {
            match chosen.get_mut(old.namespace.as_str()) {
                Some(new) if new.comments.is_empty() => {
                    new.comments = old.comments;
                },
                _ => self.release(old.comments),
            }
        }
        self.prefixes = chosen.into_values().collect();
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
