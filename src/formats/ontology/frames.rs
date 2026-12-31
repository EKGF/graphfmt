//! [`Frames`] — the parts of an ontology in the order in which they are
//! written.

use {
    crate::FormatError,
    owl_canonical_form::{
        OntologyPart,
        OrderedOntology,
        OrderedPart,
        PartComments,
    },
    owl_structural_model::{Axiom, EntityKind},
    std::collections::VecDeque,
};

/// A part in its place.
pub(super) struct PlacedPart {
    pub(super) part:     OntologyPart,
    pub(super) comments: PartComments,
    /// Whether an empty line comes before it.
    pub(super) is_apart: bool,
}

/// Gives the parts of an ontology in their order.
///
/// In a syntax with frames, a name has a frame for each kind that it is
/// declared as, and the declaration of a kind comes directly before the axioms
/// about that kind.
pub(super) struct Frames<'a> {
    ontology:  &'a mut OrderedOntology,
    is_framed: bool,
    /// The declarations of one name that were not written yet.
    // bounded: by the number of kinds.
    held: VecDeque<OrderedPart>,
    next:      Option<OrderedPart>,
    /// The repeated declarations.
    repeated:  u64,
}

/// The kinds of frames, in their order. It is the order in which
/// owl-canonical-form has the axioms about them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum FrameKind {
    Class,
    ObjectProperty,
    DataProperty,
    Datatype,
    Individual,
    AnnotationProperty,
}

impl FrameKind {
    const fn of_entity(kind: EntityKind) -> Self {
        match kind {
            EntityKind::Class => Self::Class,
            EntityKind::ObjectProperty => Self::ObjectProperty,
            EntityKind::DataProperty => Self::DataProperty,
            EntityKind::Datatype => Self::Datatype,
            EntityKind::NamedIndividual => Self::Individual,
            EntityKind::AnnotationProperty => Self::AnnotationProperty,
        }
    }

    /// The frame of an axiom that is about one name. Annotations go into the
    /// first frame of the name, whatever its kind.
    fn of_axiom(axiom: &Axiom) -> Option<Self> {
        Some(match axiom {
            Axiom::Declaration { entity, .. } => Self::of_entity(entity.kind()),
            Axiom::AnnotationAssertion { .. } => return None,
            Axiom::SubClassOf { .. } |
            Axiom::EquivalentClasses { .. } |
            Axiom::DisjointClasses { .. } |
            Axiom::DisjointUnion { .. } |
            Axiom::HasKey { .. } => Self::Class,
            Axiom::SubObjectPropertyOf { .. } |
            Axiom::EquivalentObjectProperties { .. } |
            Axiom::DisjointObjectProperties { .. } |
            Axiom::InverseObjectProperties { .. } |
            Axiom::ObjectPropertyDomain { .. } |
            Axiom::ObjectPropertyRange { .. } |
            Axiom::FunctionalObjectProperty { .. } |
            Axiom::InverseFunctionalObjectProperty { .. } |
            Axiom::ReflexiveObjectProperty { .. } |
            Axiom::IrreflexiveObjectProperty { .. } |
            Axiom::SymmetricObjectProperty { .. } |
            Axiom::AsymmetricObjectProperty { .. } |
            Axiom::TransitiveObjectProperty { .. } => Self::ObjectProperty,
            Axiom::SubDataPropertyOf { .. } |
            Axiom::EquivalentDataProperties { .. } |
            Axiom::DisjointDataProperties { .. } |
            Axiom::DataPropertyDomain { .. } |
            Axiom::DataPropertyRange { .. } |
            Axiom::FunctionalDataProperty { .. } => Self::DataProperty,
            Axiom::DatatypeDefinition { .. } => Self::Datatype,
            Axiom::SameIndividual { .. } |
            Axiom::DifferentIndividuals { .. } |
            Axiom::ClassAssertion { .. } |
            Axiom::ObjectPropertyAssertion { .. } |
            Axiom::NegativeObjectPropertyAssertion { .. } |
            Axiom::DataPropertyAssertion { .. } |
            Axiom::NegativeDataPropertyAssertion { .. } => Self::Individual,
            Axiom::SubAnnotationPropertyOf { .. } |
            Axiom::AnnotationPropertyDomain { .. } |
            Axiom::AnnotationPropertyRange { .. } => Self::AnnotationProperty,
        })
    }

    fn of(part: &OrderedPart) -> Option<Self> {
        match part.part() {
            OntologyPart::Axiom(axiom) => Self::of_axiom(axiom),
            _ => None,
        }
    }
}

impl<'a> Frames<'a> {
    pub(super) const fn new(
        ontology: &'a mut OrderedOntology,
        is_framed: bool,
    ) -> Self {
        Self {
            ontology,
            is_framed,
            held: VecDeque::new(),
            next: None,
            repeated: 0,
        }
    }

    /// The declarations that were there before: each frame of a name after the
    /// first one is such a repetition. They are all counted after the last
    /// part.
    pub(super) const fn repeated_declarations(&self) -> u64 { self.repeated }

    pub(super) async fn next_part(
        &mut self,
    ) -> Result<Option<PlacedPart>, FormatError> {
        if !self.is_framed {
            let part = self.ontology.next_part().await?;
            return Ok(part.map(|it| {
                let is_apart = it.starts_group();
                PlacedPart::new(it, is_apart)
            }));
        }
        if self.next.is_none() {
            self.next = self.take().await?;
        }
        if let Some(declaration) = self.due_declaration() {
            return Ok(Some(PlacedPart::new(declaration, true)));
        }
        if self.next.as_ref().is_some_and(Self::is_declaration) {
            self.hold().await?;
            let first = self.held.pop_front();
            return Ok(first.map(|it| PlacedPart::new(it, true)));
        }
        Ok(self.next.take().map(|it| {
            let is_apart = it.starts_group();
            PlacedPart::new(it, is_apart)
        }))
    }

    /// The next declaration that is held, if its frame comes before the next
    /// part.
    fn due_declaration(&mut self) -> Option<OrderedPart> {
        let first = self.held.front()?;
        let next = self.next.as_ref().filter(|it| !it.starts_group());
        let is_due =
            next.is_none_or(|next| FrameKind::of(next) >= FrameKind::of(first));
        is_due.then(|| self.held.pop_front()).flatten()
    }

    /// Take all declarations of one name. They come first in its group.
    async fn hold(&mut self) -> Result<(), FormatError> {
        while let Some(part) = self.next.take_if(|it| Self::is_declaration(it))
        {
            self.held.push_back(part);
            self.next = self.take().await?;
            if self.next.as_ref().is_some_and(OrderedPart::starts_group) {
                break;
            }
        }
        self.held.make_contiguous().sort_by_key(FrameKind::of);
        Ok(())
    }

    async fn take(&mut self) -> Result<Option<OrderedPart>, FormatError> {
        let before = self.ontology.repetitions().parts.count();
        let part = self.ontology.next_part().await?;
        if part.as_ref().is_some_and(Self::is_declaration) {
            let after = self.ontology.repetitions().parts.count();
            self.repeated += after - before;
        }
        Ok(part)
    }

    fn is_declaration(part: &OrderedPart) -> bool {
        matches!(part.part(), OntologyPart::Axiom(axiom)
            if matches!(**axiom, Axiom::Declaration { .. }))
    }
}

impl PlacedPart {
    fn new(part: OrderedPart, is_apart: bool) -> Self {
        let (part, comments) = part.into_parts();
        Self { part, comments, is_apart }
    }
}
