//! [`CanonicalOptions`] — what a caller can choose about canonical form 1.

use {super::Comments, crate::DocumentBase, iri_namespace::PrefixPrecedence};

/// What a caller can choose about canonical form 1. There is no default: each
/// caller decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalOptions {
    /// What happens to comments.
    pub comments:   Comments,
    /// Which prefix wins if both the document and a `.namespaces` file have
    /// one for a namespace. The usual choice is the document, because a file
    /// can come from somebody else.
    pub precedence: PrefixPrecedence,
    /// The address of the document, if it is known. Only for a syntax in which
    /// it counts: [`Syntax::Html`](crate::Syntax::Html) and
    /// [`Syntax::Xhtml`](crate::Syntax::Xhtml).
    pub base:       Option<DocumentBase>,
}
