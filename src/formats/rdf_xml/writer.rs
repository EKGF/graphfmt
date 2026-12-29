//! Writes RDF/XML.

use {
    crate::{
        DocumentGraph,
        FormatError,
        Syntax,
        formats::{TopWriter, Writer},
        graph_name::ToGraphName,
    },
    rdf_canonical_form::{Comment, GraphBlock, SubjectTree},
    rdf_turtle_codec::PrefixComments,
    rdf_xml_codec::{Form1StartComments, Form1Writer},
};

impl Writer for Form1Writer<'_> {
    fn subject(&mut self, tree: &SubjectTree) -> Result<(), FormatError> {
        Ok(Self::subject(self, tree)?)
    }

    /// The document was refused before: RDF/XML has no named graphs.
    fn begin_graph(&mut self, graph: &GraphBlock) -> Result<(), FormatError> {
        Err(FormatError::NamedGraph {
            graph:    DocumentGraph::from(&graph.name().to_graph_name()),
            syntax:   Syntax::RdfXml,
            position: None,
        })
    }

    fn end_graph(&mut self, _graph: &GraphBlock) -> Result<(), FormatError> {
        Ok(())
    }

    fn comment_at_end(&mut self, comment: &Comment) -> Result<(), FormatError> {
        Ok(Self::comment_at_end(self, comment)?)
    }

    fn comments(&self) -> u64 { Self::comments(self) }

    fn end(&mut self) { Self::end(self); }

    fn is_full(&self) -> bool { Self::is_full(self) }

    fn take(&mut self) -> String { Self::take(self) }

    fn header(
        &mut self,
        _comments: &PrefixComments,
    ) -> Result<String, FormatError> {
        Ok(self.root()?)
    }

    fn uses(&self, label: &str) -> bool {
        self.used_prefixes().any(|(used, _)| used == label)
    }
}

impl TopWriter for Form1StartComments {
    fn begin(&self) -> &'static str { Form1Writer::DECLARATION }

    fn add(&mut self, comment: &Comment) -> Result<String, FormatError> {
        Ok(Self::add(self, comment)?)
    }

    fn end(&self, _header: &str, _has_body: bool) -> &'static str {
        Self::end(self)
    }
}
