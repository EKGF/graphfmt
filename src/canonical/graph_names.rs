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
    // bounded: `RECENT` entries.
    recent: BTreeSet<Key>,
}

impl GraphNames {
    /// What a row takes beside its text.
    const OVERHEAD: usize = 64;
    /// Most documents have few graphs: then none is sorted twice.
    const RECENT: usize = 1024;

    pub(super) async fn open(
        sorter: &SorterHandle,
    ) -> Result<Self, FormatError> {
        let spec = SortSpec::new(0, 0).with_dedup(true).labelled("graphs");
        let rows = sorter.submit(spec).await?.into_session(true);
        Ok(Self { rows, recent: BTreeSet::new() })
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
        if self.recent.contains(&key) {
            return Ok(());
        }
        if self.recent.len() == Self::RECENT {
            self.recent.clear();
        }
        self.recent.insert(key.clone());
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
