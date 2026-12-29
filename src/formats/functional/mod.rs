//! The functional-style syntax of OWL 2. A document holds axioms, and those are
//! more than a graph: they are never turned into triples here.
//!
//! [`FunctionalFormatter`] works in three steps:
//!
//! 1. [`Intake`](intake::Intake) reads the axioms with their comments, for the
//!    ordering stage of owl-canonical-form. That sorts them, on disk when there
//!    are many;
//! 2. [`Printer`](printer::Printer) writes them in that order;
//! 3. [`Digest`](digest::Digest) reads the new text and compares it with what
//!    was to be written.

mod declarations;
mod digest;
mod entry;
mod error;
mod format;
mod formatter;
mod generated;
mod intake;
mod printer;

pub(super) use format::FORMAT;
pub(crate) use {
    error::{exit_code, order_exit_code},
    formatter::{FunctionalFormatter, FunctionalOptions},
};

#[cfg(test)]
mod tests;
