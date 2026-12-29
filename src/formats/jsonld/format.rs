//! The facts about JSON-LD.

use crate::formats::{Conversions, Format, PrefixUse, Unit};

pub(in crate::formats) const FORMAT: Format = Format {
    name:                "JSON-LD",
    extensions:          &["jsonld"],
    shared_extensions:   &["json"],
    languages:           &["jsonld"],
    comments:            None,
    has_prefix_comments: false,
    prefixes:            Some(PrefixUse::Terms),
    base_example:        Some(
        "\"@base\": \"https://example.com/shop\" in its @context",
    ),
    has_named_graphs:    true,
    // For a document that comes from another format. All others keep the shape
    // of the author.
    unit:                Unit::Subject,
    is_writable:         true,
    conversions:         Conversions::OwnLayout,
};
