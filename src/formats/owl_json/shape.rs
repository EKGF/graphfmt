//! [`Shape`] — what a document has that is no part of its ontology.

use {
    owl_json_codec::{DocumentForm, ImportEntry, ImportLocation},
    std::collections::BTreeMap,
};

/// The form of a document, and where it says that its imports are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shape {
    pub(super) form: DocumentForm,
    /// By the IRI of the import, in the order of the author: the first one is
    /// tried first.
    // bounded: by the header, which the reader limits.
    locations: BTreeMap<String, Vec<ImportLocation>>,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            form:      DocumentForm::Pretty,
            locations: BTreeMap::new(),
        }
    }
}

impl Shape {
    /// Take the locations of `entry`. A second entry for the same import adds
    /// those that the first one does not have.
    pub(super) fn add(&mut self, entry: &ImportEntry) {
        let new = entry.locations();
        if new.is_empty() {
            return;
        }
        let known = self
            .locations
            .entry(entry.iri().as_str().to_owned())
            .or_default();
        if known.is_empty() {
            known.extend_from_slice(new);
            return;
        }
        for location in new {
            if !known.contains(location) {
                known.push(location.clone());
            }
        }
    }

    /// `entry` with its locations.
    pub(super) fn complete(&self, entry: ImportEntry) -> ImportEntry {
        let known = self.locations.get(entry.iri().as_str());
        known
            .into_iter()
            .flatten()
            .cloned()
            .fold(entry, ImportEntry::with_location)
    }
}
