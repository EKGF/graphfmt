//! The command line tool, as a library.

mod arguments;
mod column;
mod convert;
mod exit_code;
mod failure;
mod job;
mod namespaces;
mod remark;
mod replace;
mod report;
mod run;
mod spool;
mod workshop;

pub(crate) use remark::Reporter;
pub use {
    arguments::{Arguments, Command, NamespacesArguments},
    exit_code::ExitCode,
    run::Tool,
};
#[cfg(feature = "lsp")]
pub(crate) use {
    job::Layout,
    remark::{Remark, Severity},
    report::Console,
    workshop::Workshop,
};
