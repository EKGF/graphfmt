//! [`Store`] — a document that is read more than once.

use {
    crate::{DocumentSink, FormatError},
    async_fs_io::{AsyncFile, FsError},
    std::{
        io::{self, SeekFrom},
        path::{Path, PathBuf},
        pin::Pin,
        task::{Context, Poll},
    },
    tokio::io::{AsyncRead, AsyncReadExt, ReadBuf},
};

/// Keeps a document. A long one is kept on disk, in a file without a name.
pub(super) struct Store {
    scratch: PathBuf,
    // bounded: `IN_MEMORY` bytes and one part.
    end:     Vec<u8>,
    start:   Option<AsyncFile>,
}

impl Store {
    const IN_MEMORY: usize = 1024 * 1024;
    const PART: usize = 64 * 1024;

    pub(super) fn new(scratch: &Path) -> Self {
        Self {
            scratch: scratch.to_owned(),
            end:     Vec::new(),
            start:   None,
        }
    }

    /// A store with all of `source`.
    pub(super) async fn filled(
        scratch: &Path,
        mut source: impl AsyncRead + Unpin + Send,
    ) -> Result<Self, FormatError> {
        let mut store = Self::new(scratch);
        let mut part = vec![0; Self::PART];
        loop {
            let count = source.read(&mut part).await.map_err(|error| {
                FormatError::Read {
                    error:    rdf_n3_codec::ReadError::Io(error).into(),
                    position: None,
                }
            })?;
            if count == 0 {
                return Ok(store);
            }
            store.push(&part[..count]).await?;
        }
    }

    pub(super) async fn push(&mut self, part: &[u8]) -> Result<(), FsError> {
        self.end.extend_from_slice(part);
        if self.end.len() < Self::IN_MEMORY {
            return Ok(());
        }
        let file = if let Some(file) = &mut self.start {
            file
        } else {
            let file = AsyncFile::anonymous(&self.scratch).await?;
            self.start.insert(file)
        };
        file.write_all(&self.end).await?;
        self.end.clear();
        Ok(())
    }

    /// Read it from the start. Nothing may be added after this.
    pub(super) async fn read(&mut self) -> Result<StoreReader<'_>, FsError> {
        if let Some(file) = &mut self.start {
            file.flush().await?;
            file.seek(SeekFrom::Start(0)).await?;
        }
        Ok(StoreReader {
            start:      self.start.as_mut(),
            end:        &self.end,
            has_waited: false,
        })
    }

    /// Send everything to `sink`.
    pub(super) async fn send(
        mut self,
        sink: &mut impl DocumentSink,
    ) -> Result<(), FormatError> {
        let mut source = self.read().await?;
        let mut part = vec![0; Self::PART];
        loop {
            let count =
                source.read(&mut part).await.map_err(FormatError::Write)?;
            if count == 0 {
                return Ok(());
            }
            let written = sink.write(&part[..count]).await;
            written.map_err(FormatError::Write)?;
        }
    }
}

/// Reads a [`Store`]. It lets other tasks run between two parts, so that a
/// formatter can be stopped.
pub(super) struct StoreReader<'a> {
    start:      Option<&'a mut AsyncFile>,
    end:        &'a [u8],
    has_waited: bool,
}

impl AsyncRead for StoreReader<'_> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if let Some(file) = &mut self.start {
            let before = buffer.filled().len();
            let read = Pin::new(&mut **file).poll_read(context, buffer);
            let is_done = matches!(read, Poll::Ready(Ok(()))) &&
                buffer.filled().len() == before &&
                buffer.remaining() > 0;
            if !is_done {
                return read;
            }
            self.start = None;
        }
        if !std::mem::replace(&mut self.has_waited, true) {
            context.waker().wake_by_ref();
            return Poll::Pending;
        }
        self.has_waited = false;
        let size = self.end.len().min(buffer.remaining()).min(Store::PART / 2);
        let (part, rest) = self.end.split_at(size);
        buffer.put_slice(part);
        self.end = rest;
        Poll::Ready(Ok(()))
    }
}
