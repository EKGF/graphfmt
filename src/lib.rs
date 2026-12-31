#![doc = include_str!("../README.md")]

mod base;
mod budget;
mod canonical;
mod directed_comments;
mod document_graph;
mod error;
mod formats;
mod formatter;
mod graph_name;
mod literal;
#[cfg(feature = "lsp")]
mod lsp;
mod notes;
mod opening;
mod prefixes;
mod project;
mod relative_iris;
mod sink;
mod source_error;
mod survey;
mod syntax;
mod tool;

pub use {
    base::{DocumentBase, DocumentBaseError},
    budget::FormatBudget,
    canonical::{
        CanonicalFormatter,
        CanonicalOptions,
        Comments,
        LeftOutComments,
        Omissions,
        PreparedDocument,
    },
    directed_comments::DirectedComments,
    document_graph::DocumentGraph,
    error::FormatError,
    formats::{
        ContextError,
        ContextProblem,
        SourceRemark,
        UnmappedNames,
        VersionedPart,
        WiderForm,
    },
    formatter::FiboFormatter,
    iri_namespace::{NamespacesTable, PrefixPrecedence},
    literal::{ChangeObserver, LiteralChange, LiteralChanges},
    notes::{EditorialNote, EditorialNotes},
    prefixes::PrefixRename,
    project::{NamespacesFile, ProjectError, ProjectLookup, ProjectPrefixes},
    relative_iris::RelativeIris,
    sink::{DocumentSink, WriterSink},
    source_error::{ContentError, SourceError},
    survey::{
        NamespacesChange,
        NamespacesConflict,
        NamespacesPlan,
        NamespacesSurvey,
        ProjectDocuments,
        Unused,
    },
    syntax::Syntax,
    tool::{Arguments, Command, ExitCode, NamespacesArguments, Tool},
};
