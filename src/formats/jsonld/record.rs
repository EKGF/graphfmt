//! [`Record`] — a token as the log keeps it.

use {rdf_jsonld_codec::JsonToken, std::ops::Range};

/// Where something is in the log.
pub(super) type Span = Range<u64>;

/// What the log has at a place.
#[derive(Debug)]
pub(super) enum Record {
    Token(JsonToken),
    /// What is there goes on somewhere else, and comes back here.
    Elsewhere(Span),
}

/// The first byte of a record. A text or a span follows some of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Tag {
    StartObject,
    StartArray,
    End,
    True,
    False,
    Null,
    Name,
    String,
    Number,
    Elsewhere,
}

impl Tag {
    const ALL: [Self; 10] = [
        Self::StartObject,
        Self::StartArray,
        Self::End,
        Self::True,
        Self::False,
        Self::Null,
        Self::Name,
        Self::String,
        Self::Number,
        Self::Elsewhere,
    ];

    pub(super) fn of(byte: u8) -> Option<Self> {
        Self::ALL.get(usize::from(byte)).copied()
    }

    /// Whether the length of a text and the text follow.
    pub(super) const fn has_text(self) -> bool {
        matches!(self, Self::Name | Self::String | Self::Number)
    }
}

impl Record {
    /// Append `token` to `log`.
    pub(super) fn write(token: &JsonToken, log: &mut Vec<u8>) {
        let (tag, text) = match token {
            JsonToken::StartObject => (Tag::StartObject, None),
            JsonToken::StartArray => (Tag::StartArray, None),
            JsonToken::End => (Tag::End, None),
            JsonToken::Boolean(true) => (Tag::True, None),
            JsonToken::Boolean(false) => (Tag::False, None),
            JsonToken::Null => (Tag::Null, None),
            JsonToken::Name(name) => (Tag::Name, Some(name.as_written())),
            JsonToken::String(text) => (Tag::String, Some(text.as_written())),
            JsonToken::Number(number) => (Tag::Number, Some(number.as_str())),
        };
        log.push(tag as u8);
        if let Some(text) = text {
            log.extend((text.len() as u64).to_le_bytes());
            log.extend(text.as_bytes());
        }
    }

    /// Append that the log goes on at `span`.
    pub(super) fn write_elsewhere(span: &Span, log: &mut Vec<u8>) {
        log.push(Tag::Elsewhere as u8);
        log.extend(span.start.to_le_bytes());
        log.extend(span.end.to_le_bytes());
    }
}
