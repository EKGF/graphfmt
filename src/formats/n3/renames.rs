//! [`Renames`] — the prefixes that change.

use {
    super::meaning::Meaning,
    iri_namespace::PrefixLabel,
    std::{collections::BTreeMap, sync::Arc},
};

/// The new prefix for each namespace that gets another one.
#[derive(Debug, Default)]
pub(super) struct Renames {
    // bounded: some of the namespaces that a document declares.
    labels: BTreeMap<Arc<str>, PrefixLabel<String>>,
}

impl Renames {
    pub(super) fn add(
        &mut self,
        namespace: Arc<str>,
        label: PrefixLabel<String>,
    ) {
        self.labels.insert(namespace, label);
    }

    pub(super) fn is_empty(&self) -> bool { self.labels.is_empty() }

    pub(super) fn get(
        &self,
        meaning: &Meaning,
    ) -> Option<&PrefixLabel<String>> {
        self.labels.get(meaning.absolute()?)
    }
}
