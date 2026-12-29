//! The functional-style syntax of OWL 2.
//!
//! [`FunctionalFormatter`] is the formatter of
//! [`ontology`](crate::formats::ontology) with the reader and the writer of
//! this syntax.

mod codec;
mod error;
mod format;
mod generated;

pub(super) use format::FORMAT;
pub(crate) use {codec::FunctionalFormatter, error::exit_code};

#[cfg(test)]
mod tests;
