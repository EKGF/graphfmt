//! [`Reader`] — how a format is read.

use {
    super::SourceRemark,
    crate::{
        Comments,
        DocumentBase,
        DocumentGraph,
        FormatBudget,
        FormatError,
        Omissions,
        ProjectPrefixes,
    },
    iri_namespace::PrefixBinding,
    rdf_canonical_form::{Comment, DocumentPlace},
    rdf_structural_model::{DatasetItem, DocumentPosition, GraphName},
    sort_governor::SorterHandle,
    std::path::Path,
};

/// A graph, and where it is.
pub(crate) type PlacedGraph = (DocumentGraph, Option<DocumentPosition>);

/// Reads the statements of a document in one format.
///
/// All of it is a stream: a reader holds one statement, and what the budget
/// allows of names and comments.
pub(crate) trait Reader {
    /// The next statement, or the next graph that is declared. The blank nodes
    /// have the scope [`FormatBudget::scope`].
    fn next(
        &mut self,
    ) -> impl Future<Output = Result<Option<DatasetItem>, FormatError>> + Send;

    /// How the document has the graph of the item returned last, and the place
    /// of one without a name, if it is known.
    fn graph(
        &mut self,
        graph: &GraphName,
    ) -> impl Future<Output = Result<PlacedGraph, FormatError>> + Send {
        std::future::ready(Ok((DocumentGraph::from(graph), None)))
    }

    /// The comments that were read since the last call, in the order of the
    /// document, with what they belong to. Without
    /// [`ReadSettings::keeps_comments`] there are none.
    fn take_comments(&mut self) -> Vec<(DocumentPlace, Comment)>;

    /// All that was read and that is no part of the graph: every comment, also
    /// if they are taken, and what [`Self::lost`] has.
    fn omissions(&self) -> Omissions;

    /// What was read and cannot be kept in any way. The document is refused if
    /// there is anything, unless its comments are removed.
    fn lost(&self) -> Omissions { Omissions::default() }

    /// What a person should know. All is known at the end of the document.
    fn remarks(&self) -> Vec<SourceRemark> { Vec::new() }

    /// The prefixes that the document declares. All are known at its end.
    fn prefixes(&self) -> Vec<PrefixBinding>;
}

/// What a reader is told. An input that only some formats need goes here.
#[derive(Clone, Copy)]
pub(crate) struct ReadSettings<'a> {
    /// The bytes of the document, if known.
    pub(crate) length:        Option<u64>,
    pub(crate) budget:        &'a FormatBudget,
    pub(crate) comments:      Comments,
    /// The address of the document, if known.
    pub(crate) base:          Option<&'a DocumentBase>,
    /// Knows the local copies of JSON-LD contexts.
    pub(crate) project:       &'a ProjectPrefixes,
    pub(crate) sorter:        &'a SorterHandle,
    /// The folder for a document that is read more than once.
    pub(crate) scratch:       &'a Path,
    /// Whether JSON without a keyword of JSON-LD is refused.
    pub(crate) needs_keyword: bool,
}

impl ReadSettings<'_> {
    /// Whether the comments are wanted, and not only counted.
    pub(crate) fn keeps_comments(&self) -> bool {
        self.comments != Comments::Remove
    }
}
