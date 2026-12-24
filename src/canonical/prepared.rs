//! [`PreparedDocument`] — a document that is ready to be written.

use {
    super::{body::Body, omissions::Omissions, writer::Writer},
    crate::{DocumentSink, FormatError, Syntax},
    iri_namespace::{PrefixBinding, PrefixOrigin, PrefixResolution},
    rdf_canonical_form::OrderedGraph,
    rdf_turtle_codec::RdfVersion,
    std::path::PathBuf,
};

/// A document that was read and put in order. It tells what is worth knowing
/// before it is written.
pub struct PreparedDocument {
    pub(super) graph:     OrderedGraph,
    pub(super) prefixes:  PrefixResolution,
    pub(super) version:   RdfVersion,
    pub(super) omissions: Omissions,
    pub(super) syntax:    Syntax,
    pub(super) scratch:   PathBuf,
}

impl PreparedDocument {
    /// The prefixes that were chosen, with the namespaces that are almost
    /// equal and the prefixes that are declared twice. The document declares
    /// those that it uses.
    #[must_use]
    pub const fn prefixes(&self) -> &PrefixResolution { &self.prefixes }

    /// What the source has and the new document does not.
    #[must_use]
    pub const fn omissions(&self) -> Omissions { self.omissions }

    /// Refuse to go on if the source has something that would be lost.
    ///
    /// # Errors
    ///
    /// [`FormatError::Omissions`].
    pub const fn refuse_omissions(&self) -> Result<(), FormatError> {
        match self.omissions.first() {
            Some(first) => {
                let omissions = self.omissions;
                Err(FormatError::Omissions { omissions, first })
            },
            None => Ok(()),
        }
    }

    /// Write the document in canonical form 1. Returns the prefixes that it
    /// uses and that no source declares, so they were generated.
    ///
    /// # Errors
    ///
    /// [`FormatError`]. The sink may then hold a part of the document, which
    /// the caller discards.
    pub async fn write(
        mut self,
        sink: &mut impl DocumentSink,
    ) -> Result<Vec<PrefixBinding>, FormatError> {
        let prefixes = self.prefixes.to_prefix_map();
        let mut writer = Writer::new(self.syntax, &prefixes, self.version)?;
        let mut body = Body::new(&self.scratch);
        while let Some(subject) = self.graph.next_subject().await? {
            writer.subject(&subject)?;
            if writer.is_full() {
                body.push(&writer.take()).await?;
            }
        }
        writer.end();
        body.push(&writer.take()).await?;
        let header = writer.header()?;
        sink.write(header.as_bytes())
            .await
            .map_err(FormatError::Write)?;
        body.send(sink).await?;
        let prefixes = self.prefixes.prefixes().iter();
        Ok(prefixes
            .filter(|it| it.origin() == PrefixOrigin::Generated)
            .map(|it| it.binding().clone())
            .filter(|binding| writer.uses(binding.label().as_str()))
            .collect())
    }
}
