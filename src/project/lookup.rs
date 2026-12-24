//! [`ProjectLookup`] — finds the `.namespaces` files of a project.

use {
    super::{NamespacesFile, ProjectError, ProjectPrefixes},
    async_fs_io::FsError,
    std::{
        collections::BTreeMap,
        path::{Path, PathBuf},
        sync::Arc,
    },
};

/// Finds the `.namespaces` files that count for a document: the one in its
/// folder and those in the folders above, up to the root of the repository.
/// That is the folder with `.git`, or else the root of the file system.
///
/// It reads every file once and keeps what it found.
#[derive(Debug, Default)]
pub struct ProjectLookup {
    // bounded: one per folder that has a document, or is above one.
    folders: BTreeMap<PathBuf, Folder>,
}

#[derive(Debug, Clone)]
struct Folder {
    file:    Option<Arc<NamespacesFile>>,
    is_root: bool,
}

impl Folder {
    async fn read(path: &Path) -> Result<Self, ProjectError> {
        Ok(Self {
            file:    NamespacesFile::read(path).await?.map(Arc::new),
            // A folder, or a file in a linked worktree.
            is_root: Self::has_git(path).await?,
        })
    }

    async fn has_git(path: &Path) -> Result<bool, FsError> {
        async_fs_io::try_exists(path.join(".git")).await
    }
}

impl ProjectLookup {
    /// A lookup that has not read anything yet.
    #[must_use]
    pub fn new() -> Self { Self::default() }

    /// The files that count for a document in `folder`, an absolute path.
    ///
    /// # Errors
    ///
    /// [`ProjectError`] if one of the files cannot be read or is not valid.
    pub async fn find(
        &mut self,
        folder: &Path,
    ) -> Result<ProjectPrefixes, ProjectError> {
        let mut files = Vec::new();
        for path in folder.ancestors() {
            let found = self.folder(path).await?;
            files.extend(found.file.clone());
            if found.is_root {
                break;
            }
        }
        Ok(ProjectPrefixes::new(files))
    }

    async fn folder(&mut self, path: &Path) -> Result<&Folder, ProjectError> {
        if !self.folders.contains_key(path) {
            let folder = Folder::read(path).await?;
            self.folders.insert(path.to_owned(), folder);
        }
        Ok(&self.folders[path])
    }
}
