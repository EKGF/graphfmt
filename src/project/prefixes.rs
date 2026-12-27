//! [`ProjectPrefixes`] — the `.namespaces` files that count for a document.

use {
    super::NamespacesFile,
    iri_namespace::NamespacesTable,
    std::{
        path::{Path, PathBuf},
        sync::Arc,
    },
};

/// The `.namespaces` files that count for a document, the nearest first.
#[derive(Debug, Clone, Default)]
pub struct ProjectPrefixes {
    // bounded: one per folder above the document.
    files: Vec<Arc<NamespacesFile>>,
}

impl ProjectPrefixes {
    pub(super) const fn new(files: Vec<Arc<NamespacesFile>>) -> Self {
        Self { files }
    }

    /// The files, the nearest first.
    pub fn files(&self) -> impl Iterator<Item = &NamespacesFile> {
        self.files.iter().map(Arc::as_ref)
    }

    /// The tables of the files, the nearest first.
    pub fn tables(&self) -> impl Iterator<Item = &NamespacesTable> {
        self.files().map(NamespacesFile::table)
    }

    /// Whether one of the files has a prefix for `namespace`.
    pub(crate) fn has(&self, namespace: &str) -> bool {
        self.tables()
            .flat_map(NamespacesTable::bindings)
            .any(|line| line.namespace().as_str() == namespace)
    }

    /// The file with the local copy of the JSON-LD context `iri`. The nearest
    /// `.namespaces` file that has a line for it counts.
    #[must_use]
    pub fn context(&self, iri: &str) -> Option<PathBuf> {
        self.files().find_map(|file| file.context(iri))
    }

    /// The file that says that the document at `path`, an absolute path, is
    /// not to be touched or checked.
    #[must_use]
    pub fn excluding(&self, path: &Path) -> Option<&NamespacesFile> {
        self.files().find(|file| file.excludes(path))
    }
}
