//! [`JsonLdSource`] — reads JSON-LD as a graph.

use {
    super::{
        super::{
            error::unresolved,
            formatter::JsonLdFormatter,
            tokens::Tokens,
            unmapped::UnmappedSearch,
        },
        context_first::{ContextFirst, Move},
        copies::{Copies, Refused},
        outline::Outline,
        second_look::{Clue, SecondLook},
        shared::Shared,
    },
    crate::{
        DocumentBase,
        DocumentGraph,
        FormatBudget,
        FormatError,
        Omissions,
        ProjectPrefixes,
        SourceRemark,
        formats::{ReadSettings, Reader, reader::PlacedGraph, store::Store},
    },
    iri_namespace::{PrefixBinding, PrefixLabel},
    iri_rfc3987::IriRef,
    rdf_canonical_form::{Comment, DocumentPlace},
    rdf_jsonld_codec::{
        DataLoss,
        DecodeError,
        JsonLdReader,
        LossKind,
        ReadLimits,
        ResourceLimit,
    },
    rdf_structural_model::{DatasetItem, DocumentPosition, GraphName},
    sort_governor::SorterHandle,
    std::path::PathBuf,
    tokio::io::AsyncRead,
};

/// Reads the statements of a JSON-LD document. All that the document says has
/// to be in them, or it is refused: JSON-LD itself drops a name that the
/// context does not know, and more.
pub(crate) struct JsonLdSource {
    document: Shared,
    moved:    Option<Move>,
    reader:   JsonLdReader<ContextFirst, Copies>,
    refused:  Refused,
    base:     Option<DocumentBase>,
    budget:   FormatBudget,
    project:  ProjectPrefixes,
    sorter:   SorterHandle,
    scratch:  PathBuf,
}

impl JsonLdSource {
    /// A shorter document is read in one piece anyway.
    const LONG: u64 = 1024 * 1024;

    pub(in crate::formats) async fn open(
        source: impl AsyncRead + Unpin + Send,
        settings: ReadSettings<'_>,
    ) -> Result<Self, FormatError> {
        let ReadSettings { budget, base, project, sorter, scratch, .. } =
            settings;
        let store = Store::filled(scratch, source, |error| {
            DecodeError::Io(error).into()
        })
        .await?;
        let is_long = store.len() > Self::LONG;
        let document = Shared::new(store).await?;
        let mut moved = None;
        if settings.needs_keyword || is_long {
            let tokens = Tokens::new(document.read().await?, budget);
            let outline = Outline::read(tokens).await?;
            if settings.needs_keyword && !outline.has_keyword {
                return Err(FormatError::NoJsonLd);
            }
            if let Some(late) = outline.late {
                moved = Move::read(&document, late).await?;
            }
        }
        let (reader, refused) = Self::start(
            &document,
            moved.as_ref(),
            settings,
            DataLoss::Refuse,
        )
        .await?;
        Ok(Self {
            document,
            moved,
            reader,
            refused,
            base: base.cloned(),
            budget: *budget,
            project: project.clone(),
            sorter: sorter.clone(),
            scratch: scratch.to_owned(),
        })
    }

    async fn start(
        document: &Shared,
        moved: Option<&Move>,
        settings: ReadSettings<'_>,
        data_loss: DataLoss,
    ) -> Result<(JsonLdReader<ContextFirst, Copies>, Refused), FormatError>
    {
        let ReadSettings { budget, base, project, .. } = settings;
        let options = budget.json_ld_reader(base, data_loss);
        let source = ContextFirst::new(document.read().await?, moved.cloned());
        let copies = Copies::new(project, *budget);
        let (resolver, refused) = copies.into_resolver();
        let reader = JsonLdReader::with_resolver(source, options, resolver);
        let reader = reader.map_err(|error| {
            FormatError::Read { error: error.into(), position: None }
        })?;
        Ok((reader, refused))
    }

