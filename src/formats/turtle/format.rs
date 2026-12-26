//! The facts about Turtle.

use crate::formats::{CommentMarks, Format, PrefixUse};

pub(in crate::formats) const FORMAT: Format = Format {
    name:                "Turtle",
    extensions:          &["ttl"],
    shared_extensions:   &[],
    languages:           &["turtle"],
    comments:            Some(CommentMarks::Hash),
    has_prefix_comments: true,
    prefixes:            Some(PrefixUse::Terms),
    has_named_graphs:    false,
    is_writable:         true,
};
