//! [`NamespacesFile`] — one `.namespaces` file.

use {
    super::ProjectError,
    async_fs_io::FsError,
    ignore::gitignore::{Gitignore, GitignoreBuilder},
    iri_namespace::NamespacesTable,
    std::path::{Path, PathBuf},
};

/// A `.namespaces` file that was read.
#[derive(Debug, Clone)]
pub struct NamespacesFile {
    path:       PathBuf,
    table:      NamespacesTable,
    exclusions: Gitignore,
}

impl NamespacesFile {
    /// The largest file that is read.
    const MAX_BYTES: usize = 16 * 1024 * 1024;
    /// The name of the file.
    pub const NAME: &str = ".namespaces";

    /// Read the file in `folder`, if there is one.
    ///
    /// # Errors
    ///
    /// [`ProjectError`].
    pub async fn read(folder: &Path) -> Result<Option<Self>, ProjectError> {
        let path = folder.join(Self::NAME);
        let text = Self::text(&path).await?;
        text.map(|text| Self::parse(path, &text)).transpose()
    }

    async fn text(path: &Path) -> Result<Option<String>, FsError> {
        async_fs_io::read_string_bounded_if_exists(path, Self::MAX_BYTES).await
    }

    fn parse(path: PathBuf, text: &str) -> Result<Self, ProjectError> {
        let table: NamespacesTable = match text.parse() {
            Ok(table) => table,
            Err(error) => {
                let error = Box::new(error);
                return Err(ProjectError::Line { path, error });
            },
        };
        // The patterns are relative to the folder, and so are the paths that
        // are matched.
        let mut exclusions = GitignoreBuilder::new("");
        for pattern in table.exclusions() {
            if let Err(error) = exclusions.add_line(None, pattern) {
                let (pattern, error) = (pattern.to_owned(), Box::new(error));
                return Err(ProjectError::Pattern { path, pattern, error });
            }
        }
        match exclusions.build() {
            Ok(exclusions) => Ok(Self { path, table, exclusions }),
            Err(error) => {
                let (pattern, error) = (String::new(), Box::new(error));
                Err(ProjectError::Pattern { path, pattern, error })
            },
        }
    }

    /// Where the file is.
    #[must_use]
    pub fn path(&self) -> &Path { &self.path }

    /// What the file says.
    #[must_use]
    pub const fn table(&self) -> &NamespacesTable { &self.table }

    /// The file with the local copy of the JSON-LD context `iri`, if a line
    /// names one. It is relative to the folder of this file.
    #[must_use]
    pub fn context(&self, iri: &str) -> Option<PathBuf> {
        let mut contexts = self.table.contexts();
        let context = contexts.find(|it| it.iri().as_str() == iri)?;
        let folder = self.path.parent().unwrap_or(Path::new(""));
        Some(folder.join(context.file()))
    }

    /// Whether a `!pattern` line excludes the file at `path`, an absolute
    /// path. The patterns are those of `.gitignore`, relative to the folder
    /// of this file; a file outside it is not excluded.
    #[must_use]
    pub fn excludes(&self, path: &Path) -> bool {
        let folder = self.path.parent().unwrap_or(Path::new(""));
        let Ok(relative) = path.strip_prefix(folder) else {
            return false;
        };
        self.exclusions
            .matched_path_or_any_parents(relative, false)
            .is_ignore()
    }
}
