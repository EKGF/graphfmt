//! [`PrefixRename`] — a prefix of the document that the project replaces.

use {
    iri_namespace::{
        PrefixBinding,
        PrefixFinding,
        PrefixLabel,
        PrefixOrigin,
        PrefixResolution,
        PrefixSource,
        ResolvedPrefix,
    },
    std::fmt,
};

/// A namespace for which a `.namespaces` file has another prefix than the
/// document, and wins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixRename {
    namespace: String,
    before:    PrefixLabel<String>,
    after:     PrefixLabel<String>,
}

impl PrefixRename {
    /// The renames in `resolution`, given what the `document` declares. A
    /// prefix that another namespace took is a finding, and not repeated.
    pub(super) fn all(
        document: &[PrefixBinding],
        resolution: &PrefixResolution,
    ) -> Vec<Self> {
        let renames = resolution.prefixes().iter();
        renames
            .filter_map(|prefix| Self::of(document, prefix, resolution))
            .collect()
    }

    fn of(
        document: &[PrefixBinding],
        prefix: &ResolvedPrefix,
        resolution: &PrefixResolution,
    ) -> Option<Self> {
        let is_project = matches!(
            prefix.origin(),
            PrefixOrigin::Declared(PrefixSource::Project(_))
        );
        if !is_project {
            return None;
        }
        let binding = prefix.binding();
        let namespace = binding.namespace().as_str();
        let own = || {
            document
                .iter()
                .filter(move |own| own.namespace().as_str() == namespace)
                .map(PrefixBinding::label)
        };
        if own().any(|label| label == binding.label()) {
            return None;
        }
        let before = own().min_by(|a, b| a.block_order(b))?;
        let is_reported = resolution.findings().iter().any(|finding| {
            matches!(
                finding,
                PrefixFinding::PrefixConflict {
                    prefix,
                    namespace: lost,
                    ..
                } if lost == namespace && prefix == before
            )
        });
        (!is_reported).then(|| {
            Self {
                namespace: namespace.to_owned(),
                before:    before.clone(),
                after:     binding.label().clone(),
            }
        })
    }

    /// The namespace.
    #[must_use]
    pub fn namespace(&self) -> &str { &self.namespace }

    /// The prefix that the document declares.
    #[must_use]
    pub const fn before(&self) -> &PrefixLabel<String> { &self.before }

    /// The prefix from the `.namespaces` file.
    #[must_use]
    pub const fn after(&self) -> &PrefixLabel<String> { &self.after }
}

impl fmt::Display for PrefixRename {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { namespace, before, after } = self;
        write!(
            f,
            "'{before}:' becomes '{after}:' for <{namespace}>"
        )
    }
}
