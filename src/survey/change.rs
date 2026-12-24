//! [`NamespacesChange`] — one line more or less in a `.namespaces` file.

use {iri_namespace::PrefixBinding, std::fmt};

/// What to do with lines for namespaces that no document uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unused {
    /// Keep them.
    Keep,
    /// Remove them.
    Prune,
}

/// One line more or less in a `.namespaces` file.
#[derive(Debug, Clone)]
pub enum NamespacesChange {
    /// The documents declare this prefix.
    Declared(PrefixBinding),
    /// No document declares a prefix, so this one was generated.
    Generated(PrefixBinding),
    /// No document uses the namespace.
    Removed(PrefixBinding),
}

impl NamespacesChange {
    /// The prefix and its namespace.
    #[must_use]
    pub const fn binding(&self) -> &PrefixBinding {
        match self {
            Self::Declared(binding) |
            Self::Generated(binding) |
            Self::Removed(binding) => binding,
        }
    }
}

impl fmt::Display for NamespacesChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (label, namespace) =
            (self.binding().label(), self.binding().namespace());
        match self {
            Self::Declared(_) => write!(f, "add '{label}:' for <{namespace}>"),
            Self::Generated(_) => {
                write!(
                    f,
                    "add '{label}:' for <{namespace}>, for which no file \
                     declares a prefix"
                )
            },
            Self::Removed(_) => {
                write!(f, "remove '{label}:' for <{namespace}>, unused")
            },
        }
    }
}
