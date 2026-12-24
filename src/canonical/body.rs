//! [`Body`] — a document without its header.

use {
    crate::{DocumentSink, FormatError},
    async_fs_io::{AsyncFile, FsError, Operation, TempFile},
    std::path::Path,
    tokio::io::AsyncReadExt,
};

/// Keeps the body of a document until its header is known. A long one is kept
/// on disk.
pub(super) struct Body<'a> {
    scratch: &'a Path,
    // bounded: `IN_MEMORY` bytes and one part.
    end:     Vec<u8>,
    start:   Option<TempFile>,
}

impl<'a> Body<'a> {
    const IN_MEMORY: usize = 1024 * 1024;
    const PART: usize = 64 * 1024;

    pub(super) const fn new(scratch: &'a Path) -> Self {
        Self { scratch, end: Vec::new(), start: None }
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.start.is_none() && self.end.is_empty()
    }

    pub(super) async fn push(&mut self, part: &str) -> Result<(), FormatError> {
        self.end.extend_from_slice(part.as_bytes());
        if self.end.len() < Self::IN_MEMORY {
            return Ok(());
        }
        let file = match &mut self.start {
            Some(file) => file,
            None => self.start.insert(TempFile::create(self.scratch).await?),
        };
        file.file_mut()?.write_all(&self.end).await?;
        self.end.clear();
        Ok(())
    }

    /// Send everything to `sink`.
    pub(super) async fn send(
        mut self,
        sink: &mut impl DocumentSink,
    ) -> Result<(), FormatError> {
        if let Some(mut file) = self.start.take() {
            file.file_mut()?.flush().await?;
            let mut source = AsyncFile::open(file.path()).await?;
            let mut part = vec![0; Self::PART];
            loop {
                let count = source.read(&mut part).await.map_err(|error| {
                    FsError::io(Operation::Read, file.path(), error)
                })?;
                if count == 0 {
                    break;
                }
                let written = sink.write(&part[..count]).await;
                written.map_err(FormatError::Write)?;
            }
            drop(source);
            file.remove().await?;
        }
        sink.write(&self.end).await.map_err(FormatError::Write)
    }
}
