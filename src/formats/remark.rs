//! [`SourceRemark`] — what a person should know about a source.

use {
    crate::{RelativeIris, WiderForm},
    owl_structural_model::EntityKind,
    rdf_structural_model::DocumentPosition,
    rdf_xml_codec::CharacterEncoding,
    std::{fmt, num::NonZeroU64},
};

/// What a person should know about a source that could be read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SourceRemark {
    /// A web page has no statements in RDFa.
    NoStatements,
    /// A web page has scripts with JSON-LD. They can hold statements, and
    /// those are not read.
    JsonLdScripts {
        /// How many there are.
        count: u64,
        /// Where the first one starts.
        first: DocumentPosition,
    },
    /// The document has indexes. JSON-LD says that they mean nothing, so no
    /// statement has them.
    IgnoredIndexes {
        /// How many there are.
        count: u64,
        /// Where the first one is.
        first: DocumentPosition,
    },
    /// RDF/XML has attributes that say nothing about the graph where they are,
    /// such as `xml:lang` on a value with a datatype.
    LostAttributes {
        /// The first one, as in "`xml:id`".
        what:  Box<str>,
        /// How many there are.
        count: u64,
        /// Where the tag with the first one starts.
        first: DocumentPosition,
    },
    /// An ontology uses names that have no frame in it, and imports nothing
    /// that can declare them.
    UnframedNames {
        /// The first one, as the document writes it.
        name:  Box<str>,
        /// How many there are.
        count: u64,
        /// Where the axiom with the first one starts.
        first: DocumentPosition,
    },
    /// An ontology in Manchester syntax has a form that the standard does not
    /// have, and that some programs read.
    WiderForm {
        /// Which one.
        form:  WiderForm,
        /// How many there are.
        count: u64,
        /// Where the first one starts.
        first: DocumentPosition,
    },
    /// An ontology in Manchester syntax has frames with annotations before the
    /// name that make the OWL API miss the name, and no other frame for it.
    HiddenNames {
        /// The first one, as the document writes it.
        name:  Box<str>,
        /// What the first one is.
        kind:  EntityKind,
        /// How many there are.
        count: u64,
        /// Where the first frame is.
        first: DocumentPosition,
    },
    /// An ontology in Manchester syntax has numbers in facets with quotes, such
    /// as `"5"^^xsd:integer` in a restriction of `xsd:double`, and others
    /// without. The new document has none with quotes. By the standard that is
    /// the same, but the OWL API reads another datatype.
    UnquotedFacetNumbers {
        /// The first lines that have some with quotes.
        // bounded: by `FacetQuotes::LINES`.
        lines: Vec<NonZeroU64>,
        /// How many more such lines there are.
        more:  u64,
        /// Where the first one is.
        first: DocumentPosition,
    },
    /// The relative IRIs in OWL/XML have two meanings, and this one was taken.
    RelativeIris {
        /// The meaning that was taken.
        reading: RelativeIris,
        /// The first one with two meanings, as the document has it.
        written: Box<str>,
        /// What it became.
        iri:     Box<str>,
        /// Where its tag starts, or the tag that ends it if it is a text.
        first:   DocumentPosition,
    },
    /// The source is in this encoding. The new document is in UTF-8.
    Encoding(CharacterEncoding),
    /// The source was decoded before it came here, and its XML declaration
    /// still names this encoding. That of the new document names UTF-8, so it
    /// has to be saved in that.
    DeclaredEncoding(Box<str>),
}

impl SourceRemark {
    /// What to say about a document that was read in `encoding` and whose XML
    /// declaration names `declared`. Nothing if both are UTF-8.
    pub(super) fn of_encoding(
        encoding: Option<CharacterEncoding>,
        declared: Option<&str>,
    ) -> Option<Self> {
        let is_utf_8 = |it| it == CharacterEncoding::UTF_8;
        match encoding {
            Some(encoding) if !is_utf_8(encoding) => {
                Some(Self::Encoding(encoding))
            },
            _ => {
                let name = declared?;
                let is_other = !name.parse().is_ok_and(is_utf_8);
                is_other.then(|| Self::DeclaredEncoding(name.into()))
            },
        }
    }

