//! [`NoteTaker`] — turns comments into notes while a document is read.

use {
    super::{
        group::Group,
        ledger::{EditorialNote, EditorialNotes, NoteLedger},
        ontologies::Ontologies,
    },
    crate::{FormatError, Syntax},
    iri_rfc3987::Iri,
    rdf_canonical_form::{Comment, CommentPlace, DocumentPlace},
    rdf_structural_model::{Literal, Subject, Term, Triple},
    sort_governor::SorterHandle,
};

/// What becomes of comments that stand together.
pub(crate) enum Taken {
    /// They stay, at these places.
    Kept(Vec<(DocumentPlace, Comment)>),
    /// They are this statement now.
    Note(Box<Triple>),
}

/// Turns the comments above named subjects into notes, and those at the top
/// of the document into notes about its ontology. It looks at the comments
/// that stand together, and gives them back in the order of the source.
pub(crate) struct NoteTaker {
    syntax:     (Syntax, Syntax),
    ledger:     NoteLedger,
    ontologies: Ontologies,
    /// What the comments in `group` are about.
    subject:    Option<Iri<String>>,
    group:      Group,
    converted:  u64,
}

impl NoteTaker {
    const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

    /// A taker for a document in the syntax `from` that becomes one in the
    /// syntax `to`.
    pub(crate) fn new(
        sorter: SorterHandle,
        (from, to): (Syntax, Syntax),
    ) -> Self {
        Self {
            syntax:     (from, to),
            ledger:     NoteLedger::new(sorter),
            ontologies: Ontologies::default(),
            subject:    None,
            group:      Group::default(),
            converted:  0,
        }
    }

    /// See a statement of the source.
    pub(crate) async fn see(
        &mut self,
        triple: &Triple,
    ) -> Result<(), FormatError> {
        self.ontologies.see(triple);
        if triple.predicate().as_str() != EditorialNote::PROPERTY {
            return Ok(());
        }
        let (Subject::Iri(subject), Term::Literal(note)) =
            (triple.subject(), triple.object())
        else {
            return Ok(());
        };
        if *note == Literal::string(note.lexical()) {
            let (subject, text) = (subject.as_str(), note.lexical());
            self.ledger.add(subject, text, None).await?;
        }
        Ok(())
    }

    pub(crate) fn reads_turtle(&self) -> bool {
        self.syntax.0 == Syntax::Turtle
    }

    /// The only ontology of the document, if it has a name.
    pub(crate) fn ontology(&self) -> Option<&Iri<String>> {
        self.ontologies.only()
    }

    /// See a comment on a statement, a prefix or the end of the document.
    /// Returns what became of comments, of this one too if that is known.
    pub(crate) async fn take(
        &mut self,
        (place, comment): (DocumentPlace, Comment),
    ) -> Result<Vec<Taken>, FormatError> {
        let subject = match &place {
            DocumentPlace::Graph(place) => self.subject_below(place),
            _ => None,
        };
        self.take_about(subject, place, comment).await
    }

    /// See a comment at the top of the document, after everything else.
    pub(crate) async fn take_top(
        &mut self,
        comment: Comment,
    ) -> Result<Vec<Taken>, FormatError> {
        let ontology = self.ontology().cloned();
        self.take_about(ontology, DocumentPlace::Start, comment)
            .await
    }

    async fn take_about(
        &mut self,
        subject: Option<Iri<String>>,
        place: DocumentPlace,
        comment: Comment,
    ) -> Result<Vec<Taken>, FormatError> {
        // bounded: two at most.
        let mut taken = Vec::new();
        if self.subject != subject || !self.group.goes_on_with(&comment) {
            taken.extend(self.finish().await?);
        }
        if subject.is_none() {
            taken.push(Taken::Kept(vec![(place, comment)]));
            return Ok(taken);
        }
        self.subject = subject;
        self.group.push(place, comment);
        if self.group.is_long() {
            taken.push(Taken::Kept(self.group.take()));
        }
        Ok(taken)
    }

    /// The named subject below a comment at `place`. In RDF/XML a comment on
    /// the type is written above the element that has the name of the type, so
    /// it counts as one on the subject.
    fn subject_below(&self, place: &CommentPlace) -> Option<Iri<String>> {
        let is_type = |property: &Iri<String>| {
            self.syntax.1 == Syntax::RdfXml && property.as_str() == Self::TYPE
        };
        let is_above = match place {
            CommentPlace::Subject(_) => true,
            CommentPlace::Property(_, property) |
            CommentPlace::PropertyLine(_, property) => is_type(property),
            CommentPlace::Value(triple) | CommentPlace::ValueLine(triple) => {
                is_type(triple.predicate())
            },
            CommentPlace::End(_) => false,
        };
        match place.subject() {
            Subject::Iri(subject) if is_above => Some(subject.clone()),
            _ => None,
        }
    }

    /// Decide about the comments that wait.
    pub(crate) async fn finish(
        &mut self,
    ) -> Result<Option<Taken>, FormatError> {
        let Some(subject) = self.subject.take() else {
            return Ok(None);
        };
        let mut group = std::mem::take(&mut self.group);
        let note = if self.is_about_subject(&group) {
            group.note().await
        } else {
            None
        };
        let Some((text, first)) = note.zip(group.position()) else {
            return Ok(Some(Taken::Kept(group.take())));
        };
        let place = (first.line().get(), first.byte_offset());
        self.ledger
            .add(subject.as_str(), &text, Some(place))
            .await?;
        self.converted += group.take().len() as u64;
        let property = Iri::parse_owned(EditorialNote::PROPERTY.to_owned())
            .expect("this is an IRI");
        let note = Term::Literal(Literal::string(text));
        let note = Triple::new(Subject::Iri(subject), property, note);
        Ok(Some(Taken::Note(Box::new(note))))
    }

    /// Whether comments are about the one subject that follows, and not about
    /// a part of the document or a prefix.
    fn is_about_subject(&self, group: &Group) -> bool {
        if group.is_at_start() {
            // In Turtle, what stands directly above the first prefix can be
            // about that prefix.
            self.syntax.0 == Syntax::RdfXml || group.is_detached()
        } else {
            !group.is_detached()
        }
    }

    /// How many comments became notes, and which.
    pub(crate) async fn close(
        self,
    ) -> Result<(u64, EditorialNotes), FormatError> {
        Ok((self.converted, self.ledger.close().await?))
    }
}
