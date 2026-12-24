//! [`NamespacesConflict`] — where the documents do not agree.

use {
    iri_namespace::PrefixLabel,
    std::{fmt, path::PathBuf},
};

/// A choice that is left to a person. Nothing is added for the namespaces of
/// a conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamespacesConflict {
    /// The documents declare several prefixes for a namespace.
    Prefixes {
        /// The namespace.
        namespace: String,
        /// The prefixes, each with the first document that has it.
        prefixes:  Vec<(PrefixLabel<String>, PathBuf)>,
    },
    /// The documents declare a prefix for several namespaces.
    Namespaces {
        /// The prefix.
        prefix:     PrefixLabel<String>,
        /// The namespaces, each with the first document that has it.
        namespaces: Vec<(String, PathBuf)>,
    },
    /// A `.namespaces` file has the prefix for another namespace.
    Taken {
        /// The prefix.
        prefix:    PrefixLabel<String>,
        /// The namespace that has it in the documents.
        namespace: String,
        /// The first document.
        document:  PathBuf,
        /// The namespace in the `.namespaces` file.
        keeper:    String,
    },
}

impl fmt::Display for NamespacesConflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prefixes { namespace, prefixes } => {
                write!(f, "<{namespace}> has several prefixes:")?;
                for (at, (prefix, document)) in prefixes.iter().enumerate() {
                    let comma = if at == 0 { "" } else { "," };
                    write!(f, "{comma} '{prefix}:' in {}", document.display())?;
                }
                Ok(())
            },
            Self::Namespaces { prefix, namespaces } => {
                write!(f, "'{prefix}:' stands for several namespaces:")?;
                for (at, (namespace, document)) in namespaces.iter().enumerate()
                {
                    let comma = if at == 0 { "" } else { "," };
                    write!(
                        f,
                        "{comma} <{namespace}> in {}",
                        document.display()
                    )?;
                }
                Ok(())
            },
            Self::Taken { prefix, namespace, document, keeper } => {
                write!(
                    f,
                    "'{prefix}:' stands for <{keeper}> in a .namespaces file, \
                     but for <{namespace}> in {}",
                    document.display()
                )
            },
        }
    }
}
