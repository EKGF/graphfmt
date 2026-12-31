//! OWL/JSON, the JSON syntax for OWL 2 of owl-json-codec.
//!
//! It is no recommendation of the W3C. A document is one object, or one line
//! for each axiom, and keeps the form that it has.
//!
//! [`OwlJsonFormatter`] is the formatter of
//! [`ontology`](crate::formats::ontology) with the reader and the writer of
//! this syntax.

mod codec;
mod error;
mod format;
mod shape;
mod source;
mod target;

pub(super) use format::FORMAT;
pub(crate) use {
    codec::OwlJsonFormatter,
    error::{Explained, exit_code, write_exit_code},
};

#[cfg(test)]
mod tests;
