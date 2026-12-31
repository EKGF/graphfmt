//! The facts about OWL/JSON.

use crate::formats::{Conversions, Format, PrefixUse, Unit};

pub(in crate::formats) const FORMAT: Format = Format {
    name:                "OWL/JSON",
    // One object, and one line for each axiom.
    extensions:          &["owj", "owjl"],
    shared_extensions:   &[],
    languages:           &["owl-json", "owj", "owjl"],
    comments:            None,
    has_prefix_comments: false,
    prefixes:            Some(PrefixUse::Terms),
    base_example:        None,
    has_named_graphs:    false,
    // Not used: it has a layout of its own.
    unit:                Unit::Subject,
    is_writable:         true,
    conversions:         Conversions::None,
};
