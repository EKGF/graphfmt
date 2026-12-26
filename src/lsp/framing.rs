//! [`MessageLimit`] — bounds the messages of the client.

use {
    std::{
        io,
        pin::Pin,
        task::{Context, Poll, ready},
    },
    tokio::io::{AsyncRead, ReadBuf},
};

/// Passes on the bytes of a reader, and fails at the head of a message that is
/// too long. The protocol library would reserve the memory first.
pub(super) struct MessageLimit<R> {
    inner: R,
    // bounded: by `HEAD_BYTES`.
    line:  Vec<u8>,
    /// The bytes of the message in the head that is being read.
    next:  u64,
    /// The bytes of the current message that are still to come.
    body:  u64,
}

impl<R> MessageLimit<R> {
    /// The longest line in the head of a message.
    const HEAD_BYTES: usize = 1024;
    /// The longest message. Escapes make a text longer than the document.
    const MESSAGE_BYTES: u64 = 256 * 1024 * 1024;

    pub(super) const fn new(inner: R) -> Self {
        Self { inner, line: Vec::new(), next: 0, body: 0 }
    }

    fn observe(&mut self, mut part: &[u8]) -> io::Result<()> {
        while let Some(&byte) = part.first() {
            if self.body > 0 {
                let size = usize::try_from(self.body).unwrap_or(usize::MAX);
                let size = size.min(part.len());
                self.body -= size as u64;
                part = &part[size..];
                continue;
            }
            part = &part[1..];
            if byte == b'\n' {
                self.end_line()?;
            } else if self.line.len() < Self::HEAD_BYTES {
                self.line.push(byte);
            } else {
                return Err(Self::refused("the head of a message is too long"));
            }
        }
        Ok(())
    }

    fn end_line(&mut self) -> io::Result<()> {
        let line = std::mem::take(&mut self.line);
        let line = line.trim_ascii();
        if line.is_empty() {
            self.body = std::mem::take(&mut self.next);
            return Ok(());
        }
        // The protocol library reports every other fault in a head.
        let length = std::str::from_utf8(line)
            .ok()
            .and_then(|line| line.split_once(':'))
            .filter(|(name, _)| name.eq_ignore_ascii_case("Content-Length"))
            .and_then(|(_, length)| length.trim().parse().ok());
        if let Some(length) = length {
            if length > Self::MESSAGE_BYTES {
                return Err(Self::refused("a message is longer than 256 MiB"));
            }
            self.next = length;
        }
        Ok(())
    }

    fn refused(reason: &str) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, reason)
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for MessageLimit<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buffer.filled().len();
        ready!(Pin::new(&mut self.inner).poll_read(context, buffer))?;
        let observed = self.observe(&buffer.filled()[before..]);
        if observed.is_err() {
            // A read that fails gives no bytes.
            buffer.set_filled(before);
        }
        Poll::Ready(observed)
    }
}

#[cfg(test)]
mod tests {
    use {super::MessageLimit, tokio::io::AsyncReadExt};

    async fn read(input: &str) -> std::io::Result<String> {
        let mut output = String::new();
        MessageLimit::new(input.as_bytes())
            .read_to_string(&mut output)
            .await?;
        Ok(output)
    }

    #[tokio::test]
    async fn a_message_that_is_too_long_is_refused_at_its_head() {
        let first = "Content-Length: 5\r\nContent-Type: x\r\n\r\n{\r\n\r\n";
        for (next, is_accepted) in [
            ("Content-Length: 268435456\r\n\r\n", true),
            ("Content-Length: 268435457\r\n\r\n", false),
            ("content-length: 99999999999\r\n\r\n", false),
        ] {
            let input = format!("{first}{next}");
            let output = read(&input).await;
            assert_eq!(output.is_ok(), is_accepted, "{next}: {output:?}");
        }
        assert!(read(&"x".repeat(2000)).await.is_err());
    }
}
