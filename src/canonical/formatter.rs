//! [`CanonicalFormatter`] — canonical form 1.

use {
    super::{PreparedDocument, source::TurtleSource},
    crate::{
        FormatBudget,
        FormatError,
        ProjectPrefixes,
        prefixes::PrefixCollector,
    },
    rdf_canonical_form::{DocumentOrder, OrderingStage},
    rdf_turtle_codec::RdfVersion,
    sort_governor::SorterHandle,
    std::path::PathBuf,
    tokio::io::AsyncRead,
};

/// Formats Turtle documents in canonical form 1.
///
/// The text depends on the graph, on the prefixes that the document declares,
/// and on the `.namespaces` files of the project. It does not depend on the
/// order of the statements or on the labels of blank nodes, and no literal is
/// changed.
#[derive(Clone)]
pub struct CanonicalFormatter {
    sorter:  SorterHandle,
    scratch: PathBuf,
    budget:  FormatBudget,
}

impl CanonicalFormatter {
    /// A formatter whose sorts share the budget of `sorter`, and that keeps
    /// long documents in the folder `scratch` until they are complete.
    #[must_use]
    pub const fn new(
        sorter: SorterHandle,
        scratch: PathBuf,
        budget: FormatBudget,
    ) -> Self {
        Self { sorter, scratch, budget }
    }

    /// Read the Turtle document in `source`, of about `length` bytes if
    /// known, and choose its prefixes. Nothing is written yet, so there is
    /// time to report what the new document will not have.
    ///
    /// # Errors
    ///
    /// [`FormatError`].
    pub async fn prepare(
        &self,
        source: impl AsyncRead + Unpin + Send,
        length: Option<u64>,
        project: &ProjectPrefixes,
    ) -> Result<PreparedDocument, FormatError> {
        let mut source = TurtleSource::new(source, length, &self.budget);
        let mut stage = OrderingStage::open(
            self.sorter.clone(),
            DocumentOrder::Form1,
            self.budget.ordering(),
        )
        .await?;
        let limit = self.budget.name_bytes();
        let mut prefixes = PrefixCollector::open(&self.sorter, limit).await?;
        let mut version = RdfVersion::V11;
        while let Some(triple) = source.next().await? {
            if RdfVersion::of_triple(&triple) == RdfVersion::V12 {
                version = RdfVersion::V12;
            }
            prefixes.observe(&triple).await?;
            stage.insert(triple).await?;
        }
        let comments = source.comments();
        let prefixes = prefixes.resolve(source.prefixes(), project).await?;
        Ok(PreparedDocument {
            graph: Box::pin(stage.finish()).await?,
            prefixes,
            version,
            comments,
            scratch: self.scratch.clone(),
        })
    }
}
