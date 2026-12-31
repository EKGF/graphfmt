//! Reads RDF/XML.

use {
    super::{error::failure, losses::Losses},
    crate::{
        FormatError,
        Omissions,
        SourceRemark,
        formats::{ReadSettings, Reader},
    },
    iri_namespace::PrefixBinding,
    rdf_canonical_form::{Comment, DocumentPlace},
    rdf_structural_model::{DatasetItem, GraphName, Quad, Triple},
    rdf_xml_codec::{Config, RdfXmlReader},
    tokio::io::AsyncRead,
};

pub(in crate::formats) fn open<R: AsyncRead + Unpin + Send>(
    source: R,
    settings: ReadSettings<'_>,
) -> RdfXmlSource<R> {
    let ReadSettings { length, budget, base, .. } = settings;
    let mut opened =
        RdfXmlSource::new(source, budget.form_1_reader(length, base));
    if settings.keeps_comments() {
        opened.reader = opened.reader.with_comments(budget.comment_bytes());
    }
    opened
}

/// The reader of RDF/XML for every layout. It refuses a document that loses
/// statements, and remembers what else is left out.
pub(crate) struct RdfXmlSource<R> {
    reader: RdfXmlReader<R>,
    losses: Losses,
}

impl<R: AsyncRead + Unpin> RdfXmlSource<R> {
    pub(crate) fn new(source: R, config: Config) -> Self {
        Self {
            reader: RdfXmlReader::new(source, config),
            losses: Losses::default(),
        }
    }

    /// The reader itself, for all but its triples.
    pub(crate) const fn reader(&self) -> &RdfXmlReader<R> { &self.reader }

    pub(crate) async fn next_triple(
        &mut self,
    ) -> Result<Option<Triple>, FormatError> {
        match self.reader.next_triple().await {
            Ok(triple) => {
                self.losses.observe(&mut self.reader)?;
                Ok(triple)
            },
            Err(error) => Err(failure(error, self.reader.error_position())),
        }
    }

    /// What to say about a document that was read.
    pub(crate) fn remarks(&self) -> Vec<SourceRemark> {
        let reader = &self.reader;
        let (encoding, declared) =
            (reader.encoding(), reader.declared_encoding());
        let encoding = SourceRemark::of_encoding(encoding, declared);
        // bounded: two.
        self.losses
            .remark(reader)
            .into_iter()
            .chain(encoding)
            .collect()
    }
}

impl<R: AsyncRead + Unpin + Send> Reader for RdfXmlSource<R> {
    async fn next(&mut self) -> Result<Option<DatasetItem>, FormatError> {
        let triple = self.next_triple().await?;
        Ok(triple.map(|triple| {
            DatasetItem::Quad(Quad::new(triple, GraphName::Default))
        }))
    }

    fn take_comments(&mut self) -> Vec<(DocumentPlace, Comment)> {
        self.reader.take_comments()
    }

    fn omissions(&self) -> Omissions {
        Omissions::from(self.reader.omissions())
    }

    /// The processing instructions.
    fn lost(&self) -> Omissions {
        let found = self.reader.omissions();
        let first = found.first_instruction();
        Omissions::new(0, found.instructions(), first)
    }

    fn remarks(&self) -> Vec<SourceRemark> { Self::remarks(self) }

    fn prefixes(&self) -> Vec<PrefixBinding> {
        // bounded: by the reader, to the budget for names.
        self.reader
            .declared_prefixes()
            .map(|(label, namespace)| {
                PrefixBinding::new(label.clone(), namespace.clone())
            })
            .collect()
    }
}
