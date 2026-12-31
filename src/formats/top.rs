//! [`Top`] — what comes before the header, in any format.

use {
    super::jsonld::NoComments,
    crate::{FormatError, Syntax},
    rdf_canonical_form::Comment,
    rdf_turtle_codec::StartComments,
    rdf_xml_codec::Form1StartComments,
};

/// Writes what comes before the header in one format.
pub(crate) trait TopWriter {
    /// What comes before the first comment.
    fn begin(&self) -> &'static str { "" }

    fn add(&mut self, comment: &Comment) -> Result<String, FormatError>;

    /// The comments of prefixes that the document does not declare. A format
    /// without comments on prefixes gets none.
    fn add_unused(&mut self, _comments: &[Comment]) -> String { String::new() }

    /// What comes between the last comment and the `header`.
    fn end(&self, header: &str, has_body: bool) -> &'static str;
}

/// Writes the comments at the top of a document in any format.
pub(crate) enum Top {
    /// Every format whose comments start with `#`.
    Turtle(StartComments),
    RdfXml(Form1StartComments),
    JsonLd(NoComments),
}

/// The same for each format.
macro_rules! each {
    ($top:expr, $writer:ident => $do:expr) => {
        match $top {
            Top::Turtle($writer) => $do,
            Top::RdfXml($writer) => $do,
            Top::JsonLd($writer) => $do,
        }
    };
}

impl Top {
    /// `None` for a format that is only read.
    pub(crate) const fn new(syntax: Syntax) -> Option<Self> {
        match syntax {
            Syntax::Turtle |
            Syntax::TriG |
            Syntax::NTriples |
            Syntax::NQuads => Some(Self::Turtle(StartComments::new())),
            Syntax::RdfXml => Some(Self::RdfXml(Form1StartComments::new())),
            Syntax::JsonLd => Some(Self::JsonLd(NoComments)),
            Syntax::N3 |
            Syntax::OwlFunctional |
            Syntax::OwlXml |
            Syntax::OwlManchester |
            Syntax::OwlJson |
            Syntax::Html |
            Syntax::Xhtml => None,
        }
    }
}

impl TopWriter for Top {
    fn begin(&self) -> &'static str {
        each!(self, writer => TopWriter::begin(writer))
    }

    fn add(&mut self, comment: &Comment) -> Result<String, FormatError> {
        each!(self, writer => TopWriter::add(writer, comment))
    }

    fn add_unused(&mut self, comments: &[Comment]) -> String {
        each!(self, writer => TopWriter::add_unused(writer, comments))
    }

    fn end(&self, header: &str, has_body: bool) -> &'static str {
        each!(self, writer => TopWriter::end(writer, header, has_body))
    }
}
