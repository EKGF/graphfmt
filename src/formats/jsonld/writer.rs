//! Writes JSON-LD.

use {
    crate::{
        DocumentGraph,
        FormatError,
        Syntax,
        formats::{TopWriter, Writer},
    },
    iri_namespace::PrefixMap,
    rdf_canonical_form::{Comment, GraphBlock, SubjectTree},
    rdf_jsonld_codec::{
        DocumentError,
        DocumentPrefixes,
        DocumentWriter,
        IriSchemes,
    },
    rdf_turtle_codec::PrefixComments,
};

/// Writes a graph as JSON-LD. The order is that of the graph, and not yet the
/// one of the layout: see [`JsonLdDraft`](super::draft::JsonLdDraft).
pub(crate) struct JsonLdWriter {
    inner:    Box<DocumentWriter>,
    is_ended: bool,
}

impl JsonLdWriter {
    /// A writer for a document that may use `prefixes`. No prefix is taken
    /// that is one of the `schemes` of its IRIs.
    pub(in crate::formats) fn new(
        prefixes: &PrefixMap,
        schemes: &IriSchemes,
    ) -> Self {
        let prefixes = DocumentPrefixes::new(prefixes).with_schemes(schemes);
        Self {
            inner:    Box::new(DocumentWriter::new(&prefixes)),
            is_ended: false,
        }
    }
}

impl Writer for JsonLdWriter {
    fn subject(&mut self, tree: &SubjectTree) -> Result<(), FormatError> {
        Ok(self.inner.subject(tree)?)
    }

    fn begin_graph(&mut self, graph: &GraphBlock) -> Result<(), FormatError> {
        Ok(self.inner.begin_graph(graph.name())?)
    }

    fn end_graph(&mut self, graph: &GraphBlock) -> Result<(), FormatError> {
        Ok(self.inner.end_graph(graph.name())?)
    }

    fn comment_at_end(
        &mut self,
        _comment: &Comment,
    ) -> Result<(), FormatError> {
        Err(NoComments::LOST)
    }

    fn comments(&self) -> u64 { 0 }

    fn end(&mut self) { self.is_ended = true; }

    fn is_full(&self) -> bool { self.inner.is_full() }

    fn take(&mut self) -> String {
        let mut text = self.inner.take();
        if self.is_ended {
            text.push_str(self.inner.footer());
        }
        text
    }

    fn header(
        &mut self,
        _comments: &PrefixComments,
    ) -> Result<String, FormatError> {
        Ok(self.inner.header())
    }

    fn uses(&self, label: &str) -> bool { self.inner.uses(label) }
}

/// The top of a document in JSON-LD, which has no comments. They were left out
/// before, with a warning, so none comes here.
pub(crate) struct NoComments;

impl NoComments {
    const LOST: FormatError =
        FormatError::LostComments { read: 1, written: 0 };
}

impl TopWriter for NoComments {
    fn add(&mut self, _comment: &Comment) -> Result<String, FormatError> {
        Err(Self::LOST)
    }

    fn end(&self, _header: &str, _has_body: bool) -> &'static str { "" }
}

impl From<DocumentError> for FormatError {
    fn from(error: DocumentError) -> Self {
        match error {
            DocumentError::EmptyGraph { graph } => {
                let graph = DocumentGraph::from_name(graph);
                Self::EmptyGraph { graph, syntax: Syntax::JsonLd }
            },
            error => Self::JsonLd(error),
        }
    }
}
