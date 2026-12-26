//! The facts about RDF/XML.

use crate::formats::{CommentMarks, Conversions, Format, PrefixUse, Unit};

pub(in crate::formats) const FORMAT: Format = Format {
    name:                "RDF/XML",
    extensions:          &["rdf", "owl"],
    shared_extensions:   &["xml"],
    // `xml` can be anything.
    languages:           &[],
    comments:            Some(CommentMarks::Xml),
    // There a prefix is an attribute.
    has_prefix_comments: false,
    prefixes:            Some(PrefixUse::Elements),
    base_example:        Some(
        r#"xml:base="https://example.com/file" in the first element"#,
    ),
    has_named_graphs:    false,
    unit:                Unit::Subject,
    is_writable:         true,
    conversions:         Conversions::Offered,
};
