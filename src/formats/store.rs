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

    /// The last bytes, at most `count` of them.
    pub(in crate::formats) async fn end(
        &mut self,
        count: u64,
    ) -> Result<Vec<u8>, FormatError> {
        let kept = self.end.len() as u64;
        let from = self.length.saturating_sub(count);
        // bounded: `count` bytes.
        let mut end = Vec::new();
        if let Some(file) = &mut self.start &&
            from < self.length - kept
        {
            file.flush().await?;
            file.seek(SeekFrom::Start(from)).await?;
            let read = file.read_to_end(&mut end).await;
            read.map_err(FormatError::Write)?;
        }
        let missing = (self.length - from) - end.len() as u64;
        let missing = usize::try_from(missing).unwrap_or(usize::MAX);
        let start = self.end.len().saturating_sub(missing);
        end.extend_from_slice(&self.end[start..]);
        Ok(end)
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

#[cfg(test)]
mod tests {
    use {super::Store, tokio::io::AsyncReadExt};

    /// The end can be in memory, on disk, or in both.
    #[tokio::test]
    async fn the_end_is_the_same_wherever_it_is() {
        const COUNT: u64 = Store::PART as u64;
        for length in [
            0,
            10,
            Store::PART + 1,
            Store::IN_MEMORY,
            Store::IN_MEMORY + 10,
            Store::IN_MEMORY + 2 * Store::PART,
        ] {
            // bounded: `length` bytes. No part looks like another one.
            let bytes: Vec<u8> =
                (0_u32..).flat_map(u32::to_le_bytes).take(length).collect();
            let mut store = Store::new(&std::env::temp_dir());
            for part in bytes.chunks(Store::PART) {
                store.push(part).await.unwrap();
            }
            let expected = &bytes[length.saturating_sub(Store::PART)..];
            assert!(
                store.end(COUNT).await.unwrap() == expected,
                "{length}"
            );
            let mut all = Vec::new();
            let mut reader = store.read().await.unwrap();
            reader.read_to_end(&mut all).await.unwrap();
            assert!(all == bytes, "{length}");
        }
    }
}
