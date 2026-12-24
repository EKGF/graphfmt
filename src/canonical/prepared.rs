//! [`PreparedDocument`] — a document that is ready to be written.

use {
    super::body::Body,
    crate::{DocumentSink, FormatError},
    iri_namespace::PrefixResolution,
    rdf_canonical_form::OrderedGraph,
    rdf_turtle_codec::{Comments, DocumentWriter, RdfVersion},
    std::path::PathBuf,
};

/// A document that was read and put in order. It tells what is worth knowing
/// before it is written.
pub struct PreparedDocument {
    pub(super) graph:    OrderedGraph,
    pub(super) prefixes: PrefixResolution,
    pub(super) version:  RdfVersion,
    pub(super) comments: Comments,
    pub(super) scratch:  PathBuf,
}

impl PreparedDocument {
    /// The prefixes that were chosen, with the namespaces that are almost
    /// equal and the prefixes that are declared twice.
    #[must_use]
    pub const fn prefixes(&self) -> &PrefixResolution { &self.prefixes }

    /// The comments of the source. They are not part of the graph, so the
    /// new document does not have them.
    #[must_use]
    pub const fn comments(&self) -> Comments { self.comments }

    /// Refuse to go on if the source has comments.
    ///
    /// # Errors
    ///
    /// [`FormatError::Comments`].
    pub const fn refuse_comments(&self) -> Result<(), FormatError> {
        match self.comments.first() {
            Some(first) => {
                let count = self.comments.count();
                Err(FormatError::Comments { count, first })
            },
            None => Ok(()),
        }
    }

    /// Write the document in canonical form 1.
    ///
    /// # Errors
    ///
    /// [`FormatError`]. The sink may then hold a part of the document, which
    /// the caller discards.
    pub async fn write(
        mut self,
        sink: &mut impl DocumentSink,
    ) -> Result<(), FormatError> {
        let prefixes = self.prefixes.to_prefix_map();
        let mut writer = DocumentWriter::new(&prefixes, self.version);
        let mut body = Body::new(&self.scratch);
        while let Some(subject) = self.graph.next_subject().await? {
            writer.subject(&subject)?;
            if writer.is_full() {
                body.push(&writer.take()).await?;
            }
        }
        body.push(&writer.take()).await?;
        let header = writer.header(None);
        sink.write(header.as_bytes())
            .await
            .map_err(FormatError::Write)?;
        body.send(sink).await
    }
}
