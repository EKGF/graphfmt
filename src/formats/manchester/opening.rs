//! [`Opening`] — how a frame about a class expression has to start.

use {
    owl_manchester_codec::ManchesterWriter,
    owl_structural_model::{Axiom, ClassExpression},
    std::borrow::Cow,
    tokio::io::AsyncWrite,
};

/// Finds an order of operands with which the OWL API opens a frame about a
/// class expression.
///
/// It does not open `Class: ({ex:Lid} or ex:Pot) and ex:Red`, and does open
/// `Class: ex:Red and ({ex:Lid} or ex:Pot)`. The writer knows which start is
/// the problem. Only the start counts, so only the first operand can be one,
/// and in it only its own first operand, and so on.
pub(super) struct Opening<'a, W>(pub(super) &'a ManchesterWriter<W>);

/// `and` or `or`.
#[derive(Clone, Copy)]
enum Joint {
    And,
    Or,
}

impl Joint {
    fn of(class: &ClassExpression) -> Option<(Self, &[ClassExpression])> {
        match class {
            ClassExpression::ObjectIntersectionOf(it) => Some((Self::And, it)),
            ClassExpression::ObjectUnionOf(it) => Some((Self::Or, it)),
            _ => None,
        }
    }

    fn join(self, operands: Vec<ClassExpression>) -> ClassExpression {
        match self {
            Self::And => ClassExpression::object_intersection_of(operands),
            Self::Or => ClassExpression::object_union_of(operands),
        }
        .expect("there are two operands or more")
    }

    /// An expression that starts with `first`, and is little longer.
    fn starting_with(self, first: ClassExpression) -> ClassExpression {
        self.join(vec![first, ClassExpression::thing()])
    }

    /// `operands` with the one at `first` before the others.
    fn with_first(
        self,
        operands: &[ClassExpression],
        first: usize,
    ) -> ClassExpression {
        // bounded: the operands of one axiom.
        let mut operands = operands.to_vec();
        operands[..=first].rotate_right(1);
        self.join(operands)
    }
}

impl<W: AsyncWrite + Unpin> Opening<'_, W> {
    /// The class expression that has a frame because `axiom` is about it.
    pub(super) fn subject(axiom: &Axiom) -> Option<&ClassExpression> {
        match axiom {
            Axiom::SubClassOf { sub_class: class, .. } |
            Axiom::HasKey { class, .. } => {
                let is_named = matches!(class, ClassExpression::Named(_));
                (!is_named).then_some(class)
            },
            _ => None,
        }
    }

    /// `class`, with its operands in another order if the OWL API does not open
    /// a frame about it as it is. `None` if no order helps.
    ///
    /// The first operand that helps goes first, and the others stay in their
    /// order. If none does, the same is tried in each operand.
    pub(super) fn arranged<'c>(
        &self,
        class: &'c ClassExpression,
    ) -> Option<Cow<'c, ClassExpression>> {
        if self.opens(class.clone()) {
            return Some(Cow::Borrowed(class));
        }
        self.reordered(&[], class).map(Cow::Owned)
    }

    /// `class` in an order that helps. It is the first operand in the joints
    /// of `around`, from the outside in, and does not help as it is.
    ///
    /// An operand is written once for each joint around it. There are few of
    /// them, because after two brackets nothing helps, and two joints have at
    /// least one bracket. So the time grows with the size, and not with its
    /// square.
    fn reordered(
        &self,
        around: &[Joint],
        class: &ClassExpression,
    ) -> Option<ClassExpression> {
        let (joint, operands) = Joint::of(class)?;
        // bounded: by two brackets, see above.
        let around = [around, &[joint]].concat();
        let helps = |first: ClassExpression| {
            let joints = around.iter().rev();
            self.opens(joints.fold(first, |it, joint| joint.starting_with(it)))
        };
        if !helps(ClassExpression::thing()) {
            return None;
        }
        if let Some(first) = operands.iter().position(|it| helps(it.clone())) {
            return Some(joint.with_first(operands, first));
        }
        operands.iter().enumerate().find_map(|(first, operand)| {
            // bounded: the operands of one axiom.
            let reordered = self.reordered(&around, operand)?;
            let mut operands = operands.to_vec();
            operands[first] = reordered;
            Some(joint.with_first(&operands, first))
        })
    }

    /// Put the operands in `axiom` in such an order, if it needs one.
    pub(super) fn arrange(&self, axiom: &mut Axiom) {
        let arranged = Self::subject(axiom)
            .and_then(|class| self.arranged(class))
            .and_then(|class| {
                match class {
                    Cow::Owned(class) => Some(class),
                    Cow::Borrowed(_) => None,
                }
            });
        if let Some(arranged) = arranged &&
            let Axiom::SubClassOf { sub_class: class, .. } |
            Axiom::HasKey { class, .. } = axiom
        {
            *class = arranged;
        }
    }

    fn opens(&self, class: ClassExpression) -> bool {
        self.0.opens_in_owl_api(&Axiom::sub_class_of(
            class,
            ClassExpression::thing(),
        ))
    }
}
