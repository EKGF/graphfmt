//! [`ShownNames`] — the names of an ontology in messages.

use {
    iri_namespace::{
        Abbreviator,
        IriForm,
        IriPlace,
        NameSyntax,
        PrefixBinding,
        PrefixMap,
        RedeclarationPolicy,
    },
    iri_rfc3987::Iri,
};

/// Writes a name with the prefixes of its document, so that a person can find
/// it there.
pub(in crate::formats) struct ShownNames(Abbreviator);

impl ShownNames {
    pub(in crate::formats) fn new(
        syntax: NameSyntax,
        prefixes: impl IntoIterator<Item = PrefixBinding>,
    ) -> Self {
        let map = PrefixMap::new(RedeclarationPolicy::Reject);
        let mut names = Self(Abbreviator::new(map, syntax));
        for prefix in prefixes {
            names.declare(prefix);
        }
        names
    }

    /// Add a prefix. One that the document cannot have makes no difference: it
    /// is an error elsewhere.
    pub(in crate::formats) fn declare(&mut self, prefix: PrefixBinding) {
        let _ = self.0.declare_binding(prefix);
    }

    /// `iri` with its prefix, or in full.
    pub(in crate::formats) fn show(&mut self, iri: &Iri<String>) -> String {
        match self.0.abbreviate(iri.as_str(), IriPlace::Object) {
            IriForm::Prefixed(name) => name.to_string(),
            _ => format!("<{iri}>"),
        }
    }
}
