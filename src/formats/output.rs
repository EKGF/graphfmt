//! [`Output`] — the writer of any format.

use {
    super::{Writer, jsonld::JsonLdWriter},
    crate::{FormatError, Syntax},
    iri_namespace::PrefixMap,
    rdf_canonical_form::{Comment, GraphBlock, SubjectTree},
    rdf_jsonld_codec::IriSchemes,
    rdf_turtle_codec::{DocumentWriter, PrefixComments, RdfVersion},
    rdf_xml_codec::Form1Writer,
};

/// The writer of any format in which subjects stand together.
pub(crate) enum Output<'a> {
    /// Turtle or TriG.
    Turtle(DocumentWriter<'a>),
    RdfXml(Form1Writer<'a>),
    JsonLd(JsonLdWriter),
}

/// The same for the writer of each format.
macro_rules! each {
    ($output:expr, $writer:ident => $do:expr) => {
        match $output {
            Output::Turtle($writer) => $do,
            Output::RdfXml($writer) => $do,
            Output::JsonLd($writer) => $do,
        }
    };
}

impl<'a> Output<'a> {
    /// A writer for a document that may use `prefixes`, and that needs
    /// `version` of RDF. The IRIs in it have the `schemes`, which only JSON-LD
    /// asks for.
    pub(crate) fn open(
        syntax: Syntax,
        prefixes: &'a PrefixMap,
        version: RdfVersion,
        schemes: &IriSchemes,
    ) -> Result<Self, FormatError> {
        Ok(match syntax {
            Syntax::Turtle | Syntax::TriG => {
                Self::Turtle(DocumentWriter::new(prefixes, version))
            },
            Syntax::RdfXml => Self::RdfXml(Form1Writer::new(prefixes)?),
            Syntax::JsonLd => {
                Self::JsonLd(JsonLdWriter::new(prefixes, schemes))
            },
            Syntax::N3 |
            Syntax::OwlFunctional |
            Syntax::OwlXml |
            Syntax::OwlManchester => {
                return Err(FormatError::unconvertible(syntax))
            },
            Syntax::NTriples | Syntax::NQuads => {
                unreachable!("`LinesWriter` writes lines")
            },
            Syntax::Html | Syntax::Xhtml => {
                return Err(FormatError::ReadOnly(syntax));
            },
        })
    }
}

impl Writer for Output<'_> {
    fn subject(&mut self, tree: &SubjectTree) -> Result<(), FormatError> {
        each!(self, writer => Writer::subject(writer, tree))
    }

    fn begin_graph(&mut self, graph: &GraphBlock) -> Result<(), FormatError> {
        each!(self, writer => Writer::begin_graph(writer, graph))
    }

    fn end_graph(&mut self, graph: &GraphBlock) -> Result<(), FormatError> {
        each!(self, writer => Writer::end_graph(writer, graph))
    }

    fn comment_at_end(&mut self, comment: &Comment) -> Result<(), FormatError> {
        each!(self, writer => Writer::comment_at_end(writer, comment))
    }

    fn comments(&self) -> u64 {
        each!(self, writer => Writer::comments(writer))
    }

    fn unused(&self, comments: &mut PrefixComments) -> Vec<Comment> {
        each!(self, writer => Writer::unused(writer, comments))
    }

    fn end(&mut self) { each!(self, writer => Writer::end(writer)) }

    fn is_full(&self) -> bool { each!(self, writer => Writer::is_full(writer)) }

    fn take(&mut self) -> String { each!(self, writer => Writer::take(writer)) }

    fn header(
        &mut self,
        comments: &PrefixComments,
    ) -> Result<String, FormatError> {
        each!(self, writer => Writer::header(writer, comments))
    }

    fn uses(&self, label: &str) -> bool {
        each!(self, writer => Writer::uses(writer, label))
    }
}
