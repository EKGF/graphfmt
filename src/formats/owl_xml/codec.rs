//! [`OwlXmlSyntax`] — reads and writes the XML syntax with owl-xml-codec.

use {
    super::{error::unreadable, generated::OwlApiSignature},
    crate::{
        DocumentBase,
        FormatBudget,
        FormatError,
        Omissions,
        SourceError,
        SourceRemark,
        Syntax,
        formats::ontology::{
            Item,
            OntologyFormatter,
            OntologyReader,
            OntologySyntax,
            OntologyWriter,
        },
    },
    iri_namespace::{NameSyntax, PrefixLabel, StandardPrefix},
    owl_canonical_form::OntologyPart,
    owl_xml_codec::{
        Comment,
        CommentPlace,
        Error,
        EventComments,
        OntologyEvent,
        OwlXmlReader,
        OwlXmlWriter,
    },
    rdf_structural_model::DocumentPosition,
    std::{io, num::NonZeroUsize, ops::ControlFlow},
    tokio::io::{AsyncRead, AsyncWrite},
};

/// Formats an ontology in the XML syntax.
pub(crate) type OwlXmlFormatter = OntologyFormatter<OwlXmlSyntax>;

/// The XML syntax of OWL 2.
pub(crate) struct OwlXmlSyntax;

/// Reads a document. The codec has no event for the end of the ontology, but
/// comments can stand above it.
pub(crate) struct OwlXmlSource<R> {
    reader:    OwlXmlReader<R>,
    has_ended: bool,
}

impl OwlXmlSyntax {
    /// The most characters of a line, if its axiom can be opened.
    const LINE_WIDTH: NonZeroUsize = NonZeroUsize::new(120).unwrap();
}

impl OntologySyntax for OwlXmlSyntax {
    type Ahead = ();
    type Generated = OwlApiSignature;
    type Reader<R: AsyncRead + Unpin + Send> = OwlXmlSource<R>;
    type Shape = ();
    type Writer<W: AsyncWrite + Unpin + Send> = OwlXmlWriter<W>;

    const HAS_HEADER_FIRST: bool = true;
    const OPENING: &'static str =
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
    const STANDARD: &'static [StandardPrefix] =
        StandardPrefix::of(NameSyntax::OwlXml);
    const SYNTAX: Syntax = Syntax::OwlXml;

    fn reader<R: AsyncRead + Unpin + Send>(
        source: R,
        budget: &FormatBudget,
        base: Option<&DocumentBase>,
        keeps_comments: bool,
        (): (),
    ) -> Self::Reader<R> {
        let reader = budget
            .owl_xml_reader(source, base)
            // The first one is an error.
            .with_owl_api_readings(|_| ControlFlow::Break(()));
        let reader = if keeps_comments {
            reader.with_comments(budget.comment_bytes())
        } else {
            reader
        };
        OwlXmlSource { reader, has_ended: false }
    }

    fn writer<W: AsyncWrite + Unpin + Send>(
        sink: W,
        budget: &FormatBudget,
        (): &(),
    ) -> Self::Writer<W> {
        budget
            .owl_xml_writer(sink)
            .with_line_width(Self::LINE_WIDTH)
            .with_plain_strings()
    }

    fn unreadable(error: io::Error) -> SourceError {
        Error::Io(error.into()).into()
    }
}

impl<R: AsyncRead + Unpin + Send> OntologyReader for OwlXmlSource<R> {
    async fn next(
        &mut self,
    ) -> Result<Option<(Item, DocumentPosition)>, FormatError> {
        if self.has_ended {
            return Ok(None);
        }
        let event =
            self.reader.next_event().await.map_err(|error| {
                unreadable(error, self.reader.error_position())
            })?;
        let position = self
            .reader
            .event_position()
            .unwrap_or(DocumentPosition::START);
        self.has_ended = event.is_none();
        Ok(Some((
            event.map_or(Item::End, Item::from),
            position,
        )))
    }

    fn take_comments(&mut self) -> Vec<(CommentPlace, Comment)> {
        self.reader.take_comments()
    }

    fn comments(&self) -> u64 { self.reader.comments().count() }

    /// The processing instructions, and the comments in the document type.
    fn lost(&self) -> Omissions {
        let comments = self.reader.doctype_comments();
        let instructions = self.reader.instructions();
        let first = [comments.first(), instructions.first()]
            .into_iter()
            .flatten()
            .min_by_key(|it| it.byte_offset());
        Omissions::new(comments.count(), instructions.count(), first)
    }

    fn remarks(&self) -> Vec<SourceRemark> {
        let (encoding, declared) = (
            self.reader.encoding(),
            self.reader.declared_encoding(),
        );
        SourceRemark::of_encoding(encoding, declared)
            .into_iter()
            .collect()
    }
}

impl<W: AsyncWrite + Unpin + Send> OntologyWriter for OwlXmlWriter<W> {
    async fn write(
        &mut self,
        item: Item,
        comments: EventComments<'_>,
    ) -> Result<(), FormatError> {
        let event = match item {
            Item::Prefix { name, namespace } => {
                let name = PrefixLabel::try_new(name)
                    .expect("only a valid prefix is chosen");
                OntologyEvent::Prefix { name, iri: namespace }
            },
            Item::Part(OntologyPart::Header(id)) => OntologyEvent::Ontology(id),
            Item::Part(OntologyPart::Import(iri)) => OntologyEvent::Import(iri),
            Item::Part(OntologyPart::Annotation(it)) => {
                OntologyEvent::OntologyAnnotation(it)
            },
            Item::Part(OntologyPart::Axiom(axiom)) => {
                OntologyEvent::Axiom(axiom)
            },
            Item::End => {
                // bounded: the comments of one part. The reader puts none
                // beside the end.
                let above: Vec<_> = comments.on_own_lines().cloned().collect();
                Self::write_comments(self, &above).await?;
                self.finish().await?;
                return Ok(());
            },
        };
        self.write_commented(&event, comments).await?;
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

impl From<OntologyEvent> for Item {
    fn from(event: OntologyEvent) -> Self {
        Self::Part(match event {
            OntologyEvent::Prefix { name, iri } => {
                let name = name.as_str().to_owned();
                return Self::Prefix { name, namespace: iri };
            },
            OntologyEvent::Ontology(id) => OntologyPart::Header(id),
            OntologyEvent::Import(iri) => OntologyPart::Import(iri),
            OntologyEvent::OntologyAnnotation(it) => {
                OntologyPart::Annotation(it)
            },
            OntologyEvent::Axiom(axiom) => OntologyPart::Axiom(axiom),
        })
    }
}
