//! [`GeneratedComments`] — the comments that the OWL API writes itself.

use {crate::LeftOutComments, owl_functional_codec::Comment};

/// Recognizes the comments that the OWL API, and so Protégé and ROBOT, write
/// into every document in this syntax. They say nothing that the axioms do not
/// say:
///
/// - the banner above a section, such as `#   Classes`;
/// - the heading above the axioms about an entity, such as `# Class: ex:Cup
///   (cup)`.
///
/// Only their exact shapes count, as the source code of versions 4 and 5 has
/// them. An empty line follows each of them.
pub(super) struct GeneratedComments {
    left_out: LeftOutComments,
}

impl GeneratedComments {
    const KINDS: [&str; 6] = [
        "Annotation Property",
        "Class",
        "Data Property",
        "Datatype",
        "Individual",
        "Object Property",
    ];
    /// The columns of the lines around a banner.
    const RULE: usize = 28;
    const SECTIONS: [&str; 6] = [
        "Annotation Properties",
        "Classes",
        "Data Properties",
        "Datatypes",
        "Named Individuals",
        "Object Properties",
    ];

    pub(super) const fn new() -> Self {
        Self { left_out: LeftOutComments::NONE }
    }

    /// Those that were left out.
    pub(super) const fn left_out(&self) -> LeftOutComments { self.left_out }

    /// Leave them out of the comments above one axiom.
    pub(super) fn sift(&mut self, comments: &mut Vec<Comment>) {
        let mut kept = Vec::with_capacity(comments.len());
        let mut rest = comments.as_slice();
        while let Some((first, others)) = rest.split_first() {
            let count = Self::generated(rest);
            if count == 0 {
                kept.push(first.clone());
                rest = others;
                continue;
            }
            for comment in &rest[..count] {
                self.left_out.add_at(comment.position());
            }
            rest = &rest[count..];
        }
        *comments = kept;
    }

    /// How many of the first `comments` were generated together.
    fn generated(comments: &[Comment]) -> usize {
        match comments {
            [top, name, end, ..] if Self::is_banner(top, name, end) => 3,
            [first, ..] if Self::is_heading(first) => 1,
            _ => 0,
        }
    }

    fn is_banner(top: &Comment, name: &Comment, end: &Comment) -> bool {
        let line = |it: &Comment| it.position().line().get();
        let is_one = !top.is_detached() &&
            !name.is_detached() &&
            end.is_detached() &&
            line(name) == line(top) + 1 &&
            line(end) == line(name) + 1;
        is_one &&
            Self::is_rule(top) &&
            Self::is_rule(end) &&
            name.text()
                .trim_end()
                .strip_prefix("   ")
                .is_some_and(|it| Self::SECTIONS.contains(&it))
    }

    /// The first `#` is the mark of the comment.
    fn is_rule(comment: &Comment) -> bool {
        let line = comment.text().trim_end();
        line.len() == Self::RULE - 1 && line.bytes().all(|it| it == b'#')
    }

    /// Such as ` Class: ex:Cup (cup)`: the kind of the entity, its name with a
    /// prefix or in full, and its label.
    fn is_heading(comment: &Comment) -> bool {
        let parts = comment
            .text()
            .trim_end()
            .strip_prefix(' ')
            .and_then(|it| it.strip_suffix(')'))
            .and_then(|it| it.split_once(": "));
        let Some((kind, entity)) = parts else {
            return false;
        };
        let is_name = |it: &str| {
            let is_full = it.starts_with('<') && it.ends_with('>');
            !it.contains(char::is_whitespace) && (is_full || it.contains(':'))
        };
        comment.is_detached() &&
            Self::KINDS.contains(&kind) &&
            entity
                .split_once(" (")
                .is_some_and(|(name, _)| is_name(name))
    }
}
