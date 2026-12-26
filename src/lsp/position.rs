//! [`Encoding`] and [`Cursor`] — places in a text, as the protocol counts.

use async_lsp::lsp_types::{
    ClientCapabilities,
    Position,
    PositionEncodingKind,
};

/// In what the client counts the characters of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Encoding {
    Utf8,
    /// What every client has to know.
    Utf16,
}

impl Encoding {
    /// UTF-8 if the client offers it, because then there is nothing to count.
    pub(super) fn negotiate(client: &ClientCapabilities) -> Self {
        let offered = client
            .general
            .as_ref()
            .and_then(|general| general.position_encodings.as_ref());
        match offered {
            Some(all) if all.contains(&PositionEncodingKind::UTF8) => {
                Self::Utf8
            },
            _ => Self::Utf16,
        }
    }

    pub(super) const fn kind(self) -> PositionEncodingKind {
        match self {
            Self::Utf8 => PositionEncodingKind::UTF8,
            Self::Utf16 => PositionEncodingKind::UTF16,
        }
    }

    /// The length of a part of a line.
    fn length(self, text: &str) -> u32 {
        let length = match self {
            Self::Utf8 => text.len(),
            Self::Utf16 => text.encode_utf16().count(),
        };
        u32::try_from(length).unwrap_or(u32::MAX)
    }

    /// The byte offset in `line` that `length` stands for. Past the end it is
    /// the end, and within a character it is the start of that character.
    fn offset(self, line: &str, length: u32) -> usize {
        let mut left = length as usize;
        for (offset, character) in line.char_indices() {
            let size = match self {
                Self::Utf8 => character.len_utf8(),
                Self::Utf16 => character.len_utf16(),
            };
            if left < size {
                return offset;
            }
            left -= size;
        }
        line.len()
    }
}

/// A place in a text that only moves forward. Lines end with `\n`, `\r\n` or
/// `\r`, as the protocol has it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Cursor<'a> {
    text:       &'a str,
    encoding:   Encoding,
    line:       u32,
    line_start: usize,
}

impl<'a> Cursor<'a> {
    pub(super) const fn new(text: &'a str, encoding: Encoding) -> Self {
        Self { text, encoding, line: 0, line_start: 0 }
    }

    /// Move to the byte `offset`, which is not before the last one and not
    /// within a character or a line end.
    pub(super) fn position(&mut self, offset: usize) -> Position {
        while let Some(next) = self.next_line() &&
            next <= offset
        {
            self.line += 1;
            self.line_start = next;
        }
        let before = &self.text[self.line_start..offset];
        Position::new(self.line, self.encoding.length(before))
    }

    /// Move to `position`, which is not before the last one, and return its
    /// byte offset. There is none on a line that the text does not have; the
    /// line after the last one stands for the end.
    pub(super) fn offset(&mut self, position: Position) -> Option<usize> {
        while self.line < position.line {
            let Some(next) = self.next_line() else {
                let is_next = position.line == self.line + 1;
                return is_next.then_some(self.text.len());
            };
            self.line += 1;
            self.line_start = next;
        }
        let line = &self.text[self.line_start..];
        let line = &line[..Self::line_end(line).unwrap_or(line.len())];
        let within = self.encoding.offset(line, position.character);
        Some(self.line_start + within)
    }

    /// Where the next line starts.
    fn next_line(&self) -> Option<usize> {
        let line = &self.text[self.line_start..];
        let end = Self::line_end(line)?;
        let size = if line[end..].starts_with("\r\n") {
            2
        } else {
            1
        };
        Some(self.line_start + end + size)
    }

    fn line_end(line: &str) -> Option<usize> {
        line.bytes().position(|byte| matches!(byte, b'\n' | b'\r'))
    }
}

#[cfg(test)]
mod tests {
    use {
        super::{Cursor, Encoding},
        async_lsp::lsp_types::Position,
    };

    /// U+1F600 takes four bytes, two units of UTF-16.
    const TEXT: &str = "a\u{1F600}b\r\n\u{E9}c\rd\n";

    #[test]
    fn a_place_goes_both_ways() {
        for (offset, line, utf_8, utf_16) in [
            (0, 0, 0, 0),
            (1, 0, 1, 1),
            (5, 0, 5, 3),
            (6, 0, 6, 4),
            (8, 1, 0, 0),
            (10, 1, 2, 1),
            (11, 1, 3, 2),
            (12, 2, 0, 0),
            (13, 2, 1, 1),
            (14, 3, 0, 0),
        ] {
            for (encoding, character) in
                [(Encoding::Utf8, utf_8), (Encoding::Utf16, utf_16)]
            {
                let position = Position::new(line, character);
                let mut cursor = Cursor::new(TEXT, encoding);
                assert_eq!(cursor.position(offset), position, "{offset}");
                let mut cursor = Cursor::new(TEXT, encoding);
                assert_eq!(cursor.offset(position), Some(offset));
            }
        }
    }

    #[test]
    fn a_place_outside_the_text_is_moved_or_refused() {
        for (line, character, offset) in [
            // Past the end of the line, before the line end.
            (0, 99, Some(6)),
            // Within the two units of a character.
            (0, 2, Some(1)),
            // The line after the last one is the end.
            (4, 0, Some(14)),
            (5, 0, None),
        ] {
            let mut cursor = Cursor::new(TEXT, Encoding::Utf16);
            let position = Position::new(line, character);
            assert_eq!(cursor.offset(position), offset, "{position:?}");
        }
    }
}
