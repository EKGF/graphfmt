//! [`Walk`] — reads a log in its new order.

use {
    super::{
        log::LogReader,
        record::{Record, Span, Tag},
    },
    async_fs_io::FsError,
    rdf_jsonld_codec::{JsonNumber, JsonText, JsonToken},
};

/// Reads the tokens of a part of a log, and of the parts that it refers to.
pub(super) struct Walk {
    log:   LogReader,
    /// What is still to be read, the first one at the end.
    // bounded: two for each level of nesting.
    parts: Vec<Span>,
    bytes: Vec<u8>,
    /// The bytes since other tasks could run.
    since: u64,
}

impl Walk {
    const PAUSE: u64 = 64 * 1024;

    pub(super) fn new(log: LogReader, part: Span) -> Self {
        Self {
            log,
            parts: vec![part],
            bytes: Vec::new(),
            since: 0,
        }
    }

    pub(super) async fn next(&mut self) -> Result<Option<JsonToken>, FsError> {
        while let Some(part) = self.parts.last_mut() {
            if part.is_empty() {
                self.parts.pop();
                continue;
            }
            let at = part.start;
            let (record, length) = self.record(at).await?;
            self.since += length;
            if self.since >= Self::PAUSE {
                self.since = 0;
                tokio::task::yield_now().await;
            }
            if let Some(part) = self.parts.last_mut() {
                part.start += length;
            }
            match record {
                Record::Token(token) => return Ok(Some(token)),
                Record::Elsewhere(span) => self.parts.push(span),
            }
        }
        Ok(None)
    }

    /// The record at `at` and its length.
    async fn record(&mut self, at: u64) -> Result<(Record, u64), FsError> {
        let tag = self.read(at, 1).await?[0];
        let tag = Tag::of(tag).ok_or_else(|| self.log.damaged())?;
        if tag.has_text() {
            let length = self.number(at + 1).await?;
            let text = self.read(at + 9, length).await?.to_vec();
            let text =
                String::from_utf8(text).map_err(|_| self.log.damaged())?;
            let token = match tag {
                Tag::Name => JsonText::try_new(text).map(JsonToken::Name),
                Tag::String => JsonText::try_new(text).map(JsonToken::String),
                _ => JsonNumber::try_new(text).map(JsonToken::Number),
            };
            let token = token.map_err(|_| self.log.damaged())?;
            return Ok((Record::Token(token), 9 + length));
        }
        let token = match tag {
            Tag::StartObject => JsonToken::StartObject,
            Tag::StartArray => JsonToken::StartArray,
            Tag::End => JsonToken::End,
            Tag::Null => JsonToken::Null,
            Tag::Elsewhere => {
                let start = self.number(at + 1).await?;
                let end = self.number(at + 9).await?;
                return Ok((Record::Elsewhere(start..end), 17));
            },
            _ => JsonToken::Boolean(tag == Tag::True),
        };
        Ok((Record::Token(token), 1))
    }

    async fn number(&mut self, at: u64) -> Result<u64, FsError> {
        let bytes: Result<[u8; 8], _> = self.read(at, 8).await?.try_into();
        let bytes = bytes.map_err(|_| self.log.damaged())?;
        Ok(u64::from_le_bytes(bytes))
    }

    async fn read(&mut self, at: u64, length: u64) -> Result<&[u8], FsError> {
        self.bytes.clear();
        self.log.read(at, length, &mut self.bytes).await?;
        Ok(&self.bytes)
    }
}
