//! [`Store`] — a document that is read more than once.

use {
    crate::{DocumentSink, FormatError, SourceError},
    async_fs_io::{AsyncFile, FsError},
    std::{
        borrow::BorrowMut,
        io::{self, SeekFrom},
        path::{Path, PathBuf},
        pin::Pin,
        task::{Context, Poll},
    },
    tokio::io::{AsyncRead, AsyncReadExt, ReadBuf},
};

/// Keeps a document. A long one is kept on disk, in a file without a name.
pub(in crate::formats) struct Store {
    scratch: PathBuf,
    // bounded: `IN_MEMORY` bytes and one part.
    end:     Vec<u8>,
    start:   Option<AsyncFile>,
    length:  u64,
}

impl Store {
    const IN_MEMORY: usize = 1024 * 1024;
    const PART: usize = 64 * 1024;

    pub(in crate::formats) fn new(scratch: &Path) -> Self {
        Self {
            scratch: scratch.to_owned(),
            end:     Vec::new(),
            start:   None,
            length:  0,
        }
    }

    /// Its bytes.
    pub(in crate::formats) const fn len(&self) -> u64 { self.length }

    /// A store with all of `source`. `failed` tells which error it is when
    /// `source` cannot be read.
    pub(in crate::formats) async fn filled(
        scratch: &Path,
        mut source: impl AsyncRead + Unpin + Send,
        failed: impl Fn(io::Error) -> SourceError + Send,
    ) -> Result<Self, FormatError> {
        let mut store = Self::new(scratch);
        let mut part = vec![0; Self::PART];
        loop {
            let count = source.read(&mut part).await.map_err(|error| {
                FormatError::Read { error: failed(error), position: None }
            })?;
            if count == 0 {
                return Ok(store);
            }
            store.push(&part[..count]).await?;
        }
    }

    pub(in crate::formats) async fn push(
        &mut self,
        part: &[u8],
    ) -> Result<(), FsError> {
        self.end.extend_from_slice(part);
        self.length += part.len() as u64;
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
    pub(in crate::formats) async fn read(
        &mut self,
    ) -> Result<StoreReader<&mut Self>, FsError> {
        self.rewind().await?;
        Ok(StoreReader::new(self))
    }

    /// The same for a reader that owns the store.
    pub(in crate::formats) async fn into_reader(
        mut self,
    ) -> Result<StoreReader<Self>, FsError> {
        self.rewind().await?;
        Ok(StoreReader::new(self))
    }

    async fn rewind(&mut self) -> Result<(), FsError> {
        if let Some(file) = &mut self.start {
            file.flush().await?;
            file.seek(SeekFrom::Start(0)).await?;
        }
        Ok(())
    }

    /// Send everything to `sink`.
    pub(in crate::formats) async fn send(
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
pub(in crate::formats) struct StoreReader<S> {
    store:      S,
    is_at_end:  bool,
    /// What was read of the end.
    count:      usize,
    has_waited: bool,
}

impl<S> StoreReader<S> {
    const fn new(store: S) -> Self {
        Self {
            store,
            is_at_end: false,
            count: 0,
            has_waited: false,
        }
    }

    pub(in crate::formats) fn into_store(self) -> S { self.store }
}

impl<S: BorrowMut<Store> + Unpin> AsyncRead for StoreReader<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = &mut *self;
        let store = this.store.borrow_mut();
        if !this.is_at_end &&
            let Some(file) = &mut store.start
        {
            let before = buffer.filled().len();
            let read = Pin::new(file).poll_read(context, buffer);
            let is_done = matches!(read, Poll::Ready(Ok(()))) &&
                buffer.filled().len() == before &&
                buffer.remaining() > 0;
            if !is_done {
                return read;
            }
        }
        this.is_at_end = true;
        if !std::mem::replace(&mut this.has_waited, true) {
            context.waker().wake_by_ref();
            return Poll::Pending;
        }
        this.has_waited = false;
        let rest = &store.end[this.count..];
        let size = rest.len().min(buffer.remaining()).min(Store::PART / 2);
        buffer.put_slice(&rest[..size]);
        this.count += size;
        Poll::Ready(Ok(()))
    }
}