    /// Where it is, if it is about one place.
    #[must_use]
    pub const fn position(&self) -> Option<DocumentPosition> {
        match self {
            Self::NoStatements |
            Self::Encoding(_) |
            Self::DeclaredEncoding(_) => None,
            Self::JsonLdScripts { first, .. } |
            Self::IgnoredIndexes { first, .. } |
            Self::LostAttributes { first, .. } |
            Self::UnframedNames { first, .. } |
            Self::WiderForm { first, .. } |
            Self::HiddenNames { first, .. } |
            Self::UnquotedFacetNumbers { first, .. } |
            Self::RelativeIris { first, .. } => Some(*first),
        }
    }

    /// Whether something that a person wrote can be missing, or other programs
    /// can refuse the document.
    pub(crate) const fn is_warning(&self) -> bool {
        matches!(
            self,
            Self::NoStatements |
                Self::JsonLdScripts { .. } |
                Self::LostAttributes { .. } |
                Self::UnframedNames { .. } |
                Self::HiddenNames { .. } |
                Self::UnquotedFacetNumbers { .. }
        )
    }
}

/// The first of so many names, and how many others there are.
struct AndOthers<'a>(&'a str, u64);

impl fmt::Display for AndOthers<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(name, count) = self;
        match count {
            1 => f.write_str(name),
            2 => write!(f, "{name} and another name"),
            _ => write!(f, "{name} and {} other names", count - 1),
        }
    }
}

/// The keyword that starts a frame.
struct FrameKeyword(EntityKind);

impl fmt::Display for FrameKeyword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            EntityKind::Class => "Class:",
            EntityKind::Datatype => "Datatype:",
            EntityKind::ObjectProperty => "ObjectProperty:",
            EntityKind::DataProperty => "DataProperty:",
            EntityKind::AnnotationProperty => "AnnotationProperty:",
            EntityKind::NamedIndividual => "Individual:",
        })
    }
}

/// Some lines, and how many more there are.
struct Lines<'a>(&'a [NonZeroU64], u64);

impl fmt::Display for Lines<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(lines, more) = *self;
        f.write_str(if lines.len() == 1 { "line" } else { "lines" })?;
        for (index, line) in lines.iter().enumerate() {
            let before = match index {
                0 => "",
                _ if more == 0 && index + 1 == lines.len() => " and",
                _ => ",",
            };
            write!(f, "{before} {line}")?;
        }
        match more {
            0 => Ok(()),
            _ => write!(f, " and {more} more"),
        }
    }
}

/// Names that the OWL API does not find, and the kind of the first one.
struct Hidden<'a>(AndOthers<'a>, EntityKind);

impl fmt::Display for Hidden<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(names @ AndOthers(first, _), kind) = self;
        let frame = FrameKeyword(*kind);
        write!(
            f,
            "no version of the OWL API that we tried, the library in Protégé \
             and ROBOT, opens a file with a language or a datatype in the \
             annotations before {names}; one more line such as `{frame} \
             {first}` helps"
        )
    }
}

/// Numbers in facets that lose their quotes, by their lines.
struct Unquoted<'a>(Lines<'a>);

impl fmt::Display for Unquoted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "this file has numbers in facets with quotes and without, as in \
             `xsd:double[>= 5]`, and all are written without. The standard \
             makes no difference, but programs with the OWL API, such as \
             Protégé, then read another datatype in {}",
            self.0
        )
    }
}

/// How relative IRIs were read, with the first one as an example.
struct ReadRelative<'a> {
    reading: RelativeIris,
    written: &'a str,
    iri:     &'a str,
}

impl fmt::Display for ReadRelative<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { reading, written, iri } = self;
        let who = match reading {
            RelativeIris::OwlApi => {
                "Protégé, ROBOT and other programs with the OWL API read them"
            },
            RelativeIris::W3c => "the recommendation of the W3C says",
        };
        write!(
            f,
            "relative IRIs were read as {who}: \"{written}\" became <{iri}>"
        )
    }
}

