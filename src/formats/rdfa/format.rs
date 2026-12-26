//! The facts about web pages with RDFa.

use crate::formats::{Conversions, Format, PrefixUse, Unit};

/// In the syntax of HTML.
pub(in crate::formats) const HTML: Format = Format {
    name:                "HTML",
    extensions:          &[],
    // Most pages have no graph, and a page is never formatted.
    shared_extensions:   &["html", "htm"],
    languages:           &[],
    // They are part of the page, not of the graph in it.
    comments:            None,
    has_prefix_comments: false,
    prefixes:            Some(PrefixUse::Terms),
    base_example:        Some(r#"<base href="https://example.com/page">"#),
    has_named_graphs:    false,
    unit:                Unit::Subject,
    is_writable:         false,
    conversions:         Conversions::Offered,
};

/// In the syntax of XML.
pub(in crate::formats) const XHTML: Format = Format {
    name: "XHTML",
    shared_extensions: &["xhtml"],
    ..HTML
};
