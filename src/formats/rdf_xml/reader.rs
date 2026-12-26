//! Reads RDF/XML.

use {
    crate::{
        FormatError,
        Omissions,
        SourceError,
        formats::{ReadSettings, Reader},
    },
    iri_namespace::PrefixBinding,
    rdf_canonical_form::{Comment, DocumentPlace},
    rdf_structural_model::{DatasetItem, GraphName, Quad},
    rdf_xml_codec::RdfXmlReader,
    tokio::io::AsyncRead,
};

pub(in crate::formats) fn open<R: AsyncRead + Unpin + Send>(
    source: R,
    settings: ReadSettings<'_>,
) -> RdfXmlReader<R> {
    let ReadSettings { length, budget, base, .. } = settings;
    let reader = RdfXmlReader::new(source, budget.form_1_reader(length, base));
    if settings.keeps_comments() {
        reader.with_comments(budget.comment_bytes())
    } else {
        reader
    }
}

impl<R: AsyncRead + Unpin + Send> Reader for RdfXmlReader<R> {
    async fn next(&mut self) -> Result<Option<DatasetItem>, FormatError> {
        match self.next_triple().await {
            Ok(triple) => {
                Ok(triple.map(|triple| {
                    DatasetItem::Quad(Quad::new(triple, GraphName::Default))
                }))
            },
            Err(error) => {
                Err(FormatError::Read {
                    error:    SourceError::RdfXml(error),
                    position: self.error_position(),
                })
            },
        }
    }

    fn take_comments(&mut self) -> Vec<(DocumentPlace, Comment)> {
        Self::take_comments(self)
    }

    fn omissions(&self) -> Omissions { Omissions::from(Self::omissions(self)) }

    /// The processing instructions.
    fn lost(&self) -> Omissions {
        let found = Self::omissions(self);
        let first = found.first_instruction();
        Omissions::new(0, found.instructions(), first)
    }

    fn prefixes(&self) -> Vec<PrefixBinding> {
        // bounded: by the reader, to the budget for names.
        self.declared_prefixes()
            .map(|(label, namespace)| {
                PrefixBinding::new(label.clone(), namespace.clone())
            })
            .collect()
    }
}
