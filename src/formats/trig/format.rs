//! The facts about TriG.

use crate::formats::{CommentMarks, Conversions, Format, PrefixUse};

pub(in crate::formats) const FORMAT: Format = Format {
    name:                "TriG",
    extensions:          &["trig"],
    shared_extensions:   &[],
    languages:           &["trig"],
    comments:            Some(CommentMarks::Hash),
    has_prefix_comments: true,
    prefixes:            Some(PrefixUse::Terms),
    base_example:        Some("BASE <https://example.com/file>"),
    has_named_graphs:    true,
    is_writable:         true,
    conversions:         Conversions::Offered,
};
