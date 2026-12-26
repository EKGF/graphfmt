//! [`Declaration`] — a prefix or a base that a document declares.

use {
    super::renames::Renames,
    iri_namespace::PrefixLabel,
    iri_rfc3987::Iri,
    std::{cmp::Ordering, sync::Arc},
};

/// A prefix or a base that a document declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Declaration {
    /// The prefix, or `None` for a base.
    label:     Option<PrefixLabel<String>>,
    /// The IRI as it is written, with its angle brackets.
    iri:       String,
    /// What it stands for.
    namespace: Arc<str>,
}

impl Declaration {
    pub(super) const fn new(
        label: Option<PrefixLabel<String>>,
        iri: String,
        namespace: Arc<str>,
    ) -> Self {
        Self { label, iri, namespace }
    }

    pub(super) const fn label(&self) -> Option<&PrefixLabel<String>> {
        self.label.as_ref()
    }

    pub(super) const fn namespace(&self) -> &Arc<str> { &self.namespace }

    /// Take the new prefix, if there is one.
    pub(super) fn rename(&mut self, renames: &Renames) {
        if self.label.is_some() &&
            let Some(label) = renames.get(&self.namespace)
        {
            self.label = Some(label.clone());
        }
    }

    /// Whether what it stands for depends on the base.
    pub(super) fn is_relative(&self) -> bool {
        let iri = self.iri.trim_start_matches('<').trim_end_matches('>');
        // With an escape in it this can be wrong. Then a declaration stays
        // where it is without need.
        Iri::parse(iri).is_err()
    }

    /// The order at the top of a document: the base, and then the prefixes.
    pub(super) fn order(&self, other: &Self) -> Ordering {
        match (&self.label, &other.label) {
            (Some(one), Some(other)) => one.block_order(other),
            (one, other) => one.is_some().cmp(&other.is_some()),
        }
    }

    /// The form that every N3 reader knows. Some do not know `PREFIX`.
    pub(super) fn text(&self) -> String {
        match &self.label {
            Some(label) => format!("@prefix {label}: {} .", self.iri),
            None => format!("@base {} .", self.iri),
        }
    }
}
