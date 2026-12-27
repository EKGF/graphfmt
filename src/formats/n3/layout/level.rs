//! [`Level`] — a pair of brackets, and the statement in it.

use {super::page::Page, rdf_n3_codec::Bracket};

/// How far a statement is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    /// There is none.
    Start,
    Subject,
    Verb,
    Object,
    /// Behind `;`.
    Semicolon,
    /// Behind `,`.
    Comma,
}

/// How a statement is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    /// On one line.
    Flat,
    /// On several lines, with one property, which goes on behind the subject.
    Run,
    /// With a line for each property.
    Broken,
}

/// What is inside a pair of brackets, or the whole document.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own about the lines"
)]
pub(super) struct Level {
    /// `None` for the document.
    pub(super) bracket:         Option<Bracket>,
    /// How far its lines are indented.
    pub(super) indent:          usize,
    /// Whether all of it is on one line.
    pub(super) is_flat:         bool,
    /// Whether nothing was written in it.
    pub(super) is_empty:        bool,
    pub(super) stage:           Stage,
    pub(super) style:           Style,
    /// How many properties the statement has so far.
    pub(super) verbs:           usize,
    /// Whether each value of this property has a line of its own.
    pub(super) is_list:         bool,
    /// Whether any property of the statement had such values.
    pub(super) had_list:        bool,
    /// Whether a property has a line of its own, not that of the subject.
    pub(super) is_apart:        bool,
    /// Whether the statement is a list of names, such as `@forAll`.
    pub(super) is_directive:    bool,
    /// Whether the formulas of the statement never stay on a line. Both sides
    /// of a rule look the same.
    pub(super) breaks_formulas: bool,
    /// Whether the subject ends with a bracket on a line of its own.
    pub(super) is_subject_open: bool,
}

impl Level {
    pub(super) const fn new(
        bracket: Option<Bracket>,
        indent: usize,
        is_flat: bool,
    ) -> Self {
        Self {
            bracket,
            indent,
            is_flat,
            is_empty: true,
            stage: Stage::Start,
            style: if is_flat { Style::Flat } else { Style::Broken },
            verbs: 0,
            is_list: false,
            had_list: false,
            is_apart: false,
            is_directive: false,
            breaks_formulas: false,
            is_subject_open: false,
        }
    }

    /// Whether statements stand in it, with a period behind each.
    pub(super) const fn has_statements(&self) -> bool {
        matches!(self.bracket, None | Some(Bracket::Formula))
    }

    pub(super) const fn is_member_list(&self) -> bool {
        matches!(self.bracket, Some(Bracket::List))
    }

    /// Whether it is one triple, such as `<< … >>`.
    pub(super) const fn is_triple(&self) -> bool {
        matches!(self.bracket, Some(it) if Self::is_triple_in(it))
    }

    /// Whether `bracket` is around one triple.
    pub(super) const fn is_triple_in(bracket: Bracket) -> bool {
        matches!(
            bracket,
            Bracket::TripleTerm | Bracket::ReifiedTriple
        )
    }

    /// Whether separators can come next.
    pub(super) fn is_open(&self) -> bool { self.stage != Stage::Start }

    /// The statement is complete.
    pub(super) const fn finish(&mut self) {
        let Self { bracket, indent, is_flat, .. } = *self;
        *self = Self {
            is_empty: false,
            ..Self::new(bracket, indent, is_flat)
        };
    }

    /// Whether the period has a line of its own, behind a `;`.
    pub(super) fn ends_alone(&self) -> bool {
        self.stage == Stage::Semicolon ||
            (self.style != Style::Flat &&
                !self.is_directive &&
                (self.verbs > 1 || self.had_list || self.is_apart))
    }

    /// Where a line starts that is not the first of a property.
    pub(super) const fn hanging(&self) -> usize {
        if self.is_subject_open {
            self.indent
        } else {
            self.indent + Page::INDENT
        }
    }

    /// Where the lines of properties start.
    pub(super) const fn properties(&self) -> usize {
        if self.has_statements() {
            self.indent + Page::INDENT
        } else {
            self.indent
        }
    }

    /// Where values start that have lines of their own.
    pub(super) fn values(&self) -> usize {
        match self.style {
            Style::Broken => self.properties() + Page::INDENT,
            Style::Flat | Style::Run => self.indent + Page::INDENT,
        }
    }

    /// Where a comment starts that has a line of its own.
    pub(super) fn comments(&self) -> usize {
        match self.stage {
            Stage::Start => self.indent,
            Stage::Semicolon => self.properties(),
            Stage::Comma if self.is_list => self.values(),
            _ if self.is_member_list() => self.indent,
            _ => self.hanging(),
        }
    }
}
