//! Reads Turtle and TriG.

use {
    crate::{
        DocumentGraph,
        FormatError,
        Omissions,
        SourceError,
        formats::{ReadSettings, Reader, reader::PlacedGraph},
    },
    iri_namespace::{PrefixBinding, PrefixLabel},
    iri_rfc3987::IriRef,
    rdf_canonical_form::{Comment, DocumentPlace},
    rdf_structural_model::{DatasetItem, DocumentPosition, GraphName},
    rdf_turtle_codec::{ReadError, Syntax, TurtleReader},
    tokio::io::AsyncRead,
};

pub(in crate::formats) fn open<R: AsyncRead + Unpin>(
    source: R,
    syntax: Syntax,
    settings: ReadSettings<'_>,
) -> Result<TurtleReader<R>, FormatError> {
    let ReadSettings { length, budget, base, .. } = settings;
    let mut reader = budget.turtle_reader(source, syntax, length);
    if let Some(base) = base {
        reader = reader
            .with_base(base.as_iri().clone())
            .map_err(|error| refused(error, None))?;
    }
    Ok(if settings.keeps_comments() {
        reader.with_comments(budget.comment_bytes())
    } else {
        reader
    })
}

const fn refused(
    error: ReadError,
    position: Option<DocumentPosition>,
) -> FormatError {
    FormatError::Read { error: SourceError::Turtle(error), position }
}

impl<R: AsyncRead + Unpin + Send> Reader for TurtleReader<R> {
    async fn next(&mut self) -> Result<Option<DatasetItem>, FormatError> {
        self.next_item()
            .await
            .map_err(|error| refused(error, self.error_position()))
    }

    /// The place of its `{`: the reader returns each graph before what is in
    /// it.
    fn graph(
        &mut self,
        graph: &GraphName,
    ) -> impl Future<Output = Result<PlacedGraph, FormatError>> + Send {
        let graph = DocumentGraph::from(graph);
        let is_nameless = graph == DocumentGraph::Nameless;
        let place = is_nameless.then(|| self.position());
        std::future::ready(Ok((graph, place)))
    }

    fn take_comments(&mut self) -> Vec<(DocumentPlace, Comment)> {
        Self::take_comments(self)
    }

    fn omissions(&self) -> Omissions {
        let comments = self.comments();
        Omissions::new(comments.count(), 0, comments.first())
    }

    fn prefixes(&self) -> Vec<PrefixBinding> {
        // bounded: by the reader, to the budget for names.
        Self::prefixes(self)
            .map(|(label, namespace)| {
                let label = PrefixLabel::try_new(label.to_owned())
                    .expect("the reader accepts only prefixes");
                let namespace = IriRef::parse_owned(namespace.to_owned())
                    .expect("the reader accepts only IRIs");
                PrefixBinding::new(label, namespace)
            })
            .collect()
    }
}
