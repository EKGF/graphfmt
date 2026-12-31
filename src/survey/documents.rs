//! [`ProjectDocuments`] — finds the documents in a folder.

use {
    super::ignored::Ignored,
    crate::{ProjectError, Syntax},
    async_fs_io::{DirectoryEntryKind, DirectoryReader},
    std::{
        path::{Path, PathBuf},
        sync::Arc,
    },
};

/// Finds the documents in a folder and the folders in it, in the order of
/// their names: the files that end in `.ttl`, `.trig`, `.nt`, `.nq`, `.rdf`,
/// `.owl`, `.ofn`, `.owx`, `.omn`, `.owj` or `.owjl`. The name
/// `.xml` does not tell whether a file is RDF, and most `.html` files have no
/// RDFa, so those are not taken. An `.owl` file counts as RDF/XML here, but
/// can have another content.
///
/// Hidden files and folders, symbolic links and what `.gitignore` files
/// exclude are passed over.
#[derive(Debug)]
pub struct ProjectDocuments {
    // bounded: the names in the folders above the current one.
    pending: Vec<Pending>,
}

#[derive(Debug)]
enum Pending {
    Document(PathBuf, Syntax),
    Folder(PathBuf, Option<Arc<Ignored>>),
}

impl ProjectDocuments {
    /// The documents in `folder`, an absolute path.
    ///
    /// # Errors
    ///
    /// [`ProjectError`] if a `.gitignore` file cannot be read.
    pub async fn open(folder: &Path) -> Result<Self, ProjectError> {
        let ignored = Ignored::above(folder).await?;
        let first = Pending::Folder(folder.to_owned(), ignored);
        Ok(Self { pending: vec![first] })
    }

    /// The path of the next document.
    ///
    /// # Errors
    ///
    /// [`ProjectError`] if a folder or a `.gitignore` file cannot be read.
    pub async fn next(
        &mut self,
    ) -> Result<Option<(PathBuf, Syntax)>, ProjectError> {
        while let Some(next) = self.pending.pop() {
            match next {
                Pending::Document(path, syntax) => {
                    return Ok(Some((path, syntax)));
                },
                Pending::Folder(path, above) => {
                    self.enter(&path, above).await?;
                },
            }
        }
        Ok(None)
    }

    async fn enter(
        &mut self,
        folder: &Path,
        above: Option<Arc<Ignored>>,
    ) -> Result<(), ProjectError> {
        let ignored = Ignored::within(folder, above).await?;
        let mut entries = DirectoryReader::open(folder).await?;
        let mut found = Vec::new();
        while let Some(entry) = entries.next().await? {
            if entry.name().as_encoded_bytes().starts_with(b".") {
                continue;
            }
            let is_folder = entry.kind() == DirectoryEntryKind::Directory;
            let path = entry.path().to_owned();
            if ignored.as_ref().is_some_and(|it| it.has(&path, is_folder)) {
                continue;
            }
            match entry.kind() {
                DirectoryEntryKind::Directory => found.push((path, None)),
                DirectoryEntryKind::File => {
                    if let Some(syntax) = Syntax::of_graph(&path) &&
                        syntax.is_surveyed()
                    {
                        found.push((path, Some(syntax)));
                    }
                },
                _ => {},
            }
        }
        // The last one is taken first.
        found.sort_unstable_by(|(a, _), (b, _)| b.cmp(a));
        let pending = found.into_iter().map(|(path, syntax)| {
            match syntax {
                Some(syntax) => Pending::Document(path, syntax),
                None => Pending::Folder(path, ignored.clone()),
            }
        });
        self.pending.extend(pending);
        Ok(())
    }
}
