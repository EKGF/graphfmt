//! [`Writer`] — canonical form 1 in any syntax.

use {
    crate::{FormatError, Syntax},
    iri_namespace::PrefixMap,
    rdf_canonical_form::{Comment, SubjectTree},
    rdf_turtle_codec::{DocumentWriter, PrefixComments, RdfVersion},
    rdf_xml_codec::Form1Writer,
};

/// Writes canonical form 1. The header is known last.
pub(super) enum Writer<'a> {
    Turtle(DocumentWriter<'a>),
    RdfXml(Form1Writer<'a>),
}

impl<'a> Writer<'a> {
    pub(super) fn new(
        syntax: Syntax,
        prefixes: &'a PrefixMap,
        version: RdfVersion,
    ) -> Result<Self, FormatError> {
        Ok(match syntax {
            Syntax::Turtle => {
                Self::Turtle(DocumentWriter::new(prefixes, version))
            },
            Syntax::RdfXml => Self::RdfXml(Form1Writer::new(prefixes)?),
        })
    }

    pub(super) fn subject(
        &mut self,
        tree: &SubjectTree,
    ) -> Result<(), FormatError> {
        match self {
            Self::Turtle(writer) => writer.subject(tree)?,
            Self::RdfXml(writer) => writer.subject(tree)?,
        }
        Ok(())
    }

    pub(super) fn comment_at_end(
        &mut self,
        comment: &Comment,
    ) -> Result<(), FormatError> {
        match self {
            Self::Turtle(writer) => writer.comment_at_end(comment),
            Self::RdfXml(writer) => writer.comment_at_end(comment)?,
        }
        Ok(())
    }

    /// How many comments were written.
    pub(super) const fn comments(&self) -> u64 {
        match self {
            Self::Turtle(writer) => writer.comments(),
            Self::RdfXml(writer) => writer.comments(),
        }
    }

    /// Take the comments of the prefixes that the document does not declare.
    pub(super) fn unused(&self, comments: &mut PrefixComments) -> Vec<Comment> {
        match self {
            Self::Turtle(writer) => comments.take_unused(writer),
            Self::RdfXml(_) => Vec::new(),
        }
    }

    pub(super) fn end(&mut self) {
        match self {
            Self::Turtle(_) => {},
            Self::RdfXml(writer) => writer.end(),
        }
    }

    pub(super) const fn is_full(&self) -> bool {
        match self {
            Self::Turtle(writer) => writer.is_full(),
            Self::RdfXml(writer) => writer.is_full(),
        }
    }

    pub(super) fn take(&mut self) -> String {
        match self {
            Self::Turtle(writer) => writer.take(),
            Self::RdfXml(writer) => writer.take(),
        }
    }

    /// What follows the comments at the top.
    pub(super) fn header(
        &mut self,
        comments: &PrefixComments,
    ) -> Result<String, FormatError> {
        Ok(match self {
            Self::Turtle(writer) => writer.header_with_comments(None, comments),
            Self::RdfXml(writer) => writer.root()?,
        })
    }

    /// Whether the document has names with the prefix `label`, which was
    /// chosen for it.
    pub(super) fn uses(&self, label: &str) -> bool {
        match self {
            // Only for terms are prefixes generated, and Turtle abbreviates
            // every term.
            Self::Turtle(_) => true,
            Self::RdfXml(writer) => {
                writer.used_prefixes().any(|(used, _)| used == label)
            },
        }
    }
}
