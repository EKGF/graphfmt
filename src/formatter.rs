//! [`FiboFormatter`] — one document in, the formatted document out.

use {
    crate::{
        ChangeObserver,
        DocumentSink,
        FormatBudget,
        FormatError,
        Omissions,
        SourceError,
        literal::LiteralNormaliser,
    },
    rdf_canonical_form::{DocumentOrder, OrderingStage},
    rdf_xml_codec::{
        DocumentPrefixes,
        DocumentWriter,
        PropertyNamespaces,
        RdfXmlReader,
    },
    sort_governor::SorterHandle,
    tokio::io::AsyncRead,
};

/// Formats RDF/XML documents in the layout that rdf-toolkit 2.0 writes with
/// FIBO's options: a DTD subset with one entity per prefix, blank nodes
/// inline, and the base IRI taken from the ontology.
///
/// The formatter reads a document once, sorts its statements within a budget,
/// and then writes. Nothing reaches the sink before the whole source was read
/// and its blank nodes were found to be writable, but an error can still come
/// between two parts of the output.
#[derive(Clone)]
pub struct FiboFormatter {
    sorter: SorterHandle,
    budget: FormatBudget,
}

impl FiboFormatter {
    /// A formatter whose sorts share the budget of `sorter`.
    #[must_use]
    pub const fn new(sorter: SorterHandle, budget: FormatBudget) -> Self {
        Self { sorter, budget }
    }

    /// Format the document in `source`, of about `length` bytes if known.
    ///
    /// The layout does not keep every literal as it is; each one that
    /// changes is reported to `changes`. It has no comments, and no processing
    /// instructions; what the document had is returned.
    ///
    /// # Errors
    ///
    /// [`FormatError`]. The sink may then hold a part of the document, which
    /// the caller discards.
    pub async fn format(
        &self,
        source: impl AsyncRead + Unpin + Send,
        length: Option<u64>,
        sink: &mut impl DocumentSink,
        changes: &mut impl ChangeObserver,
    ) -> Result<Omissions, FormatError> {
        let config = self.budget.reader(length, None);
        let mut reader = RdfXmlReader::new(source, config);
        let mut stage = OrderingStage::open(
            self.sorter.clone(),
            DocumentOrder::RdfToolkit,
            self.budget.ordering(),
        )
        .await?;
        let mut properties = PropertyNamespaces::new(self.budget.name_bytes());
        loop {
            let triple = match reader.next_triple().await {
                Ok(Some(triple)) => triple,
                Ok(None) => break,
                Err(error) => {
                    let position = reader.error_position();
                    let error = SourceError::RdfXml(error);
                    return Err(FormatError::Read { error, position });
                },
            };
            properties.observe(triple.predicate())?;
            let triple = LiteralNormaliser::normalise(triple, changes)
                .await
                .map_err(FormatError::Write)?;
            stage.insert(triple).await?;
        }
        let prefixes =
            DocumentPrefixes::new(reader.declared_prefixes(), &properties)?;
        let mut graph = Box::pin(stage.finish()).await?;
        let mut writer = DocumentWriter::new(&prefixes);
        // `--infer-base-iri`: the base is the first ontology.
        writer.start(graph.ontology())?;
        while let Some(subject) = graph.next_subject().await? {
            writer.subject(&subject)?;
            if writer.is_full() {
                Self::send(sink, &mut writer).await?;
            }
        }
        writer.end();
        Self::send(sink, &mut writer).await?;
        Ok(Omissions::from(reader.omissions()))
    }

    async fn send(
        sink: &mut impl DocumentSink,
        writer: &mut DocumentWriter<'_>,
    ) -> Result<(), FormatError> {
        let part = writer.take();
        sink.write(part.as_bytes())
            .await
            .map_err(FormatError::Write)
    }
}
