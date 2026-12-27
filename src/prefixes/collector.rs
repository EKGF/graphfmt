//! [`PrefixCollector`] — from statements to prefixes.

use {
    super::{
        links::LinkNamespaces,
        namespaces::Namespaces,
        rename::PrefixRename,
        subjects::SubjectNamespaces,
        vocabulary::Vocabulary,
    },
    crate::{FormatError, ProjectPrefixes, Syntax, formats::PrefixUse},
    iri_namespace::{
        BuiltInPrefixes,
        IriSplit,
        NameSyntax,
        PrefixBinding,
        PrefixPrecedence,
        PrefixResolution,
        PrefixResolver,
        PrefixSource,
        TableDistance,
    },
    rdf_structural_model::{GraphName, Term, Triple},
    rdf_turtle_codec::{DocumentWriter, NameRole},
    rdf_xml_codec::Form1Writer,
    sort_governor::SorterHandle,
};

/// The prefixes for a document.
pub(crate) struct ChosenPrefixes {
    pub(crate) resolution: PrefixResolution,
    pub(crate) renames:    Vec<PrefixRename>,
}

/// Sees every statement of a document, and then chooses the prefixes.
pub(crate) struct PrefixCollector {
    /// Where the new document has names.
    place:    Option<PrefixUse>,
    terms:    Namespaces,
    subjects: SubjectNamespaces,
    links:    LinkNamespaces,
}

impl PrefixCollector {
    /// A collector that keeps up to `limit` bytes of namespaces in memory.
    pub(crate) async fn open(
        sorter: &SorterHandle,
        limit: usize,
        syntax: Syntax,
    ) -> Result<Self, FormatError> {
        let mut terms = Namespaces::new(limit);
        let place = syntax.format().prefixes;
        if place == Some(PrefixUse::Elements) {
            terms.add(Form1Writer::RDF_NAMESPACE)?;
        }
        Ok(Self {
            place,
            terms,
            subjects: SubjectNamespaces::open(sorter).await?,
            links: LinkNamespaces::open(sorter).await?,
        })
    }

    pub(crate) async fn observe(
        &mut self,
        triple: &Triple,
    ) -> Result<(), FormatError> {
        match self.place {
            Some(PrefixUse::Terms) => self.observe_names(triple).await,
            Some(PrefixUse::Elements) => self.observe_elements(triple),
            None => Ok(()),
        }
    }

    /// The name of a graph is a link: it gets a prefix only if one is declared.
    pub(crate) async fn observe_graph(
        &mut self,
        graph: &GraphName,
    ) -> Result<(), FormatError> {
        if self.place == Some(PrefixUse::Terms) &&
            let GraphName::Iri(iri) = graph &&
            let Ok(split) = IriSplit::of(iri)
        {
            self.links.add(split).await?;
        }
        Ok(())
    }

    /// In RDF/XML only the names of elements have a prefix, and they all need
    /// one.
    fn observe_elements(&mut self, triple: &Triple) -> Result<(), FormatError> {
        let mut result = Ok(());
        Form1Writer::namespaces(triple, &mut |namespace| {
            if result.is_ok() {
                result = self.terms.add(namespace);
            }
        });
        result
    }

    async fn observe_names(
        &mut self,
        triple: &Triple,
    ) -> Result<(), FormatError> {
        let is_ontology = SubjectNamespaces::is_ontology(triple);
        let mut next = Some(triple);
        while let Some(triple) = next {
            // bounded: the IRIs of one statement.
            let mut links = Vec::new();
            let mut subject = None;
            let mut result = Ok(());
            DocumentWriter::names(triple, &mut |role, iri| {
                // An IRI without a namespace is always written in full.
                let Ok(split) = IriSplit::of(iri) else {
                    return;
                };
                if role == NameRole::Subject {
                    subject = Some((iri, split));
                } else if !Vocabulary::has(role, triple.predicate()) {
                    links.push(split);
                } else if result.is_ok() {
                    result = self.terms.add(split.namespace());
                }
            });
            result?;
            if let Some((subject, split)) = subject &&
                !self.terms.has(split.namespace())
            {
                self.subjects.add(subject, is_ontology).await?;
            }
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

    /// The namespaces of all terms, and those of links that `is_known`
    /// accepts.
    pub(crate) async fn used(
        mut self,
        is_known: impl Fn(&str) -> bool,
    ) -> Result<Vec<String>, FormatError> {
        self.subjects
            .finish(&mut self.terms, &mut self.links)
            .await?;
        let mut used = self.terms.into_set();
        used.extend(self.links.known(is_known).await?);
        Ok(used.into_iter().collect())
    }

    /// Choose the prefixes, given those that the document declares itself.
    pub(crate) async fn resolve(
        mut self,
        document: Vec<PrefixBinding>,
        project: &ProjectPrefixes,
        precedence: PrefixPrecedence,
    ) -> Result<ChosenPrefixes, FormatError> {
        let syntax = match self.place {
            Some(PrefixUse::Elements) => NameSyntax::RdfXml,
            Some(PrefixUse::Terms) | None => NameSyntax::Turtle,
        };
        let mut resolver = PrefixResolver::new().with_precedence(precedence);
        let mut declare = |source, bindings: &mut dyn Iterator<Item = _>| {
            // Turtle allows a few prefixes that XML does not.
            let usable = bindings.filter(|binding: &PrefixBinding| {
                syntax.accepts_prefix(binding.label())
            });
            resolver.declare_all(source, usable);
        };
        declare(
            PrefixSource::Document,
            &mut document.iter().cloned(),
        );
        let mut distance = TableDistance::NEAREST;
        for table in project.tables() {
            let source = PrefixSource::Project(distance);
            declare(source, &mut table.bindings().cloned());
            distance = distance.above();
        }
        declare(
            PrefixSource::BuiltIn,
            &mut BuiltInPrefixes::bindings(),
        );
        self.subjects
            .finish(&mut self.terms, &mut self.links)
            .await?;
        self.terms.require(&mut resolver);
        self.links.offer(&mut resolver).await?;
        let resolution = resolver.resolve();
        let renames = PrefixRename::all(&document, &resolution);
        Ok(ChosenPrefixes { resolution, renames })
    }
}
