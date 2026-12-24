//! Which prefixes the documents of a project use, and what its `.namespaces`
//! file should have.

mod change;
mod conflict;
mod documents;
mod gather;
mod ignored;
mod plan;

pub use {
    change::{NamespacesChange, Unused},
    conflict::NamespacesConflict,
    documents::ProjectDocuments,
    gather::NamespacesSurvey,
    plan::NamespacesPlan,
};
