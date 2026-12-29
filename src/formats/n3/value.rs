//! [`Value`] — what a string or an IRI says, whatever codes it has.

use std::str::Chars;

/// A string with its quotes, or an IRI with its angle brackets, as a document
/// writes it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Value<'t>(&'t str);

/// A character, as far as it matters how it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    /// A character, written as itself or as a code.
    Character(char),
    /// A backslash with this character behind it, which is no code.
    Escape(char),
}

/// Reads the units of a value.
struct Units<'t>(Chars<'t>);

impl<'t> Value<'t> {
    pub(super) const fn new(text: &'t str) -> Self { Self(text) }

    fn units(self) -> Units<'t> { Units(self.0.chars()) }

    /// Whether both have the same characters. Only whether a character is
    /// written as a code can differ, and not the quotes or other escapes.
    pub(super) fn says_as(self, other: Value<'_>) -> bool {
        self.0 == other.0 || self.units().eq(other.units())
    }

    /// The text with the characters themselves instead of their codes.
    pub(super) fn decoded(self) -> String {
        let mut text = String::with_capacity(self.0.len());
        for unit in self.units() {
            match unit {
                Unit::Character(character) => text.push(character),
                Unit::Escape(character) => text.extend(['\\', character]),
            }
        }
        text
    }
}

impl Units<'_> {
    /// The character whose code has `length` digits, which come next.
    fn code(&mut self, length: usize) -> Option<char> {
        let (digits, rest) = self.0.as_str().split_at_checked(length)?;
        if !digits.bytes().all(|it| it.is_ascii_hexdigit()) {
            return None;
        }
        let code = u32::from_str_radix(digits, 16).ok()?;
        let character = char::from_u32(code)?;
        self.0 = rest.chars();
        Some(character)
    }
}

impl Iterator for Units<'_> {
    type Item = Unit;

    fn next(&mut self) -> Option<Unit> {
        let first = self.0.next()?;
        if first != '\\' {
            return Some(Unit::Character(first));
        }
        // Without anything behind it, it stands for itself.
        let Some(kind) = self.0.next() else {
            return Some(Unit::Character(first));
        };
        let character = match kind {
            'b' => Some('\u{8}'),
            'f' => Some('\u{C}'),
            'u' => self.code(4),
            'U' => self.code(8),
            _ => None,
        };
        Some(character.map_or(Unit::Escape(kind), Unit::Character))
    }
}
