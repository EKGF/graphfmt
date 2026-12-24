#![doc = include_str!("../README.md")]

mod budget;
mod canonical;
mod error;
mod formatter;
mod literal;
mod notes;
mod prefixes;
mod project;
mod sink;
mod syntax;
mod tool;

pub use {
    budget::FormatBudget,
    canonical::{CanonicalFormatter, Comments, Omissions, PreparedDocument},
    error::{FormatError, SourceError},
    formatter::FiboFormatter,
    literal::{ChangeObserver, LiteralChange, LiteralChanges},
    notes::{EditorialNote, EditorialNotes},
    project::{NamespacesFile, ProjectError, ProjectLookup, ProjectPrefixes},
    sink::{DocumentSink, WriterSink},
    syntax::Syntax,
    tool::{Arguments, ExitCode, Tool},
};
