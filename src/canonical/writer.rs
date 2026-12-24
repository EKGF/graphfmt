//! [`Writer`] — canonical form 1 in any syntax.

use {
    crate::{FormatError, Syntax},
    iri_namespace::PrefixMap,
    rdf_canonical_form::SubjectTree,
    rdf_turtle_codec::{DocumentWriter, RdfVersion},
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

    pub(super) fn header(&self) -> Result<String, FormatError> {
        Ok(match self {
            Self::Turtle(writer) => writer.header(None),
            Self::RdfXml(writer) => writer.header()?,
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
