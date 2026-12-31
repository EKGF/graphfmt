//! [`OntologySyntax`] — what one syntax of OWL 2 does in its own way.

use {
    super::entry::Item,
    crate::{
        DocumentBase,
        FormatBudget,
        FormatError,
        LeftOutComments,
        Omissions,
        RelativeIris,
        SourceError,
        SourceRemark,
        Syntax,
    },
    iri_namespace::StandardPrefix,
    owl_canonical_form::OntologyPart,
    owl_structural_model::{Comment, CommentPlace, EventComments},
    rdf_structural_model::DocumentPosition,
    std::io,
    tokio::io::{AsyncRead, AsyncWrite},
};

/// What of a document has to be read before the reader starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LookAhead {
    Never,
    /// All of it.
    Everything,
    /// At most this many bytes at the end. That is for what other programs
    /// write there: in the new document there is nothing to look for.
    End(u64),
}

/// A syntax of OWL 2, with its reader and its writer.
pub(crate) trait OntologySyntax {
    const SYNTAX: Syntax;
    /// What a document starts with, before everything else.
    const OPENING: &'static str = "";
    /// Whether the header of the ontology comes before the prefixes.
    const HAS_HEADER_FIRST: bool = false;
    /// The prefixes that every document has without declaring them.
    const STANDARD: &'static [StandardPrefix];

    /// Whether the axioms about a name are in frames, and the start of a frame
    /// declares its name.
    const HAS_FRAMES: bool = false;
    /// What [`Self::look_ahead`] has to read of a document first.
    const LOOKS_AHEAD: LookAhead = LookAhead::Never;

    /// What the reader has to know of the whole document before it starts.
    type Ahead: Default + Send;
    type Generated: GeneratedComments;
    /// What a document has that is no part of its ontology, and that the new
    /// one has to have too.
    type Shape: Default + PartialEq + Send;
    type Reader<R: AsyncRead + Unpin + Send>: OntologyReader;
    type Writer<W: AsyncWrite + Unpin + Send>: OntologyWriter;

    /// Read `source`. Anonymous individuals have the scope that the ordering
    /// stage gives them, so that a new document can be compared with what was
    /// written. Relative IRIs are resolved against `base`, if the syntax has
    /// any. `ahead` is what [`Self::look_ahead`] found.
    fn reader<R: AsyncRead + Unpin + Send>(
        source: R,
        budget: &FormatBudget,
        base: Option<&DocumentBase>,
        keeps_comments: bool,
        ahead: Self::Ahead,
    ) -> Self::Reader<R>;

    /// What the reader has to know, if the caller says it. Then nothing has to
    /// be read for it.
    fn chosen(_relative_iris: Option<RelativeIris>) -> Option<Self::Ahead> {
        None
    }

    /// Read `source` for what the reader has to know. It has as much of the
    /// document as [`Self::LOOKS_AHEAD`] says.
    fn look_ahead<R: AsyncRead + Unpin + Send>(
        _source: R,
        _budget: &FormatBudget,
    ) -> impl Future<Output = Result<Self::Ahead, FormatError>> + Send {
        async { Ok(Self::Ahead::default()) }
    }

    /// What `reader`, which is at its end, found.
    fn shape<R: AsyncRead + Unpin + Send>(
        _reader: &Self::Reader<R>,
    ) -> Self::Shape {
        Self::Shape::default()
    }

    fn writer<W: AsyncWrite + Unpin + Send>(
        sink: W,
        budget: &FormatBudget,
        shape: &Self::Shape,
    ) -> Self::Writer<W>;

    /// The error of a document that cannot be read.
    fn unreadable(error: io::Error) -> SourceError;
}

/// Reads the prefixes and the parts of a document one by one.
pub(crate) trait OntologyReader: Send {
    /// The next one, with its place in the source. The last is [`Item::End`].
    fn next(
        &mut self,
    ) -> impl Future<
        Output = Result<Option<(Item, DocumentPosition)>, FormatError>,
    > + Send;

    /// The comments that were read since the last call. Their places count
    /// what [`Self::next`] returned.
    fn take_comments(&mut self) -> Vec<(CommentPlace, Comment)>;

    /// The number of comments that were read, kept or not.
    fn comments(&self) -> u64;

    /// What the document has that is never kept, although a person may have
    /// written it.
    fn lost(&self) -> Omissions { Omissions::default() }

    /// What a person should know about the document, after its last entry.
    // bounded: one for each kind.
    fn remarks(&self) -> Vec<SourceRemark> { Vec::new() }

    /// Whether `part` is a frame that hides its name from programs with the
    /// OWL API, unless the document has another frame for the name.
    fn hides_its_name(&self, _part: &OntologyPart) -> bool { false }
}

/// Writes the prefixes and the parts of a document one by one.
pub(crate) trait OntologyWriter: Send {
    fn write(
        &mut self,
        item: Item,
        comments: EventComments<'_>,
    ) -> impl Future<Output = Result<(), FormatError>> + Send;

    fn write_empty_line(
        &mut self,
    ) -> impl Future<Output = Result<(), FormatError>> + Send;

    /// Write comments that belong to no part.
    fn write_comments(
        &mut self,
        comments: &[Comment],
    ) -> impl Future<Output = Result<(), FormatError>> + Send;
}

/// Recognizes comments that a program wrote.
pub(crate) trait GeneratedComments: Default + Send {
    /// Leave them out of the comments above one part.
    fn sift(&mut self, comments: &mut Vec<Comment>);

    /// Leave them out of the comments below the ontology.
    fn sift_end(&mut self, _comments: &mut Vec<Comment>) {}

    /// Those that were left out.
    fn left_out(&self) -> LeftOutComments;
}

/// For a syntax without such comments.
impl GeneratedComments for () {
    fn sift(&mut self, _comments: &mut Vec<Comment>) {}

    fn left_out(&self) -> LeftOutComments { LeftOutComments::NONE }
}
