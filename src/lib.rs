#![doc = include_str!("../README.md")]

mod budget;
mod error;
mod formatter;
mod literal;
mod sink;
mod tool;

pub use {
    budget::FormatBudget,
    error::FormatError,
    formatter::FiboFormatter,
    literal::{ChangeObserver, LiteralChange, LiteralChanges},
    sink::{DocumentSink, WriterSink},
    tool::{Arguments, ExitCode, Tool},
};
