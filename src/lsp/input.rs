//! [`Input`] and [`Output`] — documents in memory.

use {
    crate::DocumentSink,
    std::{
        io,
        pin::Pin,
        sync::Arc,
        task::{Context, Poll},
    },
    tokio::io::{AsyncRead, ReadBuf},
};

/// The text of a document as a source. Unlike a slice it lets other tasks run
/// between two parts, so that a formatter can be stopped.
pub(super) struct Input {
    text:       Arc<String>,
    done:       usize,
    has_waited: bool,
}

impl Input {
    const PART: usize = 32 * 1024;

    pub(super) const fn new(text: Arc<String>) -> Self {
        Self { text, done: 0, has_waited: false }
    }
}

impl AsyncRead for Input {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if !std::mem::replace(&mut self.has_waited, true) {
            context.waker().wake_by_ref();
            return Poll::Pending;
        }
        self.has_waited = false;
        let left = &self.text.as_bytes()[self.done..];
        let size = left.len().min(buffer.remaining()).min(Self::PART);
        buffer.put_slice(&left[..size]);
        self.done += size;
        Poll::Ready(Ok(()))
    }
}

/// The formatted document.
#[derive(Default)]
pub(super) struct Output {
    // bounded: by `MAX_BYTES`.
    text: Vec<u8>,
}

impl Output {
    /// Four times as long as the longest text that may be open.
    const MAX_BYTES: usize = 256 * 1024 * 1024;

    pub(super) fn into_text(self) -> String {
        String::from_utf8(self.text).expect("the writers write UTF-8")
    }
}

impl DocumentSink for Output {
    async fn write(&mut self, part: &[u8]) -> io::Result<()> {
        if self.text.len() + part.len() > Self::MAX_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "the formatted document is longer than 256 MiB",
            ));
        }
        self.text.extend_from_slice(part);
        tokio::task::yield_now().await;
        Ok(())
    }
}
