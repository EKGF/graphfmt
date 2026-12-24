//! [`Spool`] — a private file for standard input or output.

use {
    crate::DocumentSink,
    async_fs_io::{AsyncFile, FsError, TempFile},
    std::{io, path::Path},
    tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt},
};

/// Holds a stream on disk: the input, so that a failure can be located, and
/// the output, so that nothing of a failed document is printed.
pub(super) struct Spool(TempFile);

impl Spool {
    pub(super) async fn create(scratch: &Path) -> Result<Self, FsError> {
        TempFile::create(scratch).await.map(Self)
    }

    /// Fill the spool with everything from `source`.
    pub(super) async fn fill(
        &mut self,
        mut source: impl AsyncRead + Unpin + Send,
    ) -> io::Result<()> {
        let file = self.0.file_mut().map_err(io::Error::other)?;
        tokio::io::copy(&mut source, file).await?;
        file.flush().await.map_err(io::Error::other)
    }

    pub(super) fn path(&self) -> &Path { self.0.path() }

    /// Write everything in the spool to `target`.
    pub(super) async fn empty(
        mut self,
        target: &mut (impl AsyncWrite + Unpin + Send),
    ) -> io::Result<()> {
        let file = self.0.file_mut().map_err(io::Error::other)?;
        file.flush().await.map_err(io::Error::other)?;
        let mut source = AsyncFile::open(self.path())
            .await
            .map_err(io::Error::other)?;
        tokio::io::copy(&mut source, target).await?;
        target.flush().await?;
        self.0.remove().await.map_err(io::Error::other)
    }
}

impl DocumentSink for Spool {
    async fn write(&mut self, part: &[u8]) -> io::Result<()> {
        let file = self.0.file_mut().map_err(io::Error::other)?;
        file.write_all(part).await.map_err(io::Error::other)
    }
}
