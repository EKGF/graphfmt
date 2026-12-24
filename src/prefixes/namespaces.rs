//! [`Namespaces`] — a set of namespaces of bounded size.

use {
    crate::FormatError,
    iri_namespace::{IriSplit, PrefixResolver},
    iri_rfc3987::Iri,
    std::collections::BTreeSet,
};

/// The namespaces of the vocabularies that a document uses.
pub(super) struct Namespaces {
    // bounded: `left` bytes.
    known: BTreeSet<String>,
    limit: usize,
    left:  usize,
}

impl Namespaces {
    /// What an entry takes beside its text.
    const OVERHEAD: usize = 64;

    /// An empty set that may take `limit` bytes.
    pub(super) const fn new(limit: usize) -> Self {
        Self { known: BTreeSet::new(), limit, left: limit }
    }

    /// Add the namespace of `split`.
    pub(super) fn add(
        &mut self,
        split: &IriSplit<'_>,
    ) -> Result<(), FormatError> {
        let namespace = split.namespace();
        if self.known.contains(namespace) {
            return Ok(());
        }
        let bytes = namespace.len() + Self::OVERHEAD;
        let Some(left) = self.left.checked_sub(bytes) else {
            return Err(FormatError::Namespaces { limit: self.limit });
        };
        self.left = left;
        self.known.insert(namespace.to_owned());
        Ok(())
    }

    /// Ask for a prefix for each namespace.
    pub(super) fn require(self, resolver: &mut PrefixResolver) {
        for namespace in self.known {
            let namespace = Iri::parse_owned(namespace)
                .expect("a namespace cut from an IRI at a separator is an IRI");
            resolver.require(&namespace);
        }
    }
}
