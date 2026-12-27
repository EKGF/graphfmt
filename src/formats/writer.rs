//! [`Writer`] — how a format is written.

use {
    crate::FormatError,
    rdf_canonical_form::{Comment, GraphBlock, SubjectTree},
    rdf_turtle_codec::PrefixComments,
};

/// Writes canonical form 1 in one format, after what [`TopWriter`] writes.
///
/// The text depends on the statements, prefixes and comments that it is given,
/// and on nothing of the source. So a conversion gives the same bytes as
/// formatting the same graph in this format.
///
/// The writer does no I/O: it adds to a buffer that is taken from it. The
/// header is made last, when all names are known.
///
/// [`TopWriter`]: super::TopWriter
pub(crate) trait Writer {
    /// Write a subject with everything nested in it.
    fn subject(&mut self, tree: &SubjectTree) -> Result<(), FormatError>;

    /// Open the block of a named graph, with its comments. The subjects up to
    /// [`Self::end_graph`] are in it. The default graph comes first and has no
    /// block. A format without named graphs refuses it.
    fn begin_graph(&mut self, graph: &GraphBlock) -> Result<(), FormatError>;

    /// Close the block, with the comments at its end.
    fn end_graph(&mut self, graph: &GraphBlock) -> Result<(), FormatError>;

    /// Write a comment below everything, or in a block below everything in it.
    fn comment_at_end(&mut self, comment: &Comment) -> Result<(), FormatError>;

    /// How many comments were written, those in the header too.
    fn comments(&self) -> u64;

    /// Take the comments of the prefixes that the document does not declare.
    fn unused(&self, _comments: &mut PrefixComments) -> Vec<Comment> {
        Vec::new()
    }

    /// Nothing follows the body.
    fn end(&mut self) {}

    /// Whether it is time to take the buffer.
    fn is_full(&self) -> bool;

    fn take(&mut self) -> String;

    /// What stands between the comments at the top and the body.
    fn header(
        &mut self,
        comments: &PrefixComments,
    ) -> Result<String, FormatError>;

    /// Whether the document declares the prefix `label`, which was chosen for
    /// it.
    fn uses(&self, label: &str) -> bool;
}
