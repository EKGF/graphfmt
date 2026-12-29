//! The facts about the functional-style syntax of OWL 2.

use crate::formats::{CommentMarks, Conversions, Format, PrefixUse, Unit};

pub(in crate::formats) const FORMAT: Format = Format {
    name:                "OWL functional syntax",
    extensions:          &["ofn"],
    shared_extensions:   &[],
    // Extensions for VS Code do not agree on one.
    languages:           &["owl-functional", "ofn"],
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
