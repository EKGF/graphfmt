//! N-Triples and N-Quads: one statement on each line.

mod error;
mod format;
mod reader;
mod writer;

pub(super) use format::{N_QUADS, N_TRIPLES};
pub(crate) use {
    error::exit_code,
    reader::LinesReader,
    writer::{LineText, LinesWriter},
};
