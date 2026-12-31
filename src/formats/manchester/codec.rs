//! [`ManchesterSyntax`] — reads and writes the Manchester syntax with
//! owl-manchester-codec.

use {
    super::{
        error::Unreadable,
        facets::{BareFacetNumbers, FacetQuotes},
        opening::Opening,
        source::ManchesterSource,
        wider::FoundForms,
    },
    crate::{
        DocumentBase,
        FormatBudget,
        FormatError,
        SourceError,
        Syntax,
        formats::ontology::{
            Item,
            LookAhead,
            OntologyFormatter,
            OntologySyntax,
            OntologyWriter,
            ShownNames,
        },
    },
    iri_namespace::{NameSyntax, StandardPrefix},
    owl_manchester_codec::{
        Comment,
        DeclarationFacts,
        DocumentEvent,
        EventComments,
        ManchesterWriter,
        ReadError,
    },
    std::{io, num::NonZeroUsize},
    tokio::io::{AsyncRead, AsyncWrite},
};

/// Formats an ontology in Manchester syntax.
pub(crate) type ManchesterFormatter = OntologyFormatter<ManchesterSyntax>;

/// The Manchester syntax of OWL 2.
pub(crate) struct ManchesterSyntax;

impl ManchesterSyntax {
    /// The most characters of a line, if its clause can be opened.
    const LINE_WIDTH: NonZeroUsize = NonZeroUsize::new(120).unwrap();
}

impl OntologySyntax for ManchesterSyntax {
    /// The object and data properties that the document declares.
    type Ahead = DeclarationFacts;
    /// The OWL API writes no comments of its own in this syntax.
    type Generated = ();
    type Reader<R: AsyncRead + Unpin + Send> = ManchesterSource<R>;
    type Shape = BareFacetNumbers;
    type Writer<W: AsyncWrite + Unpin + Send> = ManchesterWriter<W>;

    const HAS_FRAMES: bool = true;
    const LOOKS_AHEAD: LookAhead = LookAhead::Everything;
    const STANDARD: &'static [StandardPrefix] =
        StandardPrefix::of(NameSyntax::OwlManchester);
    const SYNTAX: Syntax = Syntax::OwlManchester;

    fn reader<R: AsyncRead + Unpin + Send>(
        source: R,
        budget: &FormatBudget,
        // It has no relative IRIs.
        _base: Option<&DocumentBase>,
        keeps_comments: bool,
        properties: DeclarationFacts,
    ) -> Self::Reader<R> {
        let forms = FoundForms::default();
        let found = forms.clone();
        let quotes = FacetQuotes::default();
        let numbers = quotes.clone();
        let reader = budget
            .manchester_reader(source)
            .with_owl_api_forms(move |it| found.add(&it))
            .with_facet_numbers(move |it| numbers.add(it))
            .with_declared_properties(
                budget.manchester_expressions(),
                None,
                properties,
            );
        ManchesterSource::new(
            if keeps_comments {
                reader.with_comments(budget.comment_bytes())
            } else {
                reader
            },
            forms,
            quotes,
            Self::writer(
                tokio::io::sink(),
                budget,
                &BareFacetNumbers::default(),
            ),
        )
    }

    async fn look_ahead<R: AsyncRead + Unpin + Send>(
        source: R,
        budget: &FormatBudget,
    ) -> Result<DeclarationFacts, FormatError> {
        let limit = NonZeroUsize::new(budget.name_bytes())
            .expect("the budget is not zero");
        // The forms that are refused are found when it is read again.
        let mut reader =
            budget.manchester_reader(source).with_owl_api_forms(|_| ());
        reader.declared_properties(limit).await.map_err(|failure| {
            let mut names = ShownNames::new(NameSyntax::OwlManchester, []);
            failure.into_error(&mut names)
        })
    }

    fn shape<R: AsyncRead + Unpin + Send>(
        reader: &Self::Reader<R>,
    ) -> BareFacetNumbers {
        reader.quotes().bare()
    }

    fn writer<W: AsyncWrite + Unpin + Send>(
        sink: W,
        budget: &FormatBudget,
        &BareFacetNumbers(is_bare): &BareFacetNumbers,
    ) -> Self::Writer<W> {
        let writer = budget
            .manchester_writer(sink)
            .with_line_width(Self::LINE_WIDTH)
            .with_short_numbers()
            .with_owl_api_forms()
            .with_commas_in_keys();
        if is_bare {
            writer.with_short_numbers_in_facets()
        } else {
            writer
        }
    }

    fn unreadable(error: io::Error) -> SourceError {
        ReadError::Io(error).into()
    }
}

impl<W: AsyncWrite + Unpin + Send> OntologyWriter for ManchesterWriter<W> {
    async fn write(
        &mut self,
        item: Item,
        comments: EventComments<'_>,
    ) -> Result<(), FormatError> {
        let mut event = DocumentEvent::from(item);
        if let DocumentEvent::Axiom(axiom) = &mut event {
            Opening(&*self).arrange(axiom);
        }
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
