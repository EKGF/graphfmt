//! [`Parts`] — where the statements and comments of a document wait.

use {
    super::lines::{LineSorter, SortedLines},
    crate::FormatError,
    rdf_canonical_form::{
        Comment,
        CommentPlace,
        DocumentPlace,
        OrderedGraph,
        OrderingStage,
    },
    rdf_structural_model::{GraphName, Quad},
};

/// The parts of a document, in no order yet.
///
/// What the lines wait for is boxed, so that the other formats need no stack
/// for it.
pub(super) enum Parts {
    /// For a format in which the statements of a subject stand together.
    Subjects(Box<OrderingStage>),
    /// For a format with one statement on each line.
    Lines(Box<LineSorter>),
}

/// The parts of a document in the order in which they are written.
pub(super) enum Ordered {
    Subjects(Box<OrderedGraph>),
    Lines(Box<SortedLines>),
}

impl Parts {
    pub(super) async fn insert(
        &mut self,
        quad: Quad,
    ) -> Result<(), FormatError> {
        match self {
            Self::Subjects(stage) => Ok(stage.insert_quad(quad).await?),
            Self::Lines(lines) => lines.insert(quad).await,
        }
    }

    pub(super) async fn declare_graph(
        &mut self,
        graph: GraphName,
    ) -> Result<(), FormatError> {
        match self {
            Self::Subjects(stage) => Ok(stage.declare_graph(graph).await?),
            // A line has the name of its graph, and an empty one is refused.
            Self::Lines(_) => Ok(()),
        }
    }

    pub(super) async fn comment(
        &mut self,
        graph: GraphName,
        place: CommentPlace,
        comment: Comment,
    ) -> Result<(), FormatError> {
        match self {
            Self::Subjects(stage) => {
                Ok(stage.comment_in(graph, place, comment).await?)
            },
            Self::Lines(lines) => {
                Box::pin(lines.comment(graph, place, comment)).await
            },
        }
    }

    /// Add a comment on a graph, if the format has a place for it. If not, it
    /// comes back.
    pub(super) async fn graph_comment(
        &mut self,
        place: DocumentPlace,
        comment: Comment,
    ) -> Result<Option<Comment>, FormatError> {
        match (self, place) {
            (Self::Subjects(stage), DocumentPlace::OfGraph(name, place)) => {
                stage.graph_comment(*name, place, comment).await?;
                Ok(None)
            },
            _ => Ok(Some(comment)),
        }
    }

    pub(super) async fn finish(self) -> Result<Ordered, FormatError> {
        Ok(match self {
            Self::Subjects(stage) => {
                Ordered::Subjects(Box::new(Box::pin(stage.finish()).await?))
            },
            Self::Lines(lines) => {
                Ordered::Lines(Box::new(Box::pin(lines.finish()).await?))
            },
        })
    }
}
