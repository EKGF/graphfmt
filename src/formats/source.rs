//! [`Source`] — the reader of any format.

use {
    super::{ReadSettings, Reader, rdf_xml, turtle},
    crate::{FormatError, Omissions, Syntax},
    iri_namespace::PrefixBinding,
    rdf_canonical_form::{Comment, DocumentPlace},
    rdf_structural_model::DatasetItem,
    rdf_turtle_codec::TurtleReader,
    rdf_xml_codec::RdfXmlReader,
    tokio::io::AsyncRead,
};

/// The reader of any format.
pub(crate) enum Source<R> {
    Turtle(Box<TurtleReader<R>>),
    RdfXml(Box<RdfXmlReader<R>>),
}

/// The same for the reader of each format.
macro_rules! each {
    ($source:expr, $reader:ident => $do:expr) => {
        match $source {
            Source::Turtle($reader) => $do,
            Source::RdfXml($reader) => $do,
        }
    };
}

impl<R: AsyncRead + Unpin + Send> Source<R> {
    pub(crate) fn open(
        source: R,
        syntax: Syntax,
        settings: ReadSettings<'_>,
    ) -> Self {
        match syntax {
            Syntax::Turtle => {
                Self::Turtle(Box::new(turtle::open(source, settings)))
            },
            Syntax::RdfXml => {
                Self::RdfXml(Box::new(rdf_xml::open(source, settings)))
            },
        }
    }
}

impl<R: AsyncRead + Unpin + Send> Reader for Source<R> {
    async fn next(&mut self) -> Result<Option<DatasetItem>, FormatError> {
        each!(self, reader => Reader::next(&mut **reader).await)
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

    fn prefixes(&self) -> Vec<PrefixBinding> {
        each!(self, reader => Reader::prefixes(&**reader))
    }
}
