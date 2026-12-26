//! [`Workshop`] — what the formatters need while they work.

use {
    super::job::Formatters,
    crate::FormatBudget,
    async_fs_io::{FsError, TempDir},
    sort_governor::{SorterConfig, SorterHandle, StaticPressure},
    std::{path::Path, sync::Arc},
};

/// The formatters, with the one sorter that they share and the folder for
/// their temporary files.
pub(crate) struct Workshop {
    formatters: Formatters,
    scratch:    TempDir,
}

impl Workshop {
    /// The files that the sorts may have open at the same time. Every common
    /// system allows at least 256 per process.
    const OPEN_FILES: u32 = 64;
    /// The memory for the sorts of all documents. Larger ones spill to disk.
    const SORT_BYTES: u64 = 256 * 1024 * 1024;

    /// A workshop with a new folder in `root`. Must run on a Tokio runtime.
    pub(crate) async fn open(root: &Path) -> Result<Self, FsError> {
        let scratch = TempDir::create_private(root, "graphfmt").await?;
        let sorter = SorterHandle::spawn(
            SorterConfig::from_fd_limit(4 * Self::OPEN_FILES),
            Self::OPEN_FILES,
            Arc::new(StaticPressure::new(Self::SORT_BYTES, 0)),
            scratch.path().to_owned(),
        );
        let budget = FormatBudget::default();
        let formatters = Formatters::new(&sorter, scratch.path(), budget);
        Ok(Self { formatters, scratch })
    }

    pub(crate) const fn formatters(&self) -> &Formatters { &self.formatters }

    pub(super) fn scratch(&self) -> &Path { self.scratch.path() }

    /// Whether the folder is still there. Some systems remove temporary files
    /// after a few days, and a language server can run for longer.
    #[cfg(feature = "lsp")]
    pub(crate) async fn is_usable(&self) -> Result<bool, FsError> {
        async_fs_io::try_exists(self.scratch.path()).await
    }

    /// Remove the folder.
    pub(crate) async fn close(self) -> Result<(), FsError> {
        drop(self.formatters);
        self.scratch.remove().await
    }
}
