//! [`Repeats`] — what an ontology has more than once.

use {
    owl_canonical_form::{Repeated, Repetitions},
    rdf_structural_model::DocumentPosition,
};

/// What an ontology has more than once, as far as a person should know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Repeats {
    /// Axioms, imports and annotations.
    pub(crate) parts:       Repeat,
    /// Axioms about two names, which can be in the frame of each.
    pub(crate) pairs:       Repeat,
    /// Operands of a set.
    pub(crate) operands:    Repeat,
    /// Annotations on the same axiom.
    pub(crate) annotations: Repeat,
}

/// One kind of repetition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Repeat {
    pub(crate) count: u64,
    pub(crate) first: Option<DocumentPosition>,
}

impl Repeats {
    /// For a syntax that is a list of axioms.
    pub(super) fn in_list(repetitions: Repetitions) -> Self {
        Self {
            parts:       repetitions.parts.into(),
            pairs:       Repeat { count: 0, first: None },
            operands:    repetitions.operands.into(),
            annotations: repetitions.annotations.into(),
        }
    }

    /// For a syntax with frames. Each frame of a name declares it, so the
    /// `declarations` that are there more than once do not count.
    pub(super) fn in_frames(
        repetitions: Repetitions,
        declarations: u64,
    ) -> Self {
        let mut parts = Repeat::from(repetitions.others);
        parts.count -= declarations;
        Self {
            parts,
            pairs: repetitions.pairs.into(),
            ..Self::in_list(repetitions)
        }
    }
}

impl From<Repeated> for Repeat {
    fn from(repeated: Repeated) -> Self {
        Self { count: repeated.count(), first: repeated.first() }
    }
}
