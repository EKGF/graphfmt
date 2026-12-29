//! RDFa: statements in the attributes of a web page. It is only read, because
//! the graph is a small part of a page.

mod error;
mod format;
mod reader;

pub(crate) use {
    error::{exit_code, unresolved},
    reader::{RdfaReader, html_encoding},
};
pub(super) use {
    format::{HTML, XHTML},
    reader::Host,
};