impl fmt::Display for SourceRemark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoStatements => {
                f.write_str("the page has no statements in RDFa")
            },
            Self::JsonLdScripts { count: 1, .. } => {
                f.write_str(
                    "the JSON-LD in this script is not read; graphfmt reads \
                     only the RDFa of a page",
                )
            },
            Self::IgnoredIndexes { count: 1, .. } => {
                f.write_str(
                    "this index is left out, because it is no part of the \
                     graph",
                )
            },
            Self::IgnoredIndexes { count, .. } => {
                write!(
                    f,
                    "{count} indexes are left out, of which this is the \
                     first, because they are no part of the graph"
                )
            },
            Self::JsonLdScripts { count, .. } => {
                write!(
                    f,
                    "the JSON-LD in {count} scripts is not read, of which \
                     this is the first; graphfmt reads only the RDFa of a page"
                )
            },
            Self::LostAttributes { what, count: 1, .. } => {
                write!(
                    f,
                    "{what} is left out, because the graph has no place for it"
                )
            },
            Self::LostAttributes { what, count, .. } => {
                write!(
                    f,
                    "{count} attributes are left out, because the graph has \
                     no place for them; the first is {what}"
                )
            },
            Self::UnframedNames { name, count, .. } => {
                let has = if *count == 1 { "has" } else { "have" };
                let names = AndOthers(name, *count);
                write!(f, "{names} {has} no frame in this file")?;
                f.write_str(
                    ", so some versions of Protégé do not open it; a line \
                     that says what it is helps, such as `Class: ",
                )?;
                write!(f, "{name}` for a class")
            },
            Self::WiderForm { form: WiderForm::KeyCommas, .. } => {
                f.write_str(
                    "a key with more than one property is written with \
                     commas, which the standard does not have; no version of \
                     the OWL API that we tried, the library in Protégé and \
                     ROBOT, reads it without them",
                )
            },
            Self::WiderForm { form, count, .. } => {
                write!(f, "{form}")?;
                if *count > 1 {
                    write!(f, ", and this is the first of {count}")?;
                }
                f.write_str(
                    ". Programs with some versions of the OWL API, such as \
                     Protégé, read it, others do not",
                )
            },
            Self::HiddenNames { name, kind, count, .. } => {
                Hidden(AndOthers(name, *count), *kind).fmt(f)
            },
            Self::UnquotedFacetNumbers { lines, more, .. } => {
                Unquoted(Lines(lines, *more)).fmt(f)
            },
            Self::RelativeIris { reading, written, iri, .. } => {
                ReadRelative { reading: *reading, written, iri }.fmt(f)
            },
            Self::Encoding(encoding) => {
                write!(
                    f,
                    "the file is in {encoding}; graphfmt writes UTF-8"
                )
            },
            Self::DeclaredEncoding(name) => {
                write!(
                    f,
                    "the text names the encoding {name}, and the new one \
                     names UTF-8; save it as UTF-8"
                )
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use {super::SourceRemark, rdf_xml_codec::CharacterEncoding};

    #[test]
    fn only_an_encoding_that_changes_is_remarkable() {
        let latin: CharacterEncoding = "latin1".parse().unwrap();
        let utf_8 = CharacterEncoding::UTF_8;
        for (encoding, declared, expected) in [
            (None, None, None),
            (Some(utf_8), None, None),
            (Some(utf_8), Some("utf-8"), None),
            (
                Some(latin),
                Some("latin1"),
                Some("the file is in ISO-8859-1; graphfmt writes UTF-8"),
            ),
            // A byte order mark tells it, without a declaration.
            (
                Some(CharacterEncoding::UTF_16),
                None,
                Some("the file is in UTF-16; graphfmt writes UTF-8"),
            ),
        ] {
            let remark = SourceRemark::of_encoding(encoding, declared);
            let text = remark.map(|it| it.to_string());
            assert_eq!(text.as_deref(), expected);
        }
        // Also a name that nobody knows.
        for name in ["ISO-8859-1", "x-unknown"] {
            let remark = SourceRemark::of_encoding(Some(utf_8), Some(name));
            let expected = SourceRemark::DeclaredEncoding(name.into());
            assert_eq!(remark, Some(expected));
        }
    }
}
