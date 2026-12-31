//! The Manchester syntax of OWL 2.
//!
//! [`ManchesterFormatter`] is the formatter of
//! [`ontology`](crate::formats::ontology) with the reader and the writer of
//! this syntax. A document is a list of frames, and each frame has the axioms
//! about one name. The text `ex:weight some xsd:decimal` does not tell whether
//! `ex:weight` is an object or a data property, so a document is read twice:
//! first for the properties that it declares.
//!
//! The OWL API writes some forms that the standard does not have. [`WiderForm`]
//! has them.

mod codec;
mod error;
mod facets;
mod format;
mod opening;
mod source;
mod trailing;
mod wider;

pub(super) use format::FORMAT;
pub use wider::WiderForm;
pub(crate) use {
    codec::ManchesterFormatter,
    error::{exit_code, write_exit_code},
};

#[cfg(test)]
mod tests;
