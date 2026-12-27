//! [`Log`] — the tokens of a document, on disk when there are many.

use {
    super::record::{Record, Span},
    async_fs_io::{AsyncFile, FsError, Operation},
    rdf_jsonld_codec::JsonToken,
    std::{
        io::{self, SeekFrom},
        path::PathBuf,
    },
};

/// Bytes that are only added to. The last ones can still change.
pub(super) struct Log {
    scratch: PathBuf,
    file:    Option<AsyncFile>,
    /// The bytes in the file.
    filed:   u64,
    /// The bytes that may stay in memory.
    most:    usize,
    // bounded: `most` bytes and one token, or one member of a sort.
    tail:    Vec<u8>,
}

impl Log {
    pub(super) const fn new(scratch: PathBuf, most: usize) -> Self {
        Self {
            most,
            scratch,
            file: None,
            filed: 0,
            tail: Vec::new(),
        }
    }

    pub(super) const fn end(&self) -> u64 {
        self.filed + self.tail.len() as u64
    }

    pub(super) fn token(&mut self, token: &JsonToken) {
        Record::write(token, &mut self.tail);
    }

    pub(super) fn elsewhere(&mut self, span: &Span) {
        if !span.is_empty() {
            Record::write_elsewhere(span, &mut self.tail);
        }
    }

    pub(super) fn bytes(&mut self, bytes: &[u8]) {
        self.tail.extend_from_slice(bytes);
    }

    /// Move the bytes in memory to the file if there are many. They cannot
    /// change after that.
    pub(super) async fn relieve(&mut self) -> Result<(), FsError> {
        if self.tail.len() < self.most {
            return Ok(());
        }
        let file = if let Some(file) = &mut self.file {
            file
        } else {
            let file = AsyncFile::anonymous(&self.scratch).await?;
            self.file.insert(file)
        };
        file.write_all(&self.tail).await?;
        self.filed += self.tail.len() as u64;
        self.tail.clear();
        Ok(())
    }

    /// Whether everything from `start` on can still change.
    pub(super) const fn can_change(&self, start: u64) -> bool {
        start >= self.filed
    }

    /// Put only the `spans` after `start`, in their order. All of them can
    /// still change.
    pub(super) fn rearrange<'a>(
        &mut self,
        start: u64,
        spans: impl Iterator<Item = &'a Span>,
    ) {
        let start = self.index(start);
        let mut arranged = Vec::with_capacity(self.tail.len() - start);
        for span in spans {
            let span = self.index(span.start)..self.index(span.end);
            arranged.extend_from_slice(&self.tail[span]);
        }
        self.tail.truncate(start);
        self.tail.append(&mut arranged);
    }

    /// Take `span` out, if it is the end and can still change.
    pub(super) fn take(&mut self, span: &Span) -> Option<Vec<u8>> {
        if span.end != self.end() || !self.can_change(span.start) {
            return None;
        }
        let start = self.index(span.start);
        Some(self.tail.split_off(start))
    }

    fn index(&self, at: u64) -> usize {
        usize::try_from(at - self.filed).expect("the tail is in memory")
    }

    /// Read what was written.
    pub(super) async fn read(mut self) -> Result<LogReader, FsError> {
        if let Some(file) = &mut self.file {
            file.flush().await?;
        }
        Ok(LogReader { log: self, blocks: Vec::new() })
    }
}

/// Reads any part of a [`Log`].
pub(super) struct LogReader {
    log:    Log,
    /// The blocks of the file that were used last, the latest at the end.
    // bounded: `BLOCKS` of them.
    blocks: Vec<(u64, Vec<u8>)>,
}

impl LogReader {
    /// Together more than an object can have that was put in order by
    /// reference although it is short.
    const BLOCKS: usize = 48;
    const BLOCK_BYTES: u64 = 64 * 1024;

    /// Put the `length` bytes from `at` on in `bytes`.
    pub(super) async fn read(
        &mut self,
        mut at: u64,
        length: u64,
        bytes: &mut Vec<u8>,
    ) -> Result<(), FsError> {
        let end = at + length;
        while at < end.min(self.log.filed) {
            let block = self.block(at / Self::BLOCK_BYTES).await?;
            let start = Self::small(at % Self::BLOCK_BYTES);
            let wanted = Self::small((end - at).min(Self::BLOCK_BYTES));
            let part = &block[start..block.len().min(start + wanted)];
            bytes.extend_from_slice(part);
            at += part.len() as u64;
        }
        if at < end {
            let part = self.log.index(at)..self.log.index(end);
            bytes.extend_from_slice(&self.log.tail[part]);
        }
        Ok(())
    }

    /// The block with this `number`.
    async fn block(&mut self, number: u64) -> Result<&[u8], FsError> {
        let found = self.blocks.iter().rposition(|it| it.0 == number);
        let block = if let Some(index) = found {
            if index + 1 == self.blocks.len() {
                return Ok(&self.blocks[index].1);
            }
            self.blocks.remove(index)
        } else {
            let mut bytes = if self.blocks.len() == Self::BLOCKS {
                self.blocks.remove(0).1
            } else {
                Vec::new()
            };
            let start = number * Self::BLOCK_BYTES;
            let length = Self::BLOCK_BYTES.min(self.log.filed - start);
            bytes.resize(Self::small(length), 0);
            if let Some(file) = &mut self.log.file {
                file.seek(SeekFrom::Start(start)).await?;
                file.read_exact(&mut bytes).await?;
            }
            (number, bytes)
        };
        self.blocks.push(block);
        Ok(self.blocks.last().map_or(&[], |it| &it.1))
    }

    /// Something else is in the file than was written.
    pub(super) fn damaged(&self) -> FsError {
        let error = io::Error::new(
            io::ErrorKind::InvalidData,
            "a temporary file was changed by another program",
        );
        FsError::io(Operation::Read, &self.log.scratch, error)
    }

    fn small(length: u64) -> usize {
        usize::try_from(length).expect("a block fits in memory")
    }
}
