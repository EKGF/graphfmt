//! [`NamespacesPlan`] — the new content of a `.namespaces` file.

use {
    super::{
        NamespacesChange,
        NamespacesConflict,
        NamespacesSurvey,
        Unused,
        gather::Usage,
    },
    iri_namespace::{
        BuiltInPrefixes,
        NamespacesTable,
        PrefixBinding,
        PrefixFinding,
        PrefixLabel,
        PrefixOrigin,
        PrefixResolution,
        PrefixResolver,
        PrefixSource,
    },
    iri_rfc3987::Iri,
    std::{
        collections::{BTreeMap, BTreeSet},
        path::PathBuf,
    },
};

/// The new content of a `.namespaces` file, and what a person should know
/// about it. Nothing is written yet.
#[derive(Debug, Clone)]
pub struct NamespacesPlan {
    table:     NamespacesTable,
    changes:   Vec<NamespacesChange>,
    conflicts: Vec<NamespacesConflict>,
    findings:  Vec<PrefixFinding>,
}

impl NamespacesPlan {
    /// The new content. The lines that stay are as they were.
    #[must_use]
    pub const fn table(&self) -> &NamespacesTable { &self.table }

    /// The lines that come and go. If there are none, the file is right.
    #[must_use]
    pub fn changes(&self) -> &[NamespacesChange] { &self.changes }

    /// Where the documents do not agree.
    #[must_use]
    pub fn conflicts(&self) -> &[NamespacesConflict] { &self.conflicts }

    /// The namespaces that are almost equal to another one.
    #[must_use]
    pub fn near_duplicates(&self) -> &[PrefixFinding] { &self.findings }
}

/// Decides what a `.namespaces` file should have. It reads and writes nothing.
pub(super) struct Planner<'a> {
    survey:    &'a NamespacesSurvey,
    table:     NamespacesTable,
    above:     &'a [&'a NamespacesTable],
    /// The namespaces that no file covers.
    uncovered: BTreeMap<&'a str, &'a Usage>,
    changes:   Vec<NamespacesChange>,
    conflicts: Vec<NamespacesConflict>,
}

