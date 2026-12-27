//! The facts about JSON-LD.

use crate::formats::{Conversions, Format, Unit};

pub(in crate::formats) const FORMAT: Format = Format {
    name:                "JSON-LD",
    extensions:          &["jsonld"],
    shared_extensions:   &["json"],
    languages:           &["jsonld"],
    comments:            None,
    has_prefix_comments: false,
    prefixes:            None,
    base_example:        Some(
        "\"@base\": \"https://example.com/shop\" in its @context",
    ),
    has_named_graphs:    true,
    // Not used: its own layout keeps the shape of the author.
    unit:                Unit::Subject,
    is_writable:         true,
    conversions:         Conversions::From,
};
