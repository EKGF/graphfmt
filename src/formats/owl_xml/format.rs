//! The facts about the XML syntax of OWL 2.

use crate::formats::{CommentMarks, Conversions, Format, PrefixUse, Unit};

pub(in crate::formats) const FORMAT: Format = Format {
    name:                "OWL/XML",
    extensions:          &["owx"],
    shared_extensions:   &[],
    languages:           &["owl-xml", "owx"],
    comments:            Some(CommentMarks::Xml),
    has_prefix_comments: true,
    prefixes:            Some(PrefixUse::Terms),
    base_example:        Some(
        r#"xml:base="https://example.com/file" in the first element"#,
    ),
    has_named_graphs:    false,
    // Not used: it has a layout of its own.
    unit:                Unit::Subject,
    is_writable:         true,
    conversions:         Conversions::None,
};
