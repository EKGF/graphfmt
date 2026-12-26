//! The facts about Turtle.

use crate::formats::{CommentMarks, Conversions, Format, PrefixUse, Unit};

pub(in crate::formats) const FORMAT: Format = Format {
    name:                "Turtle",
    extensions:          &["ttl"],
    shared_extensions:   &[],
    languages:           &["turtle"],
    comments:            Some(CommentMarks::Hash),
    has_prefix_comments: true,
    prefixes:            Some(PrefixUse::Terms),
    base_example:        Some("BASE <https://example.com/file>"),
    has_named_graphs:    false,
    unit:                Unit::Subject,
    is_writable:         true,
    conversions:         Conversions::Offered,
};
