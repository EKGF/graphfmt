//! [`Aliases`] — the names that the context of a document gives to keywords.

use std::collections::BTreeSet;

/// The other names of `@id` and `@graph` at the top of a document.
#[derive(Debug, Clone, Default)]
pub(super) struct Aliases {
    // bounded: together `MOST` names.
    ids:    BTreeSet<String>,
    graphs: BTreeSet<String>,
}

impl Aliases {
    /// No context needs more. If there are more, none counts.
    pub(super) const MOST: usize = 64;

    pub(super) fn is_id(&self, name: &str) -> bool { self.ids.contains(name) }

    pub(super) fn is_graph(&self, name: &str) -> bool {
        name == "@graph" || self.graphs.contains(name)
    }

    pub(super) fn set(&mut self, term: &str, iri: Option<&str>) {
        self.ids.remove(term);
        self.graphs.remove(term);
        if self.ids.len() + self.graphs.len() > Self::MOST {
            return;
        }
        match iri {
            Some("@id") => self.ids.insert(term.to_owned()),
            Some("@graph") => self.graphs.insert(term.to_owned()),
            _ => false,
        };
    }

    pub(super) fn absorb(&mut self, other: Self) {
        self.ids.extend(other.ids);
        self.graphs.extend(other.graphs);
    }

    /// These names, or none if there are too many. If the type of the document
    /// can change what its names mean, none stands for `@graph` for certain.
    pub(super) fn certain(mut self, has_scopes: bool) -> Self {
        if has_scopes {
            self.graphs.clear();
        }
        if self.ids.len() + self.graphs.len() > Self::MOST {
            return Self::default();
        }
        self
    }
}
