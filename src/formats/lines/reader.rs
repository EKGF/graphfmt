//! Reads N-Triples and N-Quads.

use {
    crate::{
        DocumentGraph,
        FormatError,
        Omissions,
        SourceError,
        formats::{ReadSettings, Reader, reader::PlacedGraph},
    },
    iri_namespace::PrefixBinding,
    rdf_canonical_form::{Comment, CommentPlace, DocumentPlace},
    rdf_line_codec::{LineComment, LineReader, LineSyntax, RdfVersion},
    rdf_structural_model::{
        DatasetItem,
        DocumentPosition,
        GraphName,
        MAX_TRIPLE_TERM_DEPTH,
        Quad,
        Subject,
    },
    tokio::io::AsyncRead,
};

/// Reads the statements with their comments. One on a line of its own belongs
/// to the next statement, and the others to the statement on their line. Those
/// at the top belong to the document if an empty line follows them.
pub(crate) struct LinesReader<R> {
    lines:          LineReader<R>,
    has_graphs:     bool,
    keeps_comments: bool,
    // bounded: by the limit of the reader for comments.
    comments:       Vec<(DocumentPlace, Comment)>,
    is_at_start:    bool,
    count:          u64,
    first:          Option<DocumentPosition>,
}

impl<R: AsyncRead + Unpin> LinesReader<R> {
    pub(crate) fn open(
        source: R,
        has_graphs: bool,
        settings: ReadSettings<'_>,
    ) -> Self {
        let ReadSettings { length, budget, .. } = settings;
        let depth = MAX_TRIPLE_TERM_DEPTH.get();
        let syntax = LineSyntax::new(
            crate::FormatBudget::scope(),
            RdfVersion::V12,
            depth,
        );
        let limit = budget.comment_bytes();
        let lines = LineReader::new(source, limit, syntax).with_comments(limit);
        let lines = match length {
            Some(length) => {
                let length = rdf_line_codec::LengthHint::new(length);
                lines.with_length_hint(length)
            },
            None => lines,
        };
        Self {
            lines,
            has_graphs,
            keeps_comments: settings.keeps_comments(),
            comments: Vec::new(),
            is_at_start: true,
            count: 0,
            first: None,
        }
    }

    async fn quad(&mut self) -> Result<Option<Quad>, FormatError> {
        let quad = if self.has_graphs {
            self.lines.next_owned_nquad().await
        } else {
            let triple = self.lines.next_owned_ntriple().await;
            triple.map(|triple| {
                triple.map(|triple| Quad::new(triple, GraphName::Default))
            })
        };
        quad.map_err(|error| {
            FormatError::Read {
                error:    SourceError::Lines(error),
                position: self.lines.error_position(),
            }
        })
    }

    /// Give the comments that were read with `quad`, or after the last
    /// statement, their places.
    fn place(&mut self, quad: Option<&Quad>) {
        let comments = self.lines.take_comments();
        if comments.is_empty() {
            return;
        }
        self.count += comments.len() as u64;
        self.first = self.first.or_else(|| Some(comments[0].position()));
        if !self.keeps_comments {
            return;
        }
        let top = if std::mem::take(&mut self.is_at_start) {
            let last = comments.iter().rposition(LineComment::is_detached);
            last.map_or(0, |last| last + 1)
        } else {
            0
        };
        for (at, comment) in comments.into_iter().enumerate() {
            let place = match quad {
                _ if at < top => DocumentPlace::Start,
                None => DocumentPlace::End,
                Some(quad) => {
                    let triple = quad.triple().clone();
                    let place = if comment.is_beside() {
                        CommentPlace::ValueLine(triple)
                    } else {
                        CommentPlace::Value(triple)
                    };
                    Self::in_graph(quad.graph(), place)
                },
            };
            let position = comment.position();
            let is_detached = comment.is_detached();
            let text = comment.into_text();
            let comment = Comment::new(text, position, is_detached);
            self.comments.push((place, comment));
        }
    }

    fn in_graph(graph: &GraphName, place: CommentPlace) -> DocumentPlace {
        let name = match graph.clone() {
            GraphName::Default => return DocumentPlace::Graph(Box::new(place)),
            GraphName::Iri(iri) => Subject::Iri(iri),
            GraphName::BlankNode(node) => Subject::BlankNode(node),
            GraphName::Extension(never) => match never {},
        };
        DocumentPlace::InGraph(Box::new(name), Box::new(place))
    }
}

impl<R: AsyncRead + Unpin + Send> Reader for LinesReader<R> {
    async fn next(&mut self) -> Result<Option<DatasetItem>, FormatError> {
        let quad = self.quad().await;
        // The comments before an error are there too.
        self.place(quad.as_ref().ok().and_then(Option::as_ref));
        self.is_at_start = false;
        Ok(quad?.map(DatasetItem::Quad))
    }

    /// Every graph has a name in the document, and it stays as it is.
    fn graph(
        &mut self,
        graph: &GraphName,
    ) -> impl Future<Output = Result<PlacedGraph, FormatError>> + Send {
        let name = DocumentGraph::name(graph);
        let graph = name.map_or(DocumentGraph::Nameless, DocumentGraph::Named);
        std::future::ready(Ok((graph, None)))
    }

    fn take_comments(&mut self) -> Vec<(DocumentPlace, Comment)> {
        std::mem::take(&mut self.comments)
    }

    fn omissions(&self) -> Omissions {
        Omissions::new(self.count, 0, self.first)
    }

    fn prefixes(&self) -> Vec<PrefixBinding> { Vec::new() }
}
