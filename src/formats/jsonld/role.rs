//! [`Role`] — what an object or an array is in JSON-LD, and [`MemberKey`], the
//! place of a member in it.

/// What an object or an array is, as far as its order depends on that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    /// The document itself.
    Document,
    /// A context, or an array of them.
    Context,
    /// The array of a `@graph` in the document itself. It is a set.
    Graph,
    /// An item of that array.
    Node,
    Other,
}

/// The place of a member in an object, or of a node in a graph. Members with
/// the same key stay in the order of the author.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct MemberKey {
    pub(super) rank: u8,
    pub(super) name: String,
}

impl MemberKey {
    /// The key of the member `name` in an object with this `role`.
    pub(super) fn member(role: Role, name: String) -> Self {
        let rank = if role == Role::Context {
            u8::from(!name.starts_with('@'))
        } else {
            match name.as_str() {
                "@context" => 0,
                "@id" | "id" | "@value" => 1,
                "@type" | "type" => 2,
                "@included" => 4,
                "@graph" => 5,
                _ => 3,
            }
        };
        Self { rank, name }
    }

    /// The key of a node in a graph. One without an IRI goes last.
    pub(super) fn node(iri: Option<String>) -> Self {
        Self {
            rank: u8::from(iri.is_none()),
            name: iri.unwrap_or_default(),
        }
    }
}

/// Whether `name` is one that only JSON-LD uses.
pub(super) fn is_keyword(name: &str) -> bool {
    const KEYWORDS: [&str; 16] = [
        "@base",
        "@context",
        "@direction",
        "@graph",
        "@id",
        "@import",
        "@included",
        "@index",
        "@json",
        "@language",
        "@list",
        "@reverse",
        "@set",
        "@type",
        "@value",
        "@vocab",
    ];
    KEYWORDS.contains(&name)
}
