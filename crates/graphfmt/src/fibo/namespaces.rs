//! [`NamespaceTable`] — the prefixes of the document that is written.

use {
    super::FormError,
    crate::FormatError,
    iri_namespace::{PrefixLabel, RdfToolkitPrefixes},
    iri_rfc3987::{Iri, IriRef},
    std::collections::BTreeSet,
};

/// The namespaces of the properties of a document.
pub(crate) struct PropertyNamespaces {
    // bounded: the bytes are capped by `limit`.
    namespaces: BTreeSet<String>,
    bytes:      usize,
    limit:      usize,
}

impl PropertyNamespaces {
    pub(crate) const fn new(limit: usize) -> Self {
        Self { namespaces: BTreeSet::new(), bytes: 0, limit }
    }

    pub(crate) fn observe(
        &mut self,
        property: &Iri<String>,
    ) -> Result<(), FormatError> {
        let namespace =
            RdfToolkitPrefixes::property_namespace(property.as_str());
        let Some(namespace) = namespace else {
            return Ok(());
        };
        if self.namespaces.contains(namespace) {
            return Ok(());
        }
        let bytes = size_of::<String>() + namespace.len();
        if bytes > self.limit - self.bytes {
            return Err(FormatError::Namespaces { limit: self.limit });
        }
        self.bytes += bytes;
        self.namespaces.insert(namespace.to_owned());
        Ok(())
    }
}

/// Every prefix that the document declares, and the names they give.
#[derive(Debug)]
pub(crate) struct NamespaceTable {
    /// In the order of the declarations.
    // bounded: by the limits on declared prefixes and property namespaces.
    bindings: Vec<(PrefixLabel<String>, IriRef<String>)>,
    names:    RdfToolkitPrefixes,
}

impl NamespaceTable {
    /// The namespaces that get a prefix when the source has none for them.
    const DEFAULTS: [(&str, &str); 4] = [
        ("rdf", Self::RDF),
        ("rdfs", "http://www.w3.org/2000/01/rdf-schema#"),
        ("owl", "http://www.w3.org/2002/07/owl#"),
        ("xs", "http://www.w3.org/2001/XMLSchema#"),
    ];
    pub(super) const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";

    /// Add to the prefixes of the source those that the layout needs.
    pub(crate) fn new<'a>(
        declared: impl Iterator<
            Item = (&'a PrefixLabel<String>, &'a IriRef<String>),
        >,
        properties: &PropertyNamespaces,
    ) -> Result<Self, FormError> {
        let mut bindings: Vec<_> = declared
            .map(|(label, namespace)| (label.clone(), namespace.clone()))
            .collect();
        for (label, namespace) in Self::DEFAULTS {
            if !Self::binds(&bindings, namespace) {
                // Another namespace under this label loses it.
                bindings.retain(|(bound, _)| bound.as_str() != label);
                bindings.push(Self::binding(label.to_owned(), namespace));
            }
        }
        let mut number = 0;
        for namespace in &properties.namespaces {
            if Self::binds(&bindings, namespace) {
                continue;
            }
            let label = loop {
                number += 1;
                let label = format!("zzzns{number:04}");
                if !bindings.iter().any(|(bound, _)| bound.as_str() == label) {
                    break label;
                }
            };
            bindings.push(Self::binding(label, namespace));
        }
        bindings.sort_by(|(left, _), (right, _)| {
            left.as_str()
                .encode_utf16()
                .cmp(right.as_str().encode_utf16())
        });
        for (label, namespace) in &bindings {
            if !label.is_default() && namespace.as_str().contains('%') {
                return Err(FormError::EntityValue {
                    prefix:    label.as_str().to_owned(),
                    namespace: namespace.as_str().to_owned(),
                });
            }
        }
        let names = bindings.iter().cloned().collect();
        Ok(Self { bindings, names })
    }

    /// The prefixes to declare. The layout leaves the default namespace out.
    pub(super) fn declarations(&self) -> impl Iterator<Item = (&str, &str)> {
        self.bindings
            .iter()
            .filter(|(label, _)| !label.is_default())
            .map(|(label, namespace)| (label.as_str(), namespace.as_str()))
    }

    pub(super) const fn names(&self) -> &RdfToolkitPrefixes { &self.names }

    fn binds(
        bindings: &[(PrefixLabel<String>, IriRef<String>)],
        namespace: &str,
    ) -> bool {
        bindings
            .iter()
            .any(|(_, bound)| bound.as_str() == namespace)
    }

    fn binding(
        label: String,
        namespace: &str,
    ) -> (PrefixLabel<String>, IriRef<String>) {
        (
            PrefixLabel::try_new(label).expect("the label is an NCName"),
            IriRef::parse_owned(namespace.to_owned())
                .expect("a part of an IRI up to a separator is a reference"),
        )
    }
}
