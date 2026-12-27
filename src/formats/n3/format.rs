//! The facts about Notation3.

use crate::formats::{CommentMarks, Conversions, Format, PrefixUse, Unit};

pub(in crate::formats) const FORMAT: Format = Format {
    name:                "Notation3",
    extensions:          &["n3"],
    shared_extensions:   &[],
    languages:           &["n3"],
    comments:            Some(CommentMarks::Hash),
    has_prefix_comments: true,
    prefixes:            Some(PrefixUse::Terms),
    base_example:        None,
    has_named_graphs:    false,
    // Not used: its own layout keeps the order of the author.
    unit:                Unit::Subject,
    is_writable:         true,
    conversions:         Conversions::None,
};
