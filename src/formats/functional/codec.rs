//! [`FunctionalSyntax`] — reads and writes the functional-style syntax with
//! owl-functional-codec.

use {
    super::{error::unreadable, generated::OwlApiComments},
    crate::{
        DocumentBase,
        FormatBudget,
        FormatError,
        SourceError,
        Syntax,
        formats::ontology::{
            Item,
            OntologyFormatter,
            OntologyReader,
            OntologySyntax,
            OntologyWriter,
        },
    },
    iri_namespace::StandardPrefix,
    owl_canonical_form::OntologyPart,
    owl_functional_codec::{
        Comment,
        CommentPlace,
        Event,
        EventComments,
        FunctionalReader,
        FunctionalWriter,
        ReadError,
    },
    rdf_structural_model::DocumentPosition,
    std::{io, num::NonZeroUsize},
    tokio::io::{AsyncRead, AsyncWrite},
};

/// Formats an ontology in functional-style syntax.
pub(crate) type FunctionalFormatter = OntologyFormatter<FunctionalSyntax>;

/// The functional-style syntax of OWL 2.
pub(crate) struct FunctionalSyntax;

impl FunctionalSyntax {
    /// The most characters of a line, if its axiom can be opened.
    const LINE_WIDTH: NonZeroUsize = NonZeroUsize::new(120).unwrap();
}

impl OntologySyntax for FunctionalSyntax {
    type Ahead = ();
    type Generated = OwlApiComments;
    type Reader<R: AsyncRead + Unpin + Send> = FunctionalReader<R>;
    type Shape = ();
    type Writer<W: AsyncWrite + Unpin + Send> = FunctionalWriter<W>;

    const STANDARD: &'static [StandardPrefix] = &StandardPrefix::OWL2;
    const SYNTAX: Syntax = Syntax::OwlFunctional;

    fn reader<R: AsyncRead + Unpin + Send>(
        source: R,
        budget: &FormatBudget,
        // It has no relative IRIs.
        _base: Option<&DocumentBase>,
        keeps_comments: bool,
        (): (),
    ) -> Self::Reader<R> {
        let reader = budget.functional_reader(source);
        if keeps_comments {
            reader.with_comments(budget.comment_bytes())
        } else {
            reader
        }
    }

    fn writer<W: AsyncWrite + Unpin + Send>(
        sink: W,
        budget: &FormatBudget,
        (): &(),
    ) -> Self::Writer<W> {
        budget
            .functional_writer(sink)
            .with_line_width(Self::LINE_WIDTH)
    }

    fn unreadable(error: io::Error) -> SourceError {
        ReadError::Io(error).into()
    }
}

impl<R: AsyncRead + Unpin + Send> OntologyReader for FunctionalReader<R> {
    async fn next(
        &mut self,
    ) -> Result<Option<(Item, DocumentPosition)>, FormatError> {
        let event = self
            .next_event()
            .await
            .map_err(|error| unreadable(error, self.error_position()))?;
        let position = self.event_position().unwrap_or(DocumentPosition::START);
        Ok(event.map(|it| (Item::from(it), position)))
    }

    fn take_comments(&mut self) -> Vec<(CommentPlace, Comment)> {
        Self::take_comments(self)
    }

    fn comments(&self) -> u64 { Self::comments(self).count() }
}

impl<W: AsyncWrite + Unpin + Send> OntologyWriter for FunctionalWriter<W> {
    async fn write(
        &mut self,
        item: Item,
        comments: EventComments<'_>,
    ) -> Result<(), FormatError> {
        self.write_commented(&Event::from(item), comments).await?;
        Ok(())
    }

    async fn write_empty_line(&mut self) -> Result<(), FormatError> {
        Self::write_empty_line(self).await?;
        Ok(())
    }

    async fn write_comments(
        &mut self,
        comments: &[Comment],
    ) -> Result<(), FormatError> {
        Self::write_comments(self, comments).await?;
        Ok(())
    }
}

impl From<Event> for Item {
    fn from(event: Event) -> Self {
        Self::Part(match event {
            Event::Prefix { name, namespace } => {
                return Self::Prefix { name, namespace };
            },
            Event::End => return Self::End,
            Event::Ontology(id) => OntologyPart::Header(id),
            Event::Import(iri) => OntologyPart::Import(iri),
            Event::OntologyAnnotation(it) => OntologyPart::Annotation(it),
            Event::Axiom(axiom) => OntologyPart::Axiom(axiom),
        })
    }
}

impl From<Item> for Event {
    fn from(item: Item) -> Self {
        match item {
            Item::Prefix { name, namespace } => {
                Self::Prefix { name, namespace }
            },
            Item::End => Self::End,
            Item::Part(OntologyPart::Header(id)) => Self::Ontology(id),
            Item::Part(OntologyPart::Import(iri)) => Self::Import(iri),
            Item::Part(OntologyPart::Annotation(it)) => {
                Self::OntologyAnnotation(it)
            },
            Item::Part(OntologyPart::Axiom(axiom)) => Self::Axiom(axiom),
        }
    }
}
