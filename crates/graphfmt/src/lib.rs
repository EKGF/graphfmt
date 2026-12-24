#![doc = include_str!("../README.md")]

mod budget;
mod error;
mod fibo;
mod formatter;
mod sink;
mod tool;

pub use budget::FormatBudget;
pub use error::FormatError;
pub use fibo::{
    ChangeObserver, FormError, LiteralChange, LiteralChanges, NameRole,
};
pub use formatter::FiboFormatter;
pub use sink::{DocumentSink, WriterSink};
pub use tool::{Arguments, ExitCode, Tool};
