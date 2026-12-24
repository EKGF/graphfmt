//! [`DocumentSink`] — where the formatted document goes.

use {
    std::io,
    tokio::io::{AsyncWrite, AsyncWriteExt},
};

/// Takes a formatted document in parts. The formatter waits for each part, so
/// a slow sink slows the formatter down.
pub trait DocumentSink: Send {
    /// Take the next part.
    fn write(
        &mut self,
        part: &[u8],
    ) -> impl Future<Output = io::Result<()>> + Send;
}

/// A sink that writes to a Tokio writer. It does not flush.
#[derive(Debug)]
pub struct WriterSink<W>(pub W);

impl<W: AsyncWrite + Unpin + Send> DocumentSink for WriterSink<W> {
    async fn write(&mut self, part: &[u8]) -> io::Result<()> {
        self.0.write_all(part).await
    }
}
