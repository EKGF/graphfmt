//! The facts about N-Triples and N-Quads.

use crate::formats::{CommentMarks, Conversions, Format, Unit};

pub(in crate::formats) const N_TRIPLES: Format = Format {
    name:                "N-Triples",
    extensions:          &["nt"],
    shared_extensions:   &[],
    languages:           &["ntriples", "n-triples"],
    comments:            Some(CommentMarks::Hash),
    has_prefix_comments: false,
    prefixes:            None,
    // The syntax allows no relative IRIs, so there is nothing to resolve.
    base_example:        None,
    has_named_graphs:    false,
    unit:                Unit::Line,
    is_writable:         true,
    conversions:         Conversions::Offered,
};

pub(in crate::formats) const N_QUADS: Format = Format {
    name: "N-Quads",
    extensions: &["nq"],
    languages: &["nquads", "n-quads"],
    has_named_graphs: true,
    ..N_TRIPLES
};
