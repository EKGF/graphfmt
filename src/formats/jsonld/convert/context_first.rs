//! [`ContextFirst`] — a document with its context before its graph.

use {
    super::{
        outline::LateContext,
        shared::{Shared, SharedReader},
    },
    crate::FormatError,
    rdf_jsonld_codec::DecodeError,
    rdf_structural_model::DocumentPosition,
    std::{
        io,
        pin::Pin,
        task::{Context, Poll, ready},
    },
    tokio::io::{AsyncRead, AsyncReadExt, ReadBuf},
};

/// Where the parts of a document go whose context comes after its graph. JSON
/// gives the order of members no meaning.
///
/// The context goes to the front, on the line of the `{`. Where it was, there
/// are blanks, so that everything else stays on its line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Move {
    /// After the `{` of the document.
    front:  u64,
    /// The context, with a comma after it and without line ends.
    // bounded: `Self::MOST` bytes.
    moved: Vec<u8>,
    /// The comma before it, and its end.
    gap:    (u64, u64),
    /// Where it was.
    origin: DocumentPosition,
    /// Where its lines started, in bytes from its start.
    // bounded: by the bytes of the context.
    lines: Vec<u64>,
}

impl Move {
    /// A longer context stays where it is: the reader has its own limit.
    const MOST: u64 = 16 * 1024 * 1024;
    const PART: usize = 64 * 1024;

    /// Read the context, whose place is `late`.
    pub(super) async fn read(
        document: &Shared,
        late: LateContext,
    ) -> Result<Option<Self>, FormatError> {
        if late.next - late.start > Self::MOST {
            return Ok(None);
        }
        let mut source = document.read().await?;
        let mut origin = DocumentPosition::START;
        let mut comma = None;
        let mut left = late.start;
        let mut part = vec![0; Self::PART];
        while left > 0 {
            let most = usize::try_from(left).unwrap_or(usize::MAX);
            let size = most.min(part.len());
            Self::fill(&mut source, &mut part[..size]).await?;
            let read = &part[..size];
            if let Some(at) = read.iter().rposition(|byte| *byte == b',') {
                comma = Some(late.start - left + at as u64);
            }
            origin = origin.after(read);
            left -= size as u64;
        }
        let size = usize::try_from(late.next - late.start).unwrap_or(0);
        let mut moved = vec![0; size];
        Self::fill(&mut source, &mut moved).await?;
        // A comma can come before the next name.
        let value = moved.trim_ascii_end();
        let value = value.strip_suffix(b",").unwrap_or(value);
        let length = value.trim_ascii_end().len();
        moved.truncate(length);
        let gap = (
            comma.unwrap_or(late.start),
            late.start + moved.len() as u64,
        );
        let mut lines = Vec::new();
        for (at, byte) in moved.iter_mut().enumerate() {
            if matches!(byte, b'\n' | b'\r') {
                if *byte == b'\n' {
                    lines.push(at as u64 + 1);
                }
                // No string of JSON has one as it is.
                *byte = b' ';
            }
        }
        moved.push(b',');
        Ok(Some(Self {
            front: late.front,
            moved,
            gap,
            origin,
            lines,
        }))
    }

    async fn fill(
        source: &mut SharedReader,
        part: &mut [u8],
    ) -> Result<(), FormatError> {
        match source.read_exact(part).await {
            Ok(_) => Ok(()),
            Err(error) => {
                let error = DecodeError::Io(error).into();
                Err(FormatError::Read { error, position: None })
            },
        }
    }

    /// Where `position` in the new text is in the document.
    pub(super) fn origin(
        &self,
        position: DocumentPosition,
    ) -> DocumentPosition {
        let offset = position.byte_offset();
        let Some(inside) = offset.checked_sub(self.front) else {
            return position;
        };
        let length = self.moved.len() as u64;
        if inside >= length {
            return DocumentPosition::new(offset - length, position.line());
        }
        let ends = self.lines.partition_point(|start| *start <= inside);
        DocumentPosition::new(
            self.origin.byte_offset() + inside,
            self.origin.line().saturating_add(ends as u64),
        )
    }
}

/// Reads a document, with its context first if it has a [`Move`].
pub(super) struct ContextFirst {
    source: SharedReader,
    moved:  Option<Move>,
    /// The bytes read of the document, and of the context that is moved.
    count:  u64,
    given:  usize,
}

impl ContextFirst {
    pub(super) const fn new(source: SharedReader, moved: Option<Move>) -> Self {
        Self { source, moved, count: 0, given: 0 }
    }
}

impl AsyncRead for ContextFirst {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = &mut *self;
        let Some(moved) = &this.moved else {
            return Pin::new(&mut this.source).poll_read(context, buffer);
        };
        if this.count == moved.front && this.given < moved.moved.len() {
            let rest = &moved.moved[this.given..];
            let size = rest.len().min(buffer.remaining());
            buffer.put_slice(&rest[..size]);
            this.given += size;
            return Poll::Ready(Ok(()));
        }
        // Up to the `{`, nothing after it may be read.
        let most = if this.count < moved.front {
            let left = moved.front - this.count;
            usize::try_from(left).unwrap_or(usize::MAX)
        } else {
            usize::MAX
        };
        let size = buffer.remaining().min(most);
        let mut part = ReadBuf::new(buffer.initialize_unfilled_to(size));
        ready!(Pin::new(&mut this.source).poll_read(context, &mut part))?;
        let read = part.filled_mut();
        for (offset, byte) in (this.count..).zip(read.iter_mut()) {
            let is_gap = (moved.gap.0..moved.gap.1).contains(&offset);
            if is_gap && *byte != b'\n' {
                *byte = b' ';
            }
        }
        let size = read.len();
        this.count += size as u64;
        buffer.advance(size);
        Poll::Ready(Ok(()))
    }
}
