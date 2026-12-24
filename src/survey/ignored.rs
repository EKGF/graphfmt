//! [`Ignored`] — the files that Git ignores.

use {
    crate::ProjectError,
    ignore::{
        Match,
        gitignore::{Gitignore, GitignoreBuilder},
    },
    std::{
        path::{Path, PathBuf},
        sync::Arc,
    },
};

/// The `.gitignore` file of a folder, with those of the folders above.
#[derive(Debug)]
pub(super) struct Ignored {
    folder: PathBuf,
    rules:  Gitignore,
    above:  Option<Arc<Self>>,
}

impl Ignored {
    /// The largest file that is read.
    const MAX_BYTES: usize = 1024 * 1024;
    /// The name of the file.
    const NAME: &str = ".gitignore";

    /// The files above `folder`, up to the root of its repository.
    pub(super) async fn above(
        folder: &Path,
    ) -> Result<Option<Arc<Self>>, ProjectError> {
        // bounded: one per folder above.
        let mut folders = Vec::new();
        for path in folder.ancestors() {
            if path != folder {
                folders.push(path);
            }
            if async_fs_io::try_exists(path.join(".git")).await? {
                let mut found = None;
                for path in folders.into_iter().rev() {
                    found = Self::within(path, found).await?;
                }
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// What counts inside `folder`, given what counts outside.
    pub(super) async fn within(
        folder: &Path,
        above: Option<Arc<Self>>,
    ) -> Result<Option<Arc<Self>>, ProjectError> {
        let path = folder.join(Self::NAME);
        let limit = Self::MAX_BYTES;
        let text = async_fs_io::read_string_bounded_if_exists(path, limit);
        let Some(text) = text.await? else {
            return Ok(above);
        };
        let mut rules = GitignoreBuilder::new("");
        for line in text.lines() {
            // As Git does, go on after a line that is not a pattern.
            let _ = rules.add_line(None, line);
        }
        let rules = rules.build().unwrap_or_else(|_| Gitignore::empty());
        let folder = folder.to_owned();
        Ok(Some(Arc::new(Self { folder, rules, above })))
    }

    /// Whether Git ignores `path`. The folder it is in is not ignored.
    pub(super) fn has(&self, path: &Path, is_folder: bool) -> bool {
        let mut next = Some(self);
        while let Some(level) = next {
            let relative = path.strip_prefix(&level.folder).unwrap_or(path);
            // The nearest file that has a pattern for it decides.
            match level.rules.matched(relative, is_folder) {
                Match::Ignore(_) => return true,
                Match::Whitelist(_) => return false,
                Match::None => next = level.above.as_deref(),
            }
        }
        false
    }
}
