//! [`Source`] — the reader of any format.

use {
    super::{
        ReadSettings,
        Reader,
        SourceRemark,
        jsonld::JsonLdSource,
        lines::LinesReader,
        rdf_xml,
        rdfa::{Host, RdfaReader},
        reader::PlacedGraph,
        turtle,
    },
    crate::{FormatError, Omissions, Syntax},
    iri_namespace::PrefixBinding,
    rdf_canonical_form::{Comment, DocumentPlace},
    rdf_structural_model::{DatasetItem, GraphName},
    rdf_turtle_codec::{Syntax as TurtleSyntax, TurtleReader},
    rdf_xml_codec::RdfXmlReader,
    tokio::io::AsyncRead,
};

/// The reader of any format.
pub(crate) enum Source<R> {
    /// Turtle or TriG.
    Turtle(Box<TurtleReader<R>>),
    RdfXml(Box<RdfXmlReader<R>>),
    Lines(Box<LinesReader<R>>),
    Rdfa(Box<RdfaReader<R>>),
    JsonLd(Box<JsonLdSource>),
}

/// The same for the reader of each format.
macro_rules! each {
    ($source:expr, $reader:ident => $do:expr) => {
        match $source {
            Source::Turtle($reader) => $do,
            Source::RdfXml($reader) => $do,
            Source::Lines($reader) => $do,
            Source::Rdfa($reader) => $do,
            Source::JsonLd($reader) => $do,
        }
    };
}

impl<R: AsyncRead + Unpin + Send> Source<R> {
    pub(crate) async fn open(
        source: R,
        syntax: Syntax,
        settings: ReadSettings<'_>,
    ) -> Result<Self, FormatError> {
        Ok(match syntax {
            Syntax::Turtle => {
                let syntax = TurtleSyntax::Turtle;
                Self::Turtle(Box::new(turtle::open(source, syntax, settings)?))
            },
            Syntax::TriG => {
                let syntax = TurtleSyntax::TriG;
                Self::Turtle(Box::new(turtle::open(source, syntax, settings)?))
            },
            Syntax::RdfXml => {
                Self::RdfXml(Box::new(rdf_xml::open(source, settings)))
            },
            Syntax::NTriples | Syntax::NQuads => {
                let has_graphs = syntax.format().has_named_graphs;
                let lines = LinesReader::open(source, has_graphs, settings);
                Self::Lines(Box::new(lines))
            },
            Syntax::Html => Self::rdfa(source, Host::Html, settings),
            Syntax::Xhtml => Self::rdfa(source, Host::Xhtml, settings),
            Syntax::JsonLd => {
                let opened = JsonLdSource::open(source, settings);
                Self::JsonLd(Box::new(Box::pin(opened).await?))
            },
            Syntax::N3 |
            Syntax::OwlFunctional |
            Syntax::OwlXml |
            Syntax::OwlManchester => {
                return Err(FormatError::unconvertible(syntax))
            },
        })
    }

    fn rdfa(source: R, host: Host, settings: ReadSettings<'_>) -> Self {
        Self::Rdfa(Box::new(RdfaReader::open(source, host, settings)))
    }
}

impl<R: AsyncRead + Unpin + Send> Reader for Source<R> {
    async fn next(&mut self) -> Result<Option<DatasetItem>, FormatError> {
        each!(self, reader => Reader::next(&mut **reader).await)
    }

    async fn graph(
        &mut self,
        graph: &GraphName,
    ) -> Result<PlacedGraph, FormatError> {
        each!(self, reader => Reader::graph(&mut **reader, graph).await)
    }

    fn take_comments(&mut self) -> Vec<(DocumentPlace, Comment)> {
        each!(self, reader => Reader::take_comments(&mut **reader))
    }

    fn omissions(&self) -> Omissions {
        each!(self, reader => Reader::omissions(&**reader))
    }

    fn lost(&self) -> Omissions {
        each!(self, reader => Reader::lost(&**reader))
    }

    fn remarks(&self) -> Vec<SourceRemark> {
        each!(self, reader => Reader::remarks(&**reader))
    }

    fn prefixes(&self) -> Vec<PrefixBinding> {
        each!(self, reader => Reader::prefixes(&**reader))
    }
}
