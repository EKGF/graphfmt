//! [`Namespaces`] — a set of namespaces of bounded size.

use {
    crate::FormatError,
    iri_namespace::PrefixResolver,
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

    /// Add a namespace, cut from an IRI.
    pub(super) fn add(&mut self, namespace: &str) -> Result<(), FormatError> {
        if self.has(namespace) {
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

    pub(super) fn has(&self, namespace: &str) -> bool {
        self.known.contains(namespace)
    }

    /// The namespaces, without the budget.
    pub(super) fn into_set(self) -> BTreeSet<String> { self.known }

    /// Ask for a prefix for each namespace.
    pub(super) fn require(self, resolver: &mut PrefixResolver) {
        for namespace in self.known {
            let namespace = Iri::parse_owned(namespace).expect(
                "the first part of an IRI, longer than its scheme, is an IRI",
            );
            resolver.require(&namespace);
        }
    }
}
