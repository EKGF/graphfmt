//! Notation3. A document can hold rules, so it is not one graph, and it is
//! formatted as it is written: token by token, in the order of the author.
//!
//! [`N3Formatter`] reads the document three times:
//!
//! 1. [`Survey`](survey::Survey) finds the prefixes, and whether their
//!    declarations can move to the top;
//! 2. [`Printer`](layout::Printer) writes the document again, looking ahead no
//!    further than a fixed number of bytes;
//! 3. [`Proof`](proof::Proof) reads the result beside the source, and stops at
//!    the first difference.

mod declaration;
mod error;
mod format;
mod formatter;
mod header;
mod layout;
mod meaning;
mod piece;
mod proof;
mod renames;
mod split;
mod store;
mod survey;
mod tokens;

pub(super) use format::FORMAT;
pub(crate) use {
    error::exit_code,
    formatter::{N3Formatter, N3Options},
};
