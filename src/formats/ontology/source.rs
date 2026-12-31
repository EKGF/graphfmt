//! [`Source`] — a document to read, once or twice.

use {
    crate::formats::store::{Store, StoreReader},
    std::{
        io,
        pin::Pin,
        task::{Context, Poll},
    },
    tokio::io::{AsyncRead, ReadBuf},
};

/// A document as it came, or one that is kept because it was read already.
pub(super) enum Source<R> {
    Direct(R),
    Kept(Box<StoreReader<Store>>),
}

impl<R: AsyncRead + Unpin> AsyncRead for Source<R> {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Direct(source) => Pin::new(source).poll_read(context, buffer),
            Self::Kept(source) => Pin::new(source).poll_read(context, buffer),
        }
    }
}
