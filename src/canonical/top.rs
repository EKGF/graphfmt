//! [`Top`] — what comes before the header.

use {
    crate::{FormatError, Syntax},
    rdf_canonical_form::Comment,
    rdf_turtle_codec::StartComments,
    rdf_xml_codec::{Form1StartComments, Form1Writer},
};

/// Writes the comments at the top of a document in any syntax.
pub(super) enum Top {
    Turtle(StartComments),
    RdfXml(Form1StartComments),
}

impl Top {
    pub(super) const fn new(syntax: Syntax) -> Self {
        match syntax {
            Syntax::Turtle => Self::Turtle(StartComments::new()),
            Syntax::RdfXml => Self::RdfXml(Form1StartComments::new()),
        }
    }

    /// What comes before the first comment.
    pub(super) const fn begin(&self) -> &'static str {
        match self {
            Self::Turtle(_) => "",
            Self::RdfXml(_) => Form1Writer::DECLARATION,
        }
    }

    pub(super) fn add(
        &mut self,
        comment: &Comment,
    ) -> Result<String, FormatError> {
        Ok(match self {
            Self::Turtle(top) => top.add(comment),
            Self::RdfXml(top) => top.add(comment)?,
        })
    }

    /// The comments of prefixes that the document does not declare. Only
    /// Turtle has comments of prefixes.
    pub(super) fn add_unused(&mut self, comments: &[Comment]) -> String {
        match self {
            Self::Turtle(top) => top.add_unused(comments),
            Self::RdfXml(_) => String::new(),
        }
    }

    /// What comes between the last comment and the `header`.
    pub(super) const fn end(
        &self,
        header: &str,
        has_body: bool,
    ) -> &'static str {
        match self {
            Self::Turtle(top) => top.end(header, has_body),
            Self::RdfXml(top) => top.end(),
        }
    }
}
