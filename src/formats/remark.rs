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
}

impl SourceRemark {
    /// Where it is, if it is about one place.
    #[must_use]
    pub const fn position(&self) -> Option<DocumentPosition> {
        match self {
            Self::NoStatements => None,
            Self::JsonLdScripts { first, .. } => Some(*first),
        }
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
