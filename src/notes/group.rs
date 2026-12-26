//! [`Group`] — comments that stand together.

use {
    super::CommentKind,
    crate::canonical::InSyntax,
    rdf_canonical_form::{Comment, DocumentPlace},
    rdf_structural_model::DocumentPosition,
};

/// Comments on lines that follow one another.
#[derive(Debug, Default)]
pub(super) struct Group {
    // bounded: `MAX_BYTES` and one comment.
    comments: Vec<(DocumentPlace, Comment)>,
    bytes:    usize,
    /// The last line, and whether an empty one follows.
    end:      Option<(u64, bool)>,
}

impl Group {
    /// A longer text is not a remark.
    const MAX_BYTES: usize = 64 * 1024;

    /// Whether `next` stands directly below the last comment.
    pub(super) fn goes_on_with(&self, next: &Comment) -> bool {
        self.end.is_none_or(|(line, is_detached)| {
            // At the top only a part of a directive can be between them.
            let is_next = next.position().line().get() <= line + 1;
            !is_detached && (is_next || self.is_at_start())
        })
    }

    pub(super) fn push(&mut self, place: DocumentPlace, comment: Comment) {
        let breaks = comment.text().matches('\n').count() as u64;
        let line = comment.position().line().get() + breaks;
        self.end = Some((line, comment.is_detached()));
        self.bytes += comment.text().len();
        self.comments.push((place, comment));
    }

    pub(super) const fn is_long(&self) -> bool { self.bytes > Self::MAX_BYTES }

    /// Whether it is at the top of the document.
    pub(super) fn is_at_start(&self) -> bool {
        matches!(
            self.comments.first(),
            Some((DocumentPlace::Start, _))
        )
    }

    /// The comments so far, with their places. More can follow.
    pub(super) fn take(&mut self) -> Vec<(DocumentPlace, Comment)> {
        std::mem::take(&mut self.comments)
    }

    /// Take those that XML cannot have. An empty line below the last one is
    /// then below the last of the others.
    pub(super) fn take_unfit(&mut self) -> Vec<(DocumentPlace, Comment)> {
        let is_detached = self.is_detached();
        let (fit, unfit) = std::mem::take(&mut self.comments)
            .into_iter()
            .partition(|(_, comment)| comment.fits_xml());
        self.comments = fit;
        if is_detached && let Some((place, last)) = self.comments.pop() {
            self.comments.push((place, last.detached()));
        }
        unfit
    }

    /// The comments behind the last one are left out, up to `line`. What
    /// follows them then stands directly below the last one, and an empty line
    /// below them is below the last one.
    pub(super) fn close_gap(&mut self, line: u64, is_detached: bool) {
        self.end = Some((line, is_detached));
        if is_detached && let Some((place, last)) = self.comments.pop() {
            self.comments.push((place, last.detached()));
        }
    }

    /// Where the first comment starts.
    pub(super) fn position(&self) -> Option<DocumentPosition> {
        self.comments.first().map(|(_, first)| first.position())
    }

    fn texts(&self) -> impl Iterator<Item = &str> {
        self.comments.iter().map(|(_, comment)| comment.text())
    }

    /// Whether an empty line separates it from what follows.
    pub(super) fn is_detached(&self) -> bool {
        self.end.is_some_and(|(_, is_detached)| is_detached)
    }

    /// The text of the note that says the same, if it is a remark.
    pub(super) async fn note(&self) -> Option<String> {
        if self.is_long() {
            return None;
        }
        let lines: Vec<&str> = self.texts().flat_map(str::lines).collect();
        if CommentKind::of(&lines).await != CommentKind::Prose {
            return None;
        }
        Some(self.text())
    }

    /// The words, without the marks and the indentation that all lines have.
    fn text(&self) -> String {
        let is_in_xml = self.texts().any(|it| it.contains('\n'));
        let parts: Vec<String> = if is_in_xml {
            // The first line starts after the mark, and the others below it.
            self.texts().map(Comment::unindented).collect()
        } else {
            let lines = self.texts().map(|it| it.trim_start_matches('#'));
            vec![Comment::aligned(&lines.collect::<Vec<_>>())]
        };
        parts.join("\n").trim_matches('\n').to_owned()
    }
}

#[cfg(test)]
mod tests {
    use {
        super::Group,
        rdf_canonical_form::{Comment, DocumentPlace},
        rdf_structural_model::DocumentPosition,
        std::num::NonZeroU64,
    };

    fn group(texts: &[&str]) -> Group {
        let mut group = Group::default();
        for (at, text) in texts.iter().enumerate() {
            let line = NonZeroU64::new(at as u64 + 1).unwrap();
            let position = DocumentPosition::new(at as u64, line);
            let comment = Comment::new((*text).to_owned(), position, false);
            group.push(DocumentPlace::Start, comment);
        }
        group
    }

    #[tokio::test]
    async fn marks_and_shared_indentation_go() {
        for (texts, note) in [
            (&[" One remark only. "][..], "One remark only."),
            (
                &[
                    "  Rules of our shop",
                    "    - pay in cash",
                    "",
                    "  - be nice  ",
                ],
                "Rules of our shop\n  - pay in cash\n\n- be nice",
            ),
            (
                &["# Two marks here", "#   or more"],
                "Two marks here\n  or more",
            ),
            (
                &[" The first order.\n       Paid in cash.\n         Twice. "],
                "The first order.\nPaid in cash.\n  Twice.",
            ),
            (&["\n   On its own line.\n"], "On its own line."),
        ] {
            assert_eq!(group(texts).note().await.as_deref(), Some(note));
        }
        assert_eq!(group(&[" Orders"]).note().await, None);
    }
}
