//! [`NoteTaker`] — turns comments into notes while a document is read.

use {
    super::{
        group::Group,
        ledger::{EditorialNote, EditorialNotes, NoteLedger},
        ontologies::Ontologies,
        owl_api::{Gap, OwlApiComments, Placed},
    },
    crate::{
        FormatError,
        LeftOutComments,
        Syntax,
        formats::{CommentMarks, PrefixUse},
        graph_name::ToGraphName,
    },
    iri_rfc3987::Iri,
    rdf_canonical_form::{CommentPlace, DocumentPlace},
    rdf_structural_model::{GraphName, Literal, Quad, Subject, Term, Triple},
    sort_governor::SorterHandle,
};

/// What becomes of comments that stand together.
pub(crate) enum Taken {
    /// They stay, at these places.
    Kept(Vec<Placed>),
    /// They are this statement now.
    Note(Box<Quad>),
}

/// What a comment is about.
#[derive(Debug, Clone, PartialEq, Eq)]
struct About {
    graph:   GraphName,
    subject: Iri<String>,
    /// Whether it is on the type, and not above the subject. Such a comment
    /// is a remark of its own.
    is_type: bool,
}

/// Turns the comments above named subjects into notes, and those at the top
/// of the document into notes about its ontology. Those that the OWL API
/// generated are left out. It looks at the comments
/// that stand together, and gives them back in the order of the source.
pub(crate) struct NoteTaker {
    syntax:     (Syntax, Syntax),
    generated:  OwlApiComments,
    ledger:     NoteLedger,
    ontologies: Ontologies,
    /// What the comments in `group` are about.
    subject:    Option<About>,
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
            generated:  OwlApiComments::new(from),
            ledger:     NoteLedger::new(sorter),
            ontologies: Ontologies::default(),
            subject:    None,
            group:      Group::default(),
            converted:  0,
        }
    }

    /// See a statement of the source.
    pub(crate) async fn see(&mut self, quad: &Quad) -> Result<(), FormatError> {
        self.ontologies.see(quad);
        let triple = quad.triple();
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
            self.ledger.add(quad.graph(), subject, text, None).await?;
        }
        Ok(())
    }

    /// Whether the document has one ontology, with a name.
    pub(crate) fn has_ontology(&self) -> bool {
        self.ontologies.only().is_some()
    }

    /// See a comment. Those at the top of the document come after everything
    /// else, when its ontology is known. Returns what became of comments, of
    /// this one too if that is known.
    pub(crate) async fn take(
        &mut self,
        comment: Placed,
    ) -> Result<Vec<Taken>, FormatError> {
        // At the top nothing tells which subject comes first.
        let below = match &comment.0 {
            DocumentPlace::Start => None,
            place => self.about(place),
        };
        let subject = below.as_ref().map(|it| &it.subject);
        let sifted = self.generated.sift(comment, subject);
        // bounded: by the lines of a banner.
        let mut taken = Vec::new();
        for comment in sifted.others {
            taken.extend(self.take_other(comment).await?);
        }
        if let Some(gap) = sifted.gap {
            self.close_gap(&gap);
        }
        Ok(taken)
    }

    /// Comments between those in the group and their subject are left out.
    fn close_gap(&mut self, gap: &Gap) {
        let (place, first) = &gap.first;
        if self.subject.is_some() &&
            self.subject == self.about(place) &&
            self.group.goes_on_with(first)
        {
            self.group.close_gap(gap.line, gap.is_detached);
        }
    }

    /// What a comment at `place` is about, if that is one named subject.
    fn about(&self, place: &DocumentPlace) -> Option<About> {
        match place {
            DocumentPlace::Graph(place) => {
                self.subject_below(GraphName::Default, place)
            },
            DocumentPlace::InGraph(graph, place) => {
                self.subject_below(graph.to_graph_name(), place)
            },
            DocumentPlace::Start => {
                let (graph, subject) = self.ontologies.only()?;
                let (graph, subject) = (graph.clone(), subject.clone());
                Some(About { graph, subject, is_type: false })
            },
            _ => None,
        }
    }

    async fn take_other(
        &mut self,
        (place, comment): Placed,
    ) -> Result<Vec<Taken>, FormatError> {
        let subject = self.about(&place);
        // bounded: three at most.
        let mut taken = Vec::new();
        if self.subject != subject || !self.group.goes_on_with(&comment) {
            taken.extend(self.decide().await?);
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

    /// The named subject below a comment at `place` in `graph`. In RDF/XML a
    /// comment on the type is written above the element that has the name of
    /// the type, so it counts as one on the subject.
    fn subject_below(
        &self,
        graph: GraphName,
        place: &CommentPlace,
    ) -> Option<About> {
        let is_type = |property: &Iri<String>| {
            self.syntax.1.format().prefixes == Some(PrefixUse::Elements) &&
                property.as_str() == Self::TYPE
        };
        let is_type = match place {
            CommentPlace::Subject(_) => false,
            CommentPlace::Property(_, property) |
            CommentPlace::PropertyLine(_, property) => {
                if !is_type(property) {
                    return None;
                }
                true
            },
            CommentPlace::Value(triple) | CommentPlace::ValueLine(triple) => {
                // An anonymous class is not the name of an element.
                let is_name = matches!(triple.object(), Term::Iri(_));
                if !is_name || !is_type(triple.predicate()) {
                    return None;
                }
                true
            },
            CommentPlace::End(_) => return None,
        };
        match place.subject() {
            Subject::Iri(subject) => {
                let subject = subject.clone();
                Some(About { graph, subject, is_type })
            },
            _ => None,
        }
    }

    /// Nothing follows the comments that wait.
    pub(crate) async fn finish(&mut self) -> Result<Vec<Taken>, FormatError> {
        // bounded: by the lines of a banner.
        let mut taken = Vec::new();
        for comment in self.generated.finish() {
            taken.extend(self.take_other(comment).await?);
        }
        taken.extend(self.decide().await?);
        Ok(taken)
    }

    /// Decide about the comments in the group.
    async fn decide(&mut self) -> Result<Vec<Taken>, FormatError> {
        // bounded: two at most.
        let mut taken = Vec::new();
        let Some(About { graph, subject, is_type }) = self.subject.take()
        else {
            return Ok(taken);
        };
        let mut group = std::mem::take(&mut self.group);
        // Dropping lines from a group does not change what it is about.
        let is_about = is_type || self.is_about_subject(&group);
        let mut note = if is_about { group.note().await } else { None };
        let marks = (
            self.syntax.0.format().comments,
            self.syntax.1.format().comments,
        );
        let can_be_unfit =
            marks == (Some(CommentMarks::Hash), Some(CommentMarks::Xml));
        if note.is_none() && can_be_unfit {
            // Some will be left out, and the others can be a remark.
            let unfit = group.take_unfit();
            if !unfit.is_empty() {
                taken.push(Taken::Kept(unfit));
                note = if is_about { group.note().await } else { None };
            }
        }
        let Some((text, first)) = note.zip(group.position()) else {
            taken.push(Taken::Kept(group.take()));
            return Ok(taken);
        };
        let place = (first.line().get(), first.byte_offset());
        self.ledger
            .add(&graph, subject.as_str(), &text, Some(place))
            .await?;
        self.converted += group.take().len() as u64;
        let property = Iri::parse_owned(EditorialNote::PROPERTY.to_owned())
            .expect("this is an IRI");
        let note = Term::Literal(Literal::string(text));
        let note = Triple::new(Subject::Iri(subject), property, note);
        taken.push(Taken::Note(Box::new(Quad::new(note, graph))));
        Ok(taken)
    }

    /// Whether comments are about the one subject that follows, and not about
    /// a part of the document or a prefix.
    fn is_about_subject(&self, group: &Group) -> bool {
        if group.is_at_start() {
            // In Turtle, what stands directly above the first prefix can be
            // about that prefix.
            let (from, to) = (self.syntax.0.format(), self.syntax.1.format());
            !(from.has_prefix_comments && to.has_prefix_comments) ||
                group.is_detached()
        } else {
            !group.is_detached()
        }
    }

    /// How many comments became notes, which, and what the OWL API generated.
    pub(crate) async fn close(
        self,
    ) -> Result<(u64, EditorialNotes, LeftOutComments), FormatError> {
        let notes = self.ledger.close().await?;
        Ok((self.converted, notes, self.generated.left_out()))
    }
}