impl<'a> Planner<'a> {
    pub(super) fn new(
        survey: &'a NamespacesSurvey,
        table: NamespacesTable,
        above: &'a [&'a NamespacesTable],
    ) -> Self {
        let used = survey.used.iter();
        Self {
            survey,
            table,
            above,
            uncovered: used
                .filter(|(_, usage)| usage.is_uncovered)
                .map(|(namespace, usage)| (namespace.as_str(), usage))
                .collect(),
            changes: Vec::new(),
            conflicts: Vec::new(),
        }
    }

    pub(super) fn plan(mut self, unused: Unused) -> NamespacesPlan {
        if unused == Unused::Prune {
            self.prune();
        }
        let contested = self.find_conflicts();
        let resolution = self.resolve();
        let mut added = self.declared(&contested);
        added.extend(self.generated(&resolution));
        added.sort_by(|a, b| {
            let (a, b) = (a.binding().label(), b.binding().label());
            a.block_order(b)
        });
        for change in added {
            self.add(change);
        }
        let findings = resolution.findings().iter();
        NamespacesPlan {
            table:     self.table,
            changes:   self.changes,
            conflicts: self.conflicts,
            findings:  findings
                .filter(|it| matches!(it, PrefixFinding::NearDuplicate { .. }))
                .cloned()
                .collect(),
        }
    }

    fn prune(&mut self) {
        let used = &self.survey.used;
        let unused: Vec<PrefixBinding> = self
            .table
            .bindings()
            .filter(|line| !used.contains_key(line.namespace().as_str()))
            .cloned()
            .collect();
        for binding in unused {
            // A line may be repeated.
            if self.table.remove(binding.label().as_str()) {
                self.changes.push(NamespacesChange::Removed(binding));
            }
        }
    }

    /// Report the conflicts, and return the namespaces they are about.
    fn find_conflicts(&mut self) -> BTreeSet<&'a str> {
        let mut contested = BTreeSet::new();
        let mut owners: BTreeMap<&str, Vec<(&'a str, &'a Declared)>> =
            BTreeMap::new();
        for (&namespace, usage) in &self.uncovered {
            for (text, first) in &usage.labels {
                owners.entry(text).or_default().push((namespace, first));
            }
            if usage.labels.len() > 1 {
                contested.insert(namespace);
                self.conflicts.push(NamespacesConflict::Prefixes {
                    namespace: namespace.to_owned(),
                    prefixes:  usage.labels.values().cloned().collect(),
                });
            }
        }
        for (text, owners) in owners {
            let (namespace, (prefix, document)) = owners[0];
            if let Some(keeper) = self.keeper(text) {
                contested.extend(owners.iter().map(|(owner, _)| owner));
                self.conflicts.push(NamespacesConflict::Taken {
                    prefix: prefix.clone(),
                    namespace: namespace.to_owned(),
                    document: document.clone(),
                    keeper,
                });
            } else if owners.len() > 1 {
                contested.extend(owners.iter().map(|(owner, _)| owner));
                self.conflicts.push(NamespacesConflict::Namespaces {
                    prefix:     prefix.clone(),
                    namespaces: owners
                        .iter()
                        .map(|(owner, (_, document))| {
                            ((*owner).to_owned(), document.clone())
                        })
                        .collect(),
                });
            }
        }
        contested
    }

    /// The namespace that has the prefix `label` in a `.namespaces` file.
    fn keeper(&self, label: &str) -> Option<String> {
        std::iter::once(&self.table)
            .chain(self.above.iter().copied())
            .flat_map(NamespacesTable::bindings)
            .find(|line| line.label().as_str() == label)
            .map(|line| line.namespace().as_str().to_owned())
    }

    /// Choose prefixes for all namespaces together, by the rules for one
    /// document.
    fn resolve(&self) -> PrefixResolution {
        let mut resolver = PrefixResolver::new();
        // No generated prefix is equal to one that a document declares.
        for (&namespace, usage) in &self.uncovered {
            for (label, _) in usage.labels.values() {
                let binding = Self::binding(label.clone(), namespace);
                resolver.declare(PrefixSource::Document, binding);
            }
        }
        let above = self.above.iter().copied();
        resolver.declare_project(std::iter::once(&self.table).chain(above));
        resolver
            .declare_all(PrefixSource::BuiltIn, BuiltInPrefixes::bindings());
        for namespace in self.survey.used.keys() {
            resolver.require(&Self::iri(namespace));
        }
        resolver.resolve()
    }

    /// The prefixes on which the documents agree, except those that the tool
    /// knows itself.
    fn declared(&self, contested: &BTreeSet<&str>) -> Vec<NamespacesChange> {
        let agreed = self
            .uncovered
            .iter()
            .filter(|(namespace, _)| !contested.contains(**namespace));
        agreed
            .filter_map(|(namespace, usage)| {
                let (label, _) = usage.labels.values().next()?;
                let known = (label.as_str(), *namespace);
                let is_built_in = BuiltInPrefixes::ALL.contains(&known);
                (!is_built_in).then(|| {
                    let binding = Self::binding(label.clone(), namespace);
                    NamespacesChange::Declared(binding)
                })
            })
            .collect()
    }

    /// The prefixes for namespaces that have none anywhere.
    fn generated(
        &self,
        resolution: &PrefixResolution,
    ) -> Vec<NamespacesChange> {
        let has_none = |namespace: &str| {
            let usage = self.uncovered.get(namespace);
            usage.is_some_and(|usage| usage.labels.is_empty())
        };
        let prefixes = resolution.prefixes().iter();
        prefixes
            .filter(|prefix| prefix.origin() == PrefixOrigin::Generated)
            .map(|prefix| prefix.binding().clone())
            .filter(|binding| has_none(binding.namespace().as_str()))
            .map(NamespacesChange::Generated)
            .collect()
    }

    fn add(&mut self, change: NamespacesChange) {
        let binding = change.binding();
        let namespace = Self::iri(binding.namespace().as_str());
        self.table
            .insert(binding.label().clone(), namespace)
            .expect("the prefix is new, and a line can hold it");
        self.changes.push(change);
    }

    fn binding(label: PrefixLabel<String>, namespace: &str) -> PrefixBinding {
        PrefixBinding::new(label, Self::iri(namespace))
    }

    fn iri(namespace: &str) -> Iri<String> {
        Iri::parse_owned(namespace.to_owned())
            .expect("a namespace cut from an IRI at a separator is an IRI")
    }
}

/// A prefix with the first document that declares it.
type Declared = (PrefixLabel<String>, PathBuf);
