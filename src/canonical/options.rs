//! [`CanonicalOptions`] — what a caller can choose about canonical form 1.

use {
    super::Comments,
    crate::{DocumentBase, RelativeIris},
    iri_namespace::PrefixPrecedence,
};

/// What a caller can choose about canonical form 1. There is no default: each
/// caller decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalOptions {
    /// What happens to comments.
    pub comments:      Comments,
    /// Which prefix wins if both the document and a `.namespaces` file have
    /// one for a namespace. The usual choice is the document, because a file
    /// can come from somebody else.
    pub precedence:    PrefixPrecedence,
    /// The address of the document, if it is known. Relative IRIs are resolved
    /// against it. A base in the document wins, and is itself resolved
    /// against it. A format that keeps relative IRIs, such as
    /// [`Syntax::N3`](crate::Syntax::N3), does not take one.
    pub base:          Option<DocumentBase>,
    /// Whether to refuse JSON that has no keyword of JSON-LD at its top. That
    /// is for a name such as `package.json`, which most JSON-LD does not have.
    pub needs_keyword: bool,
    /// What the relative IRIs of a document in
    /// [`Syntax::OwlXml`](crate::Syntax::OwlXml) mean. With `None`, a document
    /// that the OWL API signed has its reading, and another one is refused if
    /// an IRI has two. No other format has a choice.
    pub relative_iris: Option<RelativeIris>,
}
