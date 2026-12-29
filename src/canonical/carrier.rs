//! [`CommentCarrier`] — takes comments to another syntax.

use {
    crate::{DirectedComments, Syntax, formats::CommentMarks},
    rdf_canonical_form::Comment,
    rdf_structural_model::DocumentPosition,
};

/// Comments of the source that the new document does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LeftOutComments {
    count: u64,
    first: Option<DocumentPosition>,
}

impl LeftOutComments {
    pub(crate) const NONE: Self = Self { count: 0, first: None };

    /// How many there are.
    #[must_use]
    pub const fn count(&self) -> u64 { self.count }

    /// Where the first one starts, if there is any.
    #[must_use]
    pub const fn first(&self) -> Option<DocumentPosition> { self.first }

    /// How many there are, for a message.
    pub(crate) fn in_words(&self) -> String {
        match self.count {
            1 => "this comment".to_owned(),
            count => format!("{count} comments"),
        }
    }

    pub(crate) fn add(&mut self, comment: &Comment) {
        self.add_at(comment.position());
    }

    /// Add one that starts at `position`.
    pub(crate) fn add_at(&mut self, position: DocumentPosition) {
        self.count += 1;
        let is_first = self
            .first
            .is_none_or(|first| position.byte_offset() < first.byte_offset());
        if is_first {
            self.first = Some(position);
        }
    }
}

impl Syntax {
    /// Why it cannot have a comment that it cannot have.
    pub(crate) fn comment_limits(self) -> String {
        match self.format().comments {
            Some(_) => {
                "XML allows no `--` and no control characters in a comment"
                    .to_owned()
            },
            None => format!("{self} has no comments"),
        }
    }
}

/// Takes comments from one syntax to another. The words stay the same.
#[derive(Debug, Clone, Copy)]
pub(super) struct CommentCarrier {
    from:     Syntax,
    to:       Syntax,
    lost:     LeftOutComments,
    directed: DirectedComments,
}

impl CommentCarrier {
    pub(super) const fn new((from, to): (Syntax, Syntax)) -> Self {
        Self {
            from,
            to,
            lost: LeftOutComments::NONE,
            directed: DirectedComments::NONE,
        }
    }

    /// Whether the new document can have comments on its prefixes.
    pub(super) const fn keeps_prefixes(&self) -> bool {
        self.to.format().has_prefix_comments
    }

    pub(super) const fn lost(&self) -> LeftOutComments { self.lost }

    /// Those that the new document has and that can look different from what
    /// they say. A comment that becomes a note does not come here: in the
    /// string, the character is a code.
    pub(super) const fn directed(&self) -> DirectedComments { self.directed }

    /// The comment as the new syntax has it, or nothing if it cannot.
    pub(super) fn carry(&mut self, comment: Comment) -> Option<Comment> {
        let directed = DirectedComments::of(comment.text(), comment.position());
        let carried = self.translate(comment)?;
        self.directed.add(directed);
        Some(carried)
    }

    fn translate(&mut self, comment: Comment) -> Option<Comment> {
        let from = self.from.format().comments?;
        let text = match (from, self.to.format().comments) {
            (CommentMarks::Hash, Some(CommentMarks::Xml)) => {
                // The end mark needs a space, as the start has one.
                let text = comment.text().trim_end();
                comment.fits_xml().then(|| format!("{text} "))
            },
            (CommentMarks::Xml, Some(CommentMarks::Hash)) => {
                Some(Self::in_lines(comment.text()))
            },
            (CommentMarks::Hash, Some(CommentMarks::Hash)) |
            (CommentMarks::Xml, Some(CommentMarks::Xml)) => {
                return Some(comment);
            },
            (_, None) => None,
        };
        let Some(text) = text else {
            self.lost.add(&comment);
            return None;
        };
        let (position, is_detached) =
            (comment.position(), comment.is_detached());
        Some(Comment::new(text, position, is_detached))
    }

    /// One line for each line, with a space after the mark. The indentation
    /// that all lines share is that of the element in XML.
    fn in_lines(text: &str) -> String {
        let text = Comment::unindented(text);
        let lines = text.lines().map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!(" {line}")
            }
        });
        lines.collect::<Vec<_>>().join("\n")
    }
}

/// What the syntaxes ask of a comment.
pub(crate) trait InSyntax {
    /// Whether XML can have it.
    fn fits_xml(&self) -> bool;

    /// The same with an empty line below it.
    fn detached(self) -> Self;

    /// The text without the indentation that the lines have in common. The
    /// first line starts after the mark, and the others below it.
    fn unindented(text: &str) -> String;

    /// `lines` without the indentation that they have in common.
    fn aligned(lines: &[&str]) -> String;
}

impl InSyntax for Comment {
    fn fits_xml(&self) -> bool {
        let is_allowed = |letter: char| {
            matches!(
                letter,
                '\t' | ' '..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' |
                '\u{10000}'..
            )
        };
        !self.text().contains("--") && self.text().chars().all(is_allowed)
    }

    fn detached(self) -> Self {
        Self::new(self.text().to_owned(), self.position(), true)
    }

    fn unindented(text: &str) -> String {
        let mut lines = text.lines();
        let first = lines.next().unwrap_or_default().trim();
        let rest = Self::aligned(&lines.collect::<Vec<_>>());
        [first, rest.trim_end()].join("\n").trim().to_owned()
    }

    fn aligned(lines: &[&str]) -> String {
        let indent = lines
            .iter()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.len() - line.trim_start_matches([' ', '\t']).len())
            .min()
            .unwrap_or(0);
        let lines = lines.iter().map(|line| {
            // An empty line can be shorter.
            line.get(indent..).unwrap_or_default().trim_end()
        });
        lines.collect::<Vec<_>>().join("\n")
    }
}

#[cfg(test)]
mod tests {
    use {
        super::CommentCarrier,
        crate::Syntax::{RdfXml, Turtle},
        rdf_canonical_form::Comment,
        rdf_structural_model::DocumentPosition,
        std::num::NonZeroU64,
    };

    #[test]
    fn the_words_stay_and_the_marks_fit() {
        let line = NonZeroU64::new(7).unwrap();
        for (from, to, text, expected) in [
            (Turtle, RdfXml, " in euros", Some(" in euros ")),
            (Turtle, RdfXml, " minus -", Some(" minus - ")),
            (Turtle, RdfXml, " one -- two", None),
            (Turtle, RdfXml, " bell \u{7}", None),
            (Turtle, Turtle, " one -- two", Some(" one -- two")),
            (RdfXml, Turtle, " in euros ", Some(" in euros")),
            (RdfXml, Turtle, "in euros", Some(" in euros")),
            (
                RdfXml,
                Turtle,
                "\n    one\n\n      two\n  ",
                Some(" one\n\n   two"),
            ),
        ] {
            let mut carrier = CommentCarrier::new((from, to));
            let position = DocumentPosition::new(40, line);
            let comment = Comment::new(text.to_owned(), position, false);
            let result = carrier.carry(comment);
            assert_eq!(result.as_ref().map(Comment::text), expected);
            let lost = carrier.lost();
            assert_eq!(lost.count(), u64::from(expected.is_none()));
            assert_eq!(lost.first().is_some(), expected.is_none());
        }
    }
}
