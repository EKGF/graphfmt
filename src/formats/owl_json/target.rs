//! [`OwlJsonTarget`] — takes the parts of a document one by one.

use {
    super::shape::Shape,
    crate::{
        FormatError,
        formats::ontology::{Item, OntologyWriter},
    },
    owl_canonical_form::OntologyPart,
    owl_json_codec::{Header, ImportEntry, OwlJsonWriter, Prefixes},
    owl_structural_model::{Comment, EventComments},
    tokio::io::AsyncWrite,
};

/// Writes a document. The header is one value in the codec, so its parts wait
/// here until the first axiom.
pub(crate) struct OwlJsonTarget<W> {
    /// Gone after the end.
    writer:   Option<OwlJsonWriter<W>>,
    shape:    Shape,
    // bounded: by the names that the document may have.
    prefixes: Prefixes,
    /// Gone when it is written.
    // bounded: as in the source, which the reader limits.
    header: Option<Header>,
}

impl<W: AsyncWrite + Unpin + Send> OwlJsonTarget<W> {
    pub(super) fn new(writer: OwlJsonWriter<W>, shape: Shape) -> Self {
        Self {
            writer: Some(writer),
            shape,
            prefixes: Prefixes::default(),
            header: Some(Header::default()),
        }
    }

    fn extend(&mut self, change: impl FnOnce(Header) -> Header) {
        let header = self.header.take();
        let header = header.expect("the header comes before the axioms");
        self.header = Some(change(header));
    }

    /// The writer, after the header.
    async fn begun(&mut self) -> Result<&mut OwlJsonWriter<W>, FormatError> {
        let writer = self.writer.as_mut().expect("nothing follows the end");
        if let Some(header) = self.header.take() {
            let prefixes = std::mem::take(&mut self.prefixes);
            writer.write_header(&header.with_prefixes(prefixes)).await?;
        }
        Ok(writer)
    }
}

impl<W: AsyncWrite + Unpin + Send> OntologyWriter for OwlJsonTarget<W> {
    async fn write(
        &mut self,
        item: Item,
        // The reader gives none.
        _comments: EventComments<'_>,
    ) -> Result<(), FormatError> {
        match item {
            Item::Prefix { name, namespace } => {
                self.prefixes
                    .declare(&name, namespace)
                    .expect("only a valid prefix is chosen, and once");
            },
            Item::Part(OntologyPart::Header(id)) => {
                self.extend(|header| header.with_ontology_id(id));
            },
            Item::Part(OntologyPart::Import(iri)) => {
                let entry = self.shape.complete(ImportEntry::new(iri));
                self.extend(|header| header.with_import(entry));
            },
            Item::Part(OntologyPart::Annotation(it)) => {
                self.extend(|header| header.with_annotation(*it));
            },
            Item::Part(OntologyPart::Axiom(axiom)) => {
                self.begun().await?.write_axiom(&axiom).await?;
            },
            Item::End => {
                self.begun().await?;
                if let Some(writer) = self.writer.take() {
                    writer.finish().await?;
                }
            },
        }
        Ok(())
    }

    /// Lines have none: the codec leaves it out there.
    fn write_empty_line(
        &mut self,
    ) -> impl Future<Output = Result<(), FormatError>> + Send {
        if let Some(writer) = &mut self.writer {
            writer.write_empty_line();
        }
        std::future::ready(Ok(()))
    }

    /// The reader gives none.
    fn write_comments(
        &mut self,
        _comments: &[Comment],
    ) -> impl Future<Output = Result<(), FormatError>> + Send {
        std::future::ready(Ok(()))
    }
}
