//! [`SourceRemark`] — what a person should know about a source.

use {rdf_structural_model::DocumentPosition, std::fmt};

/// What a person should know about a source that could be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
}

impl SourceRemark {
    /// Where it is, if it is about one place.
    #[must_use]
    pub const fn position(&self) -> Option<DocumentPosition> {
        match self {
            Self::NoStatements => None,
            Self::JsonLdScripts { first, .. } |
            Self::IgnoredIndexes { first, .. } => Some(*first),
        }
    }

    /// Whether statements can be missing.
    pub(crate) const fn is_warning(&self) -> bool {
        !matches!(self, Self::IgnoredIndexes { .. })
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
        }
    }
}
