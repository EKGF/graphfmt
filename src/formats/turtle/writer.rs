//! Writes Turtle and TriG.

use {
    crate::{
        FormatError,
        formats::{TopWriter, Writer},
    },
    rdf_canonical_form::{Comment, GraphBlock, SubjectTree},
    rdf_turtle_codec::{DocumentWriter, PrefixComments, StartComments},
};

impl Writer for DocumentWriter<'_> {
    fn subject(&mut self, tree: &SubjectTree) -> Result<(), FormatError> {
        Ok(Self::subject(self, tree)?)
    }

    fn begin_graph(&mut self, graph: &GraphBlock) -> Result<(), FormatError> {
        Self::begin_graph(self, graph);
        Ok(())
    }

    fn end_graph(&mut self, graph: &GraphBlock) -> Result<(), FormatError> {
        Self::end_graph(self, graph);
        Ok(())
    }

    fn comment_at_end(&mut self, comment: &Comment) -> Result<(), FormatError> {
        Self::comment_at_end(self, comment);
        Ok(())
    }

    fn comments(&self) -> u64 { Self::comments(self) }

    fn unused(&self, comments: &mut PrefixComments) -> Vec<Comment> {
        comments.take_unused(self)
    }

    fn is_full(&self) -> bool { Self::is_full(self) }

    fn take(&mut self) -> String { Self::take(self) }

    fn header(
        &mut self,
        comments: &PrefixComments,
    ) -> Result<String, FormatError> {
        Ok(self.header_with_comments(None, comments))
    }

    /// Only for terms are prefixes generated, and every term is abbreviated.
    fn uses(&self, _label: &str) -> bool { true }
}

impl TopWriter for StartComments {
    fn add(&mut self, comment: &Comment) -> Result<String, FormatError> {
        Ok(Self::add(self, comment))
    }

    fn add_unused(&mut self, comments: &[Comment]) -> String {
        Self::add_unused(self, comments)
    }

    fn end(&self, header: &str, has_body: bool) -> &'static str {
        Self::end(self, header, has_body)
    }
}
