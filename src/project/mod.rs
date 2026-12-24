//! The `.namespaces` files of a project.

mod error;
mod file;
mod lookup;
mod prefixes;

pub use {
    error::ProjectError,
    file::NamespacesFile,
    lookup::ProjectLookup,
    prefixes::ProjectPrefixes,
};
