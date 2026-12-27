//! [`GraphNames`] — which graphs have no statements.

use {
    crate::{FormatError, Syntax},
    futures_util::TryStreamExt,
    rdf_structural_model::GraphName,
    sort_governor::{SortSession, SortSpec, SorterHandle},
    std::collections::BTreeSet,
};

/// The name of a graph, and whether a statement is in it. So all that is known
/// about a graph comes together.
type Key = (String, bool);

/// Collects the names of the graphs, on disk when there are many.
pub(super) struct GraphNames {
    rows:   SortSession<Key, Key>,
    recent: Recent,
}

/// The names that came last, which are not sorted again.
#[derive(Default)]
struct Recent {
    // bounded: `NAMES` entries of `BYTES` bytes together, or one name.
    names: BTreeSet<Key>,
    bytes: usize,
}

impl Recent {
    const BYTES: usize = 1024 * 1024;
    /// Most documents have few graphs: then none is sorted twice.
    const NAMES: usize = 1024;

    /// Whether `key` is new here.
    fn insert(&mut self, key: &Key) -> bool {
        if self.names.contains(key) {
            return false;
        }
        let bytes = key.0.len() + GraphNames::OVERHEAD;
        if self.names.len() == Self::NAMES || self.bytes + bytes > Self::BYTES {
            *self = Self::default();
        }
        self.bytes += bytes;
        self.names.insert(key.clone())
    }
}

impl GraphNames {
    /// What a row takes beside its text.
    const OVERHEAD: usize = 64;

    pub(super) async fn open(
        sorter: &SorterHandle,
    ) -> Result<Self, FormatError> {
        let spec = SortSpec::new(0, 0).with_dedup(true).labelled("graphs");
        let rows = sorter.submit(spec).await?.into_session(true);
        Ok(Self { rows, recent: Recent::default() })
    }

    pub(super) async fn add(
        &mut self,
        graph: &GraphName,
        has_statement: bool,
    ) -> Result<(), FormatError> {
        let name = match graph {
            GraphName::Default => return Ok(()),
            GraphName::Iri(iri) => format!("<{iri}>"),
            GraphName::BlankNode(node) => format!("_:{}", node.label()),
            GraphName::Extension(never) => match *never {},
        };
        let key = (name, has_statement);
        if !self.recent.insert(&key) {
            return Ok(());
        }
        let bytes = 2 * key.0.len() + Self::OVERHEAD;
        Ok(self.rows.push_with_size(key.clone(), key, bytes).await?)
    }

    /// Fail if a graph has no statement: the format `syntax` cannot say that.
    pub(super) async fn refuse_empty(
        mut self,
        syntax: Syntax,
    ) -> Result<(), FormatError> {
        let mut rows = self.rows.finish().await?;
        let mut empty: Option<String> = None;
        while let Some((name, has_statement)) = rows.try_next().await? {
            if has_statement {
                empty = empty.filter(|empty| *empty != name);
            }
            if empty.is_some() {
                break;
            }
            if !has_statement {
                empty = Some(name);
            }
        }
        rows.close().await?;
        match empty {
            Some(graph) => Err(FormatError::EmptyGraph { graph, syntax }),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Key, Recent};

    fn names(count: usize, length: usize) -> impl Iterator<Item = Key> {
        let long = "x".repeat(length);
        (0..count).map(move |n| (format!("<urn:{long}{n}>"), true))
    }

    fn kept(recent: &Recent) -> usize {
        recent.names.iter().map(|(name, _)| name.len()).sum()
    }

    #[test]
    fn long_names_are_not_all_kept() {
        let mut recent = Recent::default();
        for key in names(100, 100_000) {
            assert!(recent.insert(&key));
            assert!(!recent.insert(&key), "the last name is known");
            assert!(
                kept(&recent) <= Recent::BYTES,
                "{}",
                kept(&recent)
            );
        }
    }

    #[test]
    fn a_name_above_the_limit_is_kept_alone() {
        let mut recent = Recent::default();
        for key in names(3, 2 * Recent::BYTES) {
            assert!(recent.insert(&key));
            assert!(!recent.insert(&key));
            assert_eq!(recent.names.len(), 1);
        }
    }

    #[test]
    fn many_short_names_are_not_all_kept() {
        let mut recent = Recent::default();
        for key in names(5 * Recent::NAMES, 8) {
            assert!(recent.insert(&key));
            assert!(recent.names.len() <= Recent::NAMES);
        }
    }
}
