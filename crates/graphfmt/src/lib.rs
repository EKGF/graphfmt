#![doc = include_str!("../README.md")]

mod budget;
mod error;
mod fibo;
mod formatter;
mod sink;
mod tool;

pub use {
    budget::FormatBudget,
    error::FormatError,
    fibo::{
        ChangeObserver,
        FormError,
        LiteralChange,
        LiteralChanges,
        NameRole,
    },
    formatter::FiboFormatter,
    sink::{DocumentSink, WriterSink},
    tool::{Arguments, ExitCode, Tool},
};
