//! [`Trailing`] — the comments at the end of a frame.

use {
    owl_manchester_codec::{Comment, CommentPlace, DocumentEvent, EventNumber},
    owl_structural_model::Axiom,
};

/// Finds the comments that belong to the frame above them.
///
/// ```text
/// Class: ex:Pot
///     SubClassOf: ex:Ware
///     # Also a class of its own?
///
/// Class: ex:Teapot
/// ```
///
/// For the reader of the codec, a comment belongs to what comes next. That is
/// another frame here, but the author indented the comment as the clauses above
/// it. So it goes to the last of those.
#[derive(Default)]
pub(super) struct Trailing {
    /// The events so far.
    count:         u64,
    /// Whether the last event is an axiom.
    is_axiom:      bool,
    /// Whether the last event starts something new directly after an axiom.
    follows_axiom: bool,
}

impl Trailing {
    pub(super) fn see(&mut self, event: &DocumentEvent) {
        self.count += 1;
        self.follows_axiom = self.is_axiom && Self::starts_anew(event);
        self.is_axiom = matches!(event, DocumentEvent::Axiom(_));
    }

    /// Whether `event` is certainly in no frame that was open before it.
    fn starts_anew(event: &DocumentEvent) -> bool {
        match event {
            DocumentEvent::End => true,
            DocumentEvent::Axiom(axiom) => {
                match &**axiom {
                    Axiom::Declaration { .. } => true,
                    // With two operands, it can be a clause.
                    Axiom::EquivalentClasses { classes, .. } |
                    Axiom::DisjointClasses { classes, .. } => classes.len() > 2,
                    Axiom::SameIndividual { individuals, .. } |
                    Axiom::DifferentIndividuals { individuals, .. } => {
                        individuals.len() > 2
                    },
                    _ => false,
                }
            },
            _ => false,
        }
    }

    /// Give the `comments` that were read with the last event their place.
    pub(super) fn place(&self, comments: &mut [(CommentPlace, Comment)]) {
        if !self.follows_axiom {
            return;
        }
        let last = EventNumber::new(self.count - 1);
        let before = EventNumber::new(self.count - 2);
        for (place, comment) in comments {
            if *place != CommentPlace::Above(last) {
                continue;
            }
            let is_indented = comment.indent().is_some_and(|it| it > 0);
            if !is_indented || comment.follows_empty_line() {
                return;
            }
            *place = CommentPlace::Above(before);
            // The empty line comes after the frame, not after the comment.
            let text = comment.text().to_owned();
            *comment = Comment::new(text, comment.position(), false);
        }
    }
}
