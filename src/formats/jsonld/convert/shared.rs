//! [`Shared`] — a document that a reader reads while its owner keeps it.

use {
    crate::formats::store::{Store, StoreReader},
    async_fs_io::FsError,
    std::{
        io,
        pin::Pin,
        sync::{Arc, Mutex, PoisonError},
        task::{Context, Poll},
    },
    tokio::io::{AsyncRead, ReadBuf},
};

/// A document that can be read again after its reader is gone. One is read at a
/// time.
pub(super) struct Shared(Arc<Mutex<Option<StoreReader<Store>>>>);

/// Reads a [`Shared`] document.
pub(super) struct SharedReader(Arc<Mutex<Option<StoreReader<Store>>>>);

impl Shared {
    pub(super) async fn new(store: Store) -> Result<Self, FsError> {
        let reader = store.into_reader().await?;
        Ok(Self(Arc::new(Mutex::new(Some(reader)))))
    }

    /// Read it from the start.
    pub(super) async fn read(&self) -> Result<SharedReader, FsError> {
        let taken = Self::lock(&self.0).take();
        if let Some(reader) = taken {
            let reader = reader.into_store().into_reader().await?;
            *Self::lock(&self.0) = Some(reader);
        }
        Ok(SharedReader(Arc::clone(&self.0)))
    }

    /// Nothing can be half done when a thread that has the lock fails.
    fn lock<T>(place: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        place.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl AsyncRead for SharedReader {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match Shared::lock(&self.0).as_mut() {
            Some(reader) => Pin::new(reader).poll_read(context, buffer),
            // It could not be read from the start again.
            None => Poll::Ready(Err(io::ErrorKind::BrokenPipe.into())),
        }
    }
}
