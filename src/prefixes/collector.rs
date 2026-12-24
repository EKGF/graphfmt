//! [`PrefixCollector`] — from statements to prefixes.

use {
    super::{
        links::LinkNamespaces,
        namespaces::Namespaces,
        vocabulary::Vocabulary,
    },
    crate::{FormatError, ProjectPrefixes},
    iri_namespace::{
        BuiltInPrefixes,
        IriSplit,
        PrefixBinding,
        PrefixResolution,
        PrefixResolver,
        PrefixSource,
    },
    rdf_structural_model::{Term, Triple},
    rdf_turtle_codec::DocumentWriter,
    sort_governor::SorterHandle,
};

/// Sees every statement of a document, and then chooses the prefixes.
pub(crate) struct PrefixCollector {
    terms: Namespaces,
    links: LinkNamespaces,
}

impl PrefixCollector {
    /// A collector that keeps up to `limit` bytes of namespaces in memory.
    pub(crate) async fn open(
        sorter: &SorterHandle,
        limit: usize,
    ) -> Result<Self, FormatError> {
        Ok(Self {
            terms: Namespaces::new(limit),
            links: LinkNamespaces::open(sorter).await?,
        })
    }

    pub(crate) async fn observe(
        &mut self,
        triple: &Triple,
    ) -> Result<(), FormatError> {
        let mut next = Some(triple);
        while let Some(triple) = next {
            // bounded: the IRIs of one statement.
            let mut links = Vec::new();
            let mut result = Ok(());
            DocumentWriter::names(triple, &mut |role, iri| {
                // An IRI without a namespace is always written in full.
                let Ok(split) = IriSplit::of(iri) else {
                    return;
                };
                if !Vocabulary::has(role, triple.predicate()) {
                    links.push(split);
                } else if result.is_ok() {
                    result = self.terms.add(&split);
                }
            });
            result?;
            for split in links {
                self.links.add(split).await?;
            }
            // Its own predicate tells what the object of a triple term is.
            next = match triple.object() {
                Term::Triple(nested) => Some(nested),
                _ => None,
            };
        }
        Ok(())
    }

    /// Choose the prefixes, given those that the document declares itself.
    pub(crate) async fn resolve(
        self,
        document: impl Iterator<Item = PrefixBinding> + Send,
        project: &ProjectPrefixes,
    ) -> Result<PrefixResolution, FormatError> {
        let mut resolver = PrefixResolver::new();
        resolver.declare_all(PrefixSource::Document, document);
        resolver.declare_project(project.tables());
        resolver
            .declare_all(PrefixSource::BuiltIn, BuiltInPrefixes::bindings());
        self.terms.require(&mut resolver);
        self.links.offer(&mut resolver).await?;
        Ok(resolver.resolve())
    }
}
