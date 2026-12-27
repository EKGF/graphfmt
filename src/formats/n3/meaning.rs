//! [`Meaning`] — what a prefix stands for.

use {rdf_n3_codec::Namespace, std::sync::Arc};

/// What a prefix stands for at some place. Names with equal ones and the same
/// local part are the same IRI.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Meaning {
    /// The full IRI.
    Absolute(Arc<str>),
    /// A relative IRI, in a document that does not say its base.
    Relative {
        reference: Arc<str>,
        /// How many relative bases come before the declaration.
        bases:     u64,
    },
}

impl Meaning {
    pub(super) fn of(namespace: Namespace<'_>) -> Self {
        match namespace {
            Namespace::Absolute(iri) => Self::Absolute(Arc::from(iri.as_str())),
            Namespace::Relative(relative) => {
                Self::Relative {
                    reference: Arc::from(relative.reference()),
                    bases:     relative.bases(),
                }
            },
        }
    }

    /// Whether this is what `namespace` stands for.
    pub(super) fn is(&self, namespace: Namespace<'_>) -> bool {
        match (self, namespace) {
            (Self::Absolute(own), Namespace::Absolute(iri)) => {
                own.as_ref() == iri.as_str()
            },
            (Self::Relative { reference, bases }, Namespace::Relative(it)) => {
                reference.as_ref() == it.reference() && *bases == it.bases()
            },
            _ => false,
        }
    }

    /// The full IRI, if it is known.
    pub(super) const fn absolute(&self) -> Option<&Arc<str>> {
        match self {
            Self::Absolute(iri) => Some(iri),
            Self::Relative { .. } => None,
        }
    }

    /// The bytes of its text.
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Absolute(text) | Self::Relative { reference: text, .. } => {
                text.len()
            },
        }
    }
}
