//! [`OwlJsonSyntax`] — reads and writes OWL/JSON with owl-json-codec.

use {
    super::{shape::Shape, source::OwlJsonSource, target::OwlJsonTarget},
    crate::{
        DocumentBase,
        FormatBudget,
        SourceError,
        Syntax,
        formats::ontology::{OntologyFormatter, OntologySyntax},
    },
    iri_namespace::{NameSyntax, StandardPrefix},
    owl_json_codec::{OwlJsonWriter, ReadError},
    rdf_canonical_form::InvisibleCharacters,
    std::{io, num::NonZeroUsize},
    tokio::io::{AsyncRead, AsyncWrite},
};

/// Formats an ontology in OWL/JSON.
pub(crate) type OwlJsonFormatter = OntologyFormatter<OwlJsonSyntax>;

/// OWL/JSON.
pub(crate) struct OwlJsonSyntax;

impl OwlJsonSyntax {
    /// The most characters of a line, if its value can be opened.
    const LINE_WIDTH: NonZeroUsize = NonZeroUsize::new(120).unwrap();
}

impl OntologySyntax for OwlJsonSyntax {
    type Ahead = ();
    /// JSON has no comments.
    type Generated = ();
    type Reader<R: AsyncRead + Unpin + Send> = OwlJsonSource<R>;
    type Shape = Shape;
    type Writer<W: AsyncWrite + Unpin + Send> = OwlJsonTarget<W>;

    const STANDARD: &'static [StandardPrefix] =
        StandardPrefix::of(NameSyntax::OwlJson);
    const SYNTAX: Syntax = Syntax::OwlJson;

    fn reader<R: AsyncRead + Unpin + Send>(
        source: R,
        budget: &FormatBudget,
        // It has no relative IRIs.
        _base: Option<&DocumentBase>,
        _keeps_comments: bool,
        (): (),
    ) -> Self::Reader<R> {
        OwlJsonSource::new(budget.owl_json_reader(source))
    }

    fn shape<R: AsyncRead + Unpin + Send>(reader: &Self::Reader<R>) -> Shape {
        reader.shape().clone()
    }

    fn writer<W: AsyncWrite + Unpin + Send>(
        sink: W,
        // It has no limits: what it gets was read before.
        _budget: &FormatBudget,
        shape: &Shape,
    ) -> Self::Writer<W> {
        let writer = OwlJsonWriter::new(sink, shape.form)
            .with_line_width(Self::LINE_WIDTH)
            .with_full_addresses()
            .with_codes_for(InvisibleCharacters::contains);
        OwlJsonTarget::new(writer, shape.clone())
    }

    fn unreadable(error: io::Error) -> SourceError {
        ReadError::Io(error).into()
    }
}
