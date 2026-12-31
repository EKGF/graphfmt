//! [`Format`] — the facts about a format.

use {
    super::{
        functional,
        jsonld,
        lines,
        manchester,
        n3,
        owl_json,
        owl_xml,
        rdf_xml,
        rdfa,
        trig,
        turtle,
    },
    crate::{FormatError, Syntax},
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
    /// How a document tells the base of its relative IRIs, as an example for
    /// messages. Without one, it has no relative IRIs or they stay as they
    /// are, and the address of the document has no use.
    pub(crate) base_example:        Option<&'static str>,
    /// Whether it can hold graphs beside the default graph. A document with
    /// one is refused for every other format.
    pub(crate) has_named_graphs:    bool,
    /// What stands together in it.
    pub(crate) unit:                Unit,
    /// Whether graphfmt can write it, and not only read it.
    pub(crate) is_writable:         bool,
    /// Whether it can become another format, and come from one if it is
    /// writable, and what its own layout is.
    pub(crate) conversions:         Conversions,
}

/// Whether a document in a format can become one in another format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Conversions {
    Offered,
    /// It can, but formatting it keeps the shape of the author.
    OwnLayout,
    /// The format holds more than RDF, and is only formatted.
    None,
}

/// What stands together in a format, in canonical form 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    /// A subject with all statements about it.
    Subject,
    /// One statement, on a line of its own. The lines are sorted.
    Line,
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

impl Format {
    /// Whether it can become another format. If not, it is more than a graph.
    pub(crate) const fn is_convertible(&self) -> bool {
        !matches!(self.conversions, Conversions::None)
    }

    /// Whether another format can become this one.
    pub(crate) const fn is_target(&self) -> bool {
        self.is_convertible() && self.is_writable
    }

    /// Whether it has a layout of its own, in the order of the author, and not
    /// canonical form 1.
    pub(crate) const fn has_own_layout(&self) -> bool {
        !matches!(self.conversions, Conversions::Offered)
    }

    /// Whether graphfmt formats it in canonical form 1.
    pub(crate) const fn has_form_1(&self) -> bool {
        self.is_writable && !self.has_own_layout()
    }

    /// Whether the address of the document counts.
    pub(crate) const fn takes_base(&self) -> bool {
        self.base_example.is_some()
    }
}

impl Syntax {
    /// The facts about this format.
    pub(crate) const fn format(self) -> &'static Format {
        match self {
            Self::Turtle => &turtle::FORMAT,
            Self::RdfXml => &rdf_xml::FORMAT,
            Self::N3 => &n3::FORMAT,
            Self::JsonLd => &jsonld::FORMAT,
            Self::OwlFunctional => &functional::FORMAT,
            Self::OwlXml => &owl_xml::FORMAT,
            Self::OwlManchester => &manchester::FORMAT,
            Self::OwlJson => &owl_json::FORMAT,
            Self::Html => &rdfa::HTML,
            Self::Xhtml => &rdfa::XHTML,
            Self::TriG => &trig::FORMAT,
            Self::NTriples => &lines::N_TRIPLES,
            Self::NQuads => &lines::N_QUADS,
        }
    }

    /// Refuse to make a document in the second format from one in the first,
    /// if that cannot be done.
    pub(crate) fn refuse_conversion(
        (from, to): (Self, Self),
    ) -> Result<(), FormatError> {
        for syntax in [from, to] {
            if !syntax.format().is_convertible() {
                return Err(FormatError::unconvertible(syntax));
            }
        }
        if !to.format().is_target() {
            return Err(FormatError::ReadOnly(to));
        }
        if from == to && to.format().has_own_layout() {
            return Err(FormatError::KeepsShape(to));
        }
        Ok(())
    }

    /// Whether `graphfmt namespaces` looks for namespaces in it.
    pub(crate) fn is_surveyed(self) -> bool {
        self.is_owl() || self.format().has_form_1()
    }

    /// Whether it writes the axioms of an ontology, and not a graph.
    pub(crate) const fn is_owl(self) -> bool {
        matches!(
            self,
            Self::OwlFunctional |
                Self::OwlXml |
                Self::OwlManchester |
                Self::OwlJson
        )
    }

    /// Whether it is XML, which names its encoding itself.
    pub(crate) const fn is_xml(self) -> bool {
        matches!(self, Self::RdfXml | Self::OwlXml | Self::Xhtml)
    }

    /// Whether it can say that a graph has no statements.
    pub(crate) fn has_empty_graphs(self) -> bool { self == Self::TriG }

    /// Whether each statement has a line of its own.
    pub(crate) fn has_lines(self) -> bool { self.format().unit == Unit::Line }
}
