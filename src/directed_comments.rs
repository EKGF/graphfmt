//! [`DirectedComments`] — comments that can look different from what they say.

use {
    rdf_structural_model::DocumentPosition,
    std::{fmt, num::NonZeroU64},
};

/// Comments with a character that changes the direction of the text around it.
///
/// Those are the embeddings, overrides and isolates, U+202A to U+202E and
/// U+2066 to U+2069. With them, an editor can show the words of a comment in
/// another order than they are written, and also those behind it. In a string
/// they are written as codes, but no format has codes in comments. So the
/// comments stay as they are, and a person should look at them.
///
/// Other invisible characters do not count: they hide nothing. Neither do the
/// marks U+061C, U+200E and U+200F, which text in Arabic or Hebrew needs.
///
/// If there is any, it is displayed as a sentence about the first one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DirectedComments {
    count: u64,
    first: Option<First>,
}

/// The first such comment of a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct First {
    /// The byte where the comment starts.
    comment:   u64,
    /// The first such character in it, and its line.
    character: char,
    line:      NonZeroU64,
}

impl DirectedComments {
    pub(crate) const NONE: Self = Self { count: 0, first: None };

    /// Whether `character` changes the direction of the text around it. This
    /// is the only place that knows.
    const fn is_directing(character: char) -> bool {
        matches!(
            character,
            '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
    }

    /// How many there are.
    #[must_use]
    pub const fn count(&self) -> u64 { self.count }

    /// The first such character with its line in the source, if there is any.
    #[must_use]
    pub fn first(&self) -> Option<(NonZeroU64, char)> {
        self.first.map(|first| (first.line, first.character))
    }

    /// The bytes of `source`, from which these comments are, that can look
    /// different because of the first such character: from the start of the
    /// comment, or of its line in a longer comment, to the end of the line.
    /// The character changes nothing behind that.
    #[cfg(feature = "lsp")]
    pub(crate) fn first_place(
        &self,
        source: &str,
    ) -> Option<std::ops::Range<usize>> {
        let first = self.first?;
        let comment = usize::try_from(first.comment).ok()?;
        let comment = source.floor_char_boundary(comment);
        let at = comment + source[comment..].find(first.character)?;
        let line = source[..at].rfind(['\n', '\r']).map_or(0, |it| it + 1);
        let indentation =
            source[line..at].len() - source[line..at].trim_ascii_start().len();
        let rest = &source[at..];
        let end = rest.find(['\n', '\r']).unwrap_or(rest.len());
        let end = at + rest[..end].trim_ascii_end().len();
        Some(comment.max(line + indentation)..end)
    }

    /// The comment with this `text`, which starts at `position`, if it is one
    /// of them. Otherwise nothing.
    pub(crate) fn of(text: &str, position: DocumentPosition) -> Self {
        let mut characters = text.char_indices();
        let found = characters.find(|(_, it)| Self::is_directing(*it));
        let Some((at, character)) = found else {
            return Self::NONE;
        };
        let breaks = text[..at].matches('\n').count() as u64;
        let first = First {
            comment: position.byte_offset(),
            character,
            line: position.line().saturating_add(breaks),
        };
        Self { count: 1, first: Some(first) }
    }

    /// Add `others`. They do not have to be behind these in the source.
    pub(crate) fn add(&mut self, others: Self) {
        self.count += others.count;
        let first = [self.first, others.first].into_iter().flatten();
        self.first = first.min_by_key(|first| first.comment);
    }
}

impl fmt::Display for DirectedComments {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(first) = self.first else {
            return Ok(());
        };
        let code = u32::from(first.character);
        if self.count == 1 {
            return write!(
                f,
                "this comment has a character that changes the direction of \
                 the text (U+{code:04X}), so it can look different from what \
                 it says"
            );
        }
        write!(
            f,
            "{} comments have a character that changes the direction of the \
             text, so they can look different from what they say; this is the \
             first one (U+{code:04X})",
            self.count
        )
    }
}

#[cfg(test)]
mod tests {
    use {
        super::DirectedComments,
        rdf_canonical_form::InvisibleCharacters,
        rdf_structural_model::DocumentPosition,
        std::num::NonZeroU64,
    };

    fn line(line: u64) -> NonZeroU64 { NonZeroU64::new(line).unwrap() }

    fn comment(text: &str, at: u64) -> DirectedComments {
        DirectedComments::of(text, DocumentPosition::new(at * 100, line(at)))
    }

    #[test]
    fn only_embeddings_overrides_and_isolates_count() {
        let all = (char::MIN..=char::MAX)
            .filter(|it| comment(&it.to_string(), 1).count() == 1);
        let expected = ('\u{202A}'..='\u{202E}').chain('\u{2066}'..='\u{2069}');
        assert!(all.eq(expected.clone()));
        // In a string, each of them is written as a code.
        assert!(expected.clone().all(InvisibleCharacters::contains));
    }

    #[test]
    fn the_first_one_is_that_of_the_source() {
        let mut all = DirectedComments::NONE;
        for (text, at) in [
            ("a\u{2066}\u{2069}", 9),
            ("one\ntwo\nth\u{202E}ree\n\u{202C}", 3),
            ("a\u{202A}", 5),
            ("nothing here\u{200B}\u{200F}", 1),
        ] {
            all.add(comment(text, at));
        }
        assert_eq!(
            (all.count(), all.first()),
            (3, Some((line(5), '\u{202E}')))
        );
    }

    #[cfg(feature = "lsp")]
    #[test]
    fn the_place_is_what_can_look_different() {
        for (source, start, text, place) in [
            (
                "a . # \u{202E}b  \r\nc",
                4,
                " \u{202E}b  ",
                "# \u{202E}b",
            ),
            // The same character before the comment does not count.
            (
                "'\u{202E}' . # \u{202E}b",
                8,
                " \u{202E}b",
                "# \u{202E}b",
            ),
            (
                "<!-- a\n  b \u{2066}c -->\n",
                0,
                " a\n  b \u{2066}c ",
                "b \u{2066}c -->",
            ),
        ] {
            let position = DocumentPosition::new(start, line(1));
            let found = DirectedComments::of(text, position);
            assert_eq!(&source[found.first_place(source).unwrap()], place);
        }
        assert_eq!(DirectedComments::NONE.first_place("a"), None);
    }
}
