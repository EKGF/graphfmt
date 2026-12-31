//! The facts about the Manchester syntax of OWL 2.

use crate::formats::{CommentMarks, Conversions, Format, PrefixUse, Unit};

pub(in crate::formats) const FORMAT: Format = Format {
    name:                "OWL Manchester syntax",
    extensions:          &["omn"],
    shared_extensions:   &[],
    languages:           &["owl-manchester", "omn"],
    comments:            Some(CommentMarks::Hash),
    has_prefix_comments: true,
    prefixes:            Some(PrefixUse::Terms),
    base_example:        None,
    has_named_graphs:    false,
    // Not used: it has a layout of its own.
    unit:                Unit::Subject,
    is_writable:         true,
    conversions:         Conversions::None,
};
