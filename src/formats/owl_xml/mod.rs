//! The XML syntax of OWL 2.
//!
//! [`OwlXmlFormatter`] is the formatter of
//! [`ontology`](crate::formats::ontology) with the reader and the writer of
//! this syntax.

mod codec;
mod error;
mod format;
mod generated;
mod signature;

pub(super) use format::FORMAT;
pub(crate) use {
    codec::OwlXmlFormatter,
    error::{exit_code, no_reading, unresolved},
};

#[cfg(test)]
mod tests;
