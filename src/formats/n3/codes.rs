//! [`Codes`] — writes characters that nobody sees as codes.

use {rdf_canonical_form::InvisibleCharacters, std::borrow::Cow};

/// Writes the characters of [`InvisibleCharacters`] as codes in a string with
/// its quotes, or in an IRI with its angle brackets. Nothing else in Notation3
/// can have codes.
///
/// [`Proof`](super::proof::Proof) does not use this, so that it can find an
/// error here.
pub(super) struct Codes;

impl Codes {
    /// `text` with the codes. Everything else stays as the author wrote it,
    /// also tabs and line ends.
    pub(super) fn write(text: &str) -> Cow<'_, str> {
        let mut written = String::new();
        // What comes before `start` is written, and before `seen` is looked at.
        let (mut start, mut seen) = (0, 0);
        while let Some((offset, character)) =
            InvisibleCharacters::first_in(&text[seen..])
        {
            let at = seen + offset;
            seen = at + character.get().len_utf8();
            let code = match character.get() {
                '\t' | '\n' | '\r' => continue,
                // The short forms, as in Turtle. An IRI has no controls.
                '\u{8}' => "\\b".to_owned(),
                '\u{C}' => "\\f".to_owned(),
                _ => character.to_string(),
            };
            written.push_str(&text[start..at]);
            written.push_str(&code);
            start = seen;
        }
        if start == 0 {
            return Cow::Borrowed(text);
        }
        written.push_str(&text[start..]);
        Cow::Owned(written)
    }
}
