//! [`LinkNamespaces`] — the namespaces of links to other documents.

use {
    crate::FormatError,
    futures_util::TryStreamExt,
    iri_namespace::{IriSplit, PrefixResolver},
    iri_rfc3987::Iri,
    sort_governor::{SortSession, SortSpec, SorterHandle},
    std::collections::BTreeSet,
};

/// Collects the namespaces that get a prefix only if one is declared. That is
/// known when the whole document was read, and there can be as many of them as
/// there are statements, so they are sorted, on disk when there are many.
pub(super) struct LinkNamespaces {
    rows:   SortSession<String, String>,
    // bounded: `RECENT` entries.
    recent: BTreeSet<String>,
}

impl LinkNamespaces {
    /// What a row takes beside its text.
    const OVERHEAD: usize = 64;
    /// Most documents link to few namespaces: then none is sorted twice.
    const RECENT: usize = 1024;

    pub(super) async fn open(
        sorter: &SorterHandle,
    ) -> Result<Self, FormatError> {
        let spec = SortSpec::new(0, 0).with_dedup(true).labelled("links");
        let rows = sorter.submit(spec).await?.into_session(true);
        Ok(Self { rows, recent: BTreeSet::new() })
    }

    pub(super) async fn add(
        &mut self,
        split: IriSplit<'_>,
    ) -> Result<(), FormatError> {
        let namespace = split.namespace();
        if self.recent.contains(namespace) {
            return Ok(());
        }
        if self.recent.len() == Self::RECENT {
            self.recent.clear();
        }
        self.recent.insert(namespace.to_owned());
        let bytes = 2 * namespace.len() + Self::OVERHEAD;
        let (key, value) = (namespace.to_owned(), namespace.to_owned());
        Ok(self.rows.push_with_size(key, value, bytes).await?)
    }

    /// Those of the namespaces that `is_known` accepts.
    pub(super) async fn known(
        mut self,
        is_known: impl Fn(&str) -> bool,
    ) -> Result<Vec<String>, FormatError> {
        // bounded: by what is known.
        let mut known = Vec::new();
        let mut rows = self.rows.finish().await?;
        while let Some(namespace) = rows.try_next().await? {
            if is_known(&namespace) {
                known.push(namespace);
            }
        }
        rows.close().await?;
        Ok(known)
    }

    /// Offer each namespace to `resolver`, which has all declarations and
    /// keeps only what is declared.
    pub(super) async fn offer(
        mut self,
        resolver: &mut PrefixResolver,
    ) -> Result<(), FormatError> {
        let mut rows = self.rows.finish().await?;
        while let Some(namespace) = rows.try_next().await? {
            let namespace = Iri::parse_owned(namespace)
                .expect("a namespace cut from an IRI at a separator is an IRI");
            resolver.offer(&namespace);
        }
        Ok(rows.close().await?)
    }
}
