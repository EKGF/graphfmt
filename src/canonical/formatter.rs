//! [`CanonicalFormatter`] — canonical form 1.

use {
    super::{
        Comments,
        PreparedDocument,
        document_comments::DocumentComments,
        source::Source,
    },
    crate::{
        FormatBudget,
        FormatError,
        ProjectPrefixes,
        Syntax,
        prefixes::PrefixCollector,
    },
    rdf_canonical_form::{DocumentOrder, OrderingStage},
    rdf_turtle_codec::RdfVersion,
    sort_governor::SorterHandle,
    std::path::PathBuf,
    tokio::io::AsyncRead,
};

/// Formats Turtle and RDF/XML documents in canonical form 1.
///
/// The text depends on the graph, on the prefixes that the document declares,
/// on the `.namespaces` files of the project, and on the comments with what
/// they belong to. It does not depend on the order of the statements or on the
/// labels of blank nodes, and no literal is changed.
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

    /// Read the document in `source`, which is in the syntax `from` and has
    /// about `length` bytes if known, and choose the prefixes for a document
    /// in the syntax `to`. Nothing is written yet, so there is
    /// time to report what the new document will not have.
    ///
    /// # Errors
    ///
    /// [`FormatError`].
    pub async fn prepare(
        &self,
        source: impl AsyncRead + Unpin + Send,
        length: Option<u64>,
        (from, to): (Syntax, Syntax),
        project: &ProjectPrefixes,
        comments: Comments,
    ) -> Result<PreparedDocument, FormatError> {
        let mut source =
            Source::new(source, from, length, &self.budget, comments);
        let mut held =
            DocumentComments::new(&self.sorter, self.budget.name_bytes(), to);
        let mut stage = OrderingStage::open(
            self.sorter.clone(),
            DocumentOrder::Form1,
            self.budget.ordering(),
        )
        .await?;
        let limit = self.budget.name_bytes();
        let mut prefixes =
            PrefixCollector::open(&self.sorter, limit, to).await?;
        let mut version = RdfVersion::V11;
        while let Some(triple) = source.next().await? {
            if RdfVersion::of_triple(&triple) == RdfVersion::V12 {
                version = RdfVersion::V12;
            }
            prefixes.observe(&triple).await?;
            stage.insert(triple).await?;
            for comment in source.take_comments() {
                held.add(comment, &mut stage).await?;
            }
        }
        for comment in source.take_comments() {
            held.add(comment, &mut stage).await?;
        }
        let (read, omissions) = source.omissions(comments);
        let prefixes = prefixes.resolve(source.prefixes(), project).await?;
        Ok(PreparedDocument {
            graph: Box::pin(stage.finish()).await?,
            prefixes,
            version,
            omissions,
            comments: held,
            read,
            syntax: to,
            scratch: self.scratch.clone(),
        })
    }
}
