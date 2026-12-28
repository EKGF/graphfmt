//! [`DirectedComments`] — comments that can look different from what they say.

use {rdf_structural_model::DocumentPosition, std::num::NonZeroU64};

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DirectedComments {
    count: u64,
    first: Option<(NonZeroU64, char)>,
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
    pub const fn first(&self) -> Option<(NonZeroU64, char)> { self.first }

    /// The comment with this `text`, which starts at `position`, if it is one
    /// of them. Otherwise nothing.
    pub(crate) fn of(text: &str, position: DocumentPosition) -> Self {
        let mut characters = text.char_indices();
        let found = characters.find(|(_, it)| Self::is_directing(*it));
        let Some((at, character)) = found else {
            return Self::NONE;
        };
        let breaks = text[..at].matches('\n').count() as u64;
        let line = position.line().saturating_add(breaks);
        Self { count: 1, first: Some((line, character)) }
    }

    /// Add `others`. They do not have to be behind these in the source.
    pub(crate) fn add(&mut self, others: Self) {
        self.count += others.count;
        let first = [self.first, others.first].into_iter().flatten();
        self.first = first.min_by_key(|(line, _)| *line);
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
        DirectedComments::of(text, DocumentPosition::new(0, line(at)))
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
}
