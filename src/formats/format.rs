//! [`Format`] — the facts about a format.

use {
    super::{rdf_xml, rdfa, turtle},
    crate::Syntax,
};

/// The facts about a format on which the rest of the crate depends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Format {
    /// What messages call it.
    pub(crate) name:                &'static str,
    /// The extensions of its files, in lower case.
    pub(crate) extensions:          &'static [&'static str],
    /// Extensions that also stand for it, but that most files with another
    /// content have. The command takes such a file if it is named; an editor
    /// and a search in folders leave it alone.
    pub(crate) shared_extensions:   &'static [&'static str],
    /// The identifiers of its language in editors, for a document whose name
    /// does not tell. Leave out those that also stand for other content.
    pub(crate) languages:           &'static [&'static str],
    /// How a comment is marked, if there are comments.
    pub(crate) comments:            Option<CommentMarks>,
    /// Whether a comment can be on the declaration of a prefix.
    pub(crate) has_prefix_comments: bool,
    /// Where names have a prefix, if there are prefixes.
    pub(crate) prefixes:            Option<PrefixUse>,
    /// What happens to relative IRIs.
    pub(crate) relative_iris:       RelativeIris,
    /// Whether it can hold graphs beside the default graph. No format says
    /// so yet: the ordering stage does not keep graphs apart.
    pub(crate) has_named_graphs:    bool,
    /// Whether graphfmt can write it, and not only read it.
    pub(crate) is_writable:         bool,
    /// Whether an editor offers to convert it, and to convert to it if it is
    /// writable.
    pub(crate) conversions:         Conversions,
}

/// Whether a document in a format can become one in another format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Conversions {
    Offered,
    /// The format holds more than RDF, and is only formatted. No format says
    /// so yet.
    #[cfg_attr(not(test), expect(dead_code, reason = "Notation3 comes"))]
    None,
}

/// How a comment is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CommentMarks {
    /// From a `#` to the end of the line.
    Hash,
    /// Between `<!--` and `-->`. It cannot have `--` in it.
    Xml,
}

/// Where names have a prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrefixUse {
    /// Any IRI can have one, and none needs one.
    Terms,
    /// Each property and the type of a subject is the name of an XML element,
    /// which needs one. Nothing else has one.
    Elements,
}

/// What happens to relative IRIs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RelativeIris {
    /// They stay as they are, so the address of the document has no use.
    Kept,
    /// They are resolved against the address of the document, or against a
    /// base in it. Without either they are errors.
    Resolved,
}

impl Format {
    /// Whether an editor offers to convert it to another format.
    #[cfg(feature = "lsp")]
    pub(crate) const fn is_convertible(&self) -> bool {
        matches!(self.conversions, Conversions::Offered)
    }

    /// Whether an editor offers to convert another format to it.
    #[cfg(feature = "lsp")]
    pub(crate) const fn is_target(&self) -> bool {
        self.is_convertible() && self.is_writable
    }

    /// Whether the address of the document counts.
    pub(crate) const fn takes_base(&self) -> bool {
        matches!(self.relative_iris, RelativeIris::Resolved)
    }
}

impl Syntax {
    /// The facts about this format.
    pub(crate) const fn format(self) -> &'static Format {
        match self {
            Self::Turtle => &turtle::FORMAT,
            Self::RdfXml => &rdf_xml::FORMAT,
            Self::Html => &rdfa::HTML,
            Self::Xhtml => &rdfa::XHTML,
        }
    }
}