    fn settings(&self) -> ReadSettings<'_> {
        ReadSettings {
            length:        None,
            budget:        &self.budget,
            comments:      crate::Comments::Remove,
            base:          self.base.as_ref(),
            project:       &self.project,
            sorter:        &self.sorter,
            scratch:       &self.scratch,
            needs_keyword: false,
        }
    }

    fn origin(&self, position: DocumentPosition) -> DocumentPosition {
        match &self.moved {
            Some(moved) => moved.origin(position),
            None => position,
        }
    }

    /// The error with all that a person needs to repair the document.
    async fn explain(&mut self, error: DecodeError) -> FormatError {
        let position = self.reader.error_position();
        let mut position = position.map(|it| self.origin(it));
        match self.look_again(&error, &mut position).await {
            Ok(Some(better)) | Err(better) => better,
            Ok(None) => FormatError::Read { error: error.into(), position },
        }
    }

    async fn look_again(
        &mut self,
        error: &DecodeError,
        place: &mut Option<DocumentPosition>,
    ) -> Result<Option<FormatError>, FormatError> {
        let position = *place;
        match error {
            DecodeError::ContextLoad { .. } => {
                let Some(refused) = self.refused.take() else {
                    return Ok(None);
                };
                let look = self.second_look();
                let place = look.context(&refused.iri).await?.or(position);
                Ok(Some(FormatError::Context {
                    error:    refused,
                    position: place,
                }))
            },
            DecodeError::DataLoss(lost)
                if lost.kind() == LossKind::UnmappedMember =>
            {
                let (names, first) = self.unmapped().await?.finish();
                let first = first.map(|it| self.origin(it));
                let position = first.or(position);
                Ok(Some(FormatError::UnmappedNames {
                    names,
                    position,
                }))
            },
            DecodeError::DataLoss(lost)
                if lost.kind() == LossKind::RepeatedMember =>
            {
                // The formatter tells where the second one is.
                let formatter = JsonLdFormatter::new(
                    self.sorter.clone(),
                    self.scratch.clone(),
                    self.budget,
                );
                let checked = formatter.check(self.document.read().await?);
                Box::pin(checked).await.map(|()| None)
            },
            // It is the order that matters only for a long graph.
            DecodeError::StreamingOrder { .. } => {
                let limit = ReadLimits::default().max_item_bytes();
                let limit = ResourceLimit::ItemBytes { limit };
                let error = DecodeError::ResourceLimit(limit).into();
                Ok(Some(FormatError::Read { error, position }))
            },
            // The reader tells only where it stopped: at the end of an item.
            DecodeError::DataLoss(_) | DecodeError::Syntax(_) => {
                let Some(clue) = Clue::of(error) else {
                    return Ok(None);
                };
                if let Some(end) = position {
                    *place = self.second_look().inside(clue, end).await?;
                }
                if let Some(iri) = unresolved(error) &&
                    self.base.is_some()
                {
                    let (iri, position) = (iri.to_owned(), *place);
                    return Ok(Some(FormatError::NoBase { iri, position }));
                }
                Ok(None)
            },
            _ => Ok(None),
        }
    }

    const fn second_look(&self) -> SecondLook<'_> {
        SecondLook {
            document: &self.document,
            budget:   &self.budget,
            base:     self.base.as_ref(),
        }
    }

    /// All names that the context does not know, up to the next error.
    async fn unmapped(&mut self) -> Result<UnmappedSearch, FormatError> {
        let mut names = UnmappedSearch::default();
        let (settings, moved) = (self.settings(), self.moved.as_ref());
        let started =
            Self::start(&self.document, moved, settings, DataLoss::Allow);
        let (mut reader, _) = started.await?;
        loop {
            let read = Box::pin(reader.next_quad()).await;
            while let Some(lost) = reader.next_loss() {
                if lost.kind() == LossKind::UnmappedMember {
                    names.add(lost.text(), lost.position());
                }
            }
            if !matches!(read, Ok(Some(_))) {
                break;
            }
        }
        if reader.unreported_losses() > 0 {
            names.and_more();
        }
        Ok(names)
    }
}

impl Reader for JsonLdSource {
    async fn next(&mut self) -> Result<Option<DatasetItem>, FormatError> {
        match Box::pin(self.reader.next_quad()).await {
            Ok(quad) => Ok(quad.map(DatasetItem::Quad)),
            Err(error) => Err(Box::pin(self.explain(error)).await),
        }
    }

    async fn graph(
        &mut self,
        graph: &GraphName,
    ) -> Result<PlacedGraph, FormatError> {
        let GraphName::BlankNode(node) = graph else {
            return Ok((DocumentGraph::from(graph), None));
        };
        if let Some(label) = self.reader.document_label(node) {
            return Ok((DocumentGraph::Named(format!("_:{label}")), None));
        }
        let place = self.second_look().nameless_graph().await?;
        Ok((DocumentGraph::Nameless, place))
    }

    fn take_comments(&mut self) -> Vec<(DocumentPlace, Comment)> { Vec::new() }

    fn omissions(&self) -> Omissions { Omissions::default() }

    fn remarks(&self) -> Vec<SourceRemark> {
        let Some(ignored) = self.reader.ignored_indexes() else {
            return Vec::new();
        };
        let first = ignored.first().map(|it| self.origin(it));
        match (ignored.count(), first) {
            (0, _) | (_, None) => Vec::new(),
            (count, Some(first)) => {
                vec![SourceRemark::IgnoredIndexes { count, first }]
            },
        }
    }

    fn prefixes(&self) -> Vec<PrefixBinding> {
        // bounded: by the reader, to what a context may have.
        self.reader
            .prefixes()
            .filter_map(|(label, namespace)| {
                // A term can have characters that no prefix has.
                let label = PrefixLabel::try_new(label.to_owned()).ok()?;
                let namespace = IriRef::parse_owned(namespace.to_owned());
                Some(PrefixBinding::new(label, namespace.ok()?))
            })
            .collect()
    }
}
