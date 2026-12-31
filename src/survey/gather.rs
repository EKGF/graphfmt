//! [`NamespacesSurvey`] — the namespaces that documents use.

use {
    super::{NamespacesPlan, Unused, plan::Planner},
    crate::{FormatError, ProjectPrefixes, RelativeIris},
    iri_namespace::{NamespacesTable, PrefixBinding, PrefixLabel},
    std::{
        collections::BTreeMap,
        path::{Path, PathBuf},
    },
};

/// The namespaces that the documents of a project use, and the prefixes that
/// they declare for them.
///
/// Fill it with
/// [`CanonicalFormatter::survey`](crate::CanonicalFormatter::survey).
#[derive(Debug)]
pub struct NamespacesSurvey {
    // bounded: `left` bytes.
    pub(super) used: BTreeMap<String, Usage>,
    limit:           usize,
    left:            usize,
    relative_iris:   Option<RelativeIris>,
}

/// How the documents use one namespace.
#[derive(Debug, Default)]
pub(super) struct Usage {
    /// The prefixes, each with the first document that declares it.
    pub(super) labels:       BTreeMap<String, (PrefixLabel<String>, PathBuf)>,
    /// Whether a document uses it for which no `.namespaces` file has it.
    pub(super) is_uncovered: bool,
}

impl NamespacesSurvey {
    /// What an entry takes beside its text.
    const OVERHEAD: usize = 128;

    pub(crate) const fn new(limit: usize) -> Self {
        Self {
            used: BTreeMap::new(),
            limit,
            left: limit,
            relative_iris: None,
        }
    }

    /// Say what the relative IRIs in OWL/XML mean, as in
    /// [`CanonicalOptions::relative_iris`](crate::CanonicalOptions::relative_iris).
    #[must_use]
    pub const fn with_relative_iris(
        mut self,
        relative_iris: Option<RelativeIris>,
    ) -> Self {
        self.relative_iris = relative_iris;
        self
    }

    pub(crate) const fn relative_iris(&self) -> Option<RelativeIris> {
        self.relative_iris
    }

    /// Add what the document called `name` uses. It declares the prefixes
    /// `declared`, and the files of `project` count for it.
    pub(crate) fn add(
        &mut self,
        name: &Path,
        used: Vec<String>,
        declared: &[PrefixBinding],
        project: &ProjectPrefixes,
    ) -> Result<(), FormatError> {
        for namespace in used {
            let label = declared
                .iter()
                .filter(|own| own.namespace().as_str() == namespace)
                .map(PrefixBinding::label)
                // A `.namespaces` file has no place for the empty prefix.
                .filter(|label| !label.is_default() && label.is_pn_prefix())
                .min_by(|a, b| a.block_order(b));
            let is_covered = project.has(&namespace);
            if !self.used.contains_key(&namespace) {
                self.take(namespace.len())?;
            }
            let usage = self.used.entry(namespace).or_default();
            usage.is_uncovered |= !is_covered;
            let Some(label) = label else {
                continue;
            };
            if !usage.labels.contains_key(label.as_str()) {
                let text = label.as_str().to_owned();
                let first = (label.clone(), name.to_owned());
                usage.labels.insert(text, first);
                self.take(label.as_str().len() + name.as_os_str().len())?;
            }
        }
        Ok(())
    }

    fn take(&mut self, bytes: usize) -> Result<(), FormatError> {
        let Some(left) = self.left.checked_sub(bytes + Self::OVERHEAD) else {
            return Err(FormatError::Namespaces { limit: self.limit });
        };
        self.left = left;
        Ok(())
    }

    /// What the file with `table` should have, so that it covers every
    /// namespace. `above` are the tables of the folders above it, the nearest
    /// first.
    #[must_use]
    pub fn plan(
        &self,
        table: &NamespacesTable,
        above: &[&NamespacesTable],
        unused: Unused,
    ) -> NamespacesPlan {
        Planner::new(self, table.clone(), above).plan(unused)
    }
}
