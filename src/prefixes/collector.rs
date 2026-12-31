//! [`PrefixCollector`] — from statements to prefixes.

use {
    super::{
        links::LinkNamespaces,
        namespaces::Namespaces,
        rename::PrefixRename,
        standard::{FullIris, StandardName},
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
        StandardPrefix,
        TableDistance,
    },
    iri_rfc3987::Iri,
    owl_canonical_form::{IriRole, OntologyPart, OrderingLimits},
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
    /// How it writes them.
    names:    NameSyntax,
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
        let names = match syntax {
            Syntax::OwlFunctional => NameSyntax::OwlFunctional,
            Syntax::OwlXml => NameSyntax::OwlXml,
            Syntax::OwlManchester => NameSyntax::OwlManchester,
            Syntax::OwlJson => NameSyntax::OwlJson,
            _ if place == Some(PrefixUse::Elements) => NameSyntax::RdfXml,
            _ => NameSyntax::Turtle,
        };
        Ok(Self {
            place,
            names,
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

    /// See a part of the ontology with the address `ontology`. The names of
    /// classes, properties, datatypes and individuals are terms. The values of
    /// annotations are links, and so is the ontology itself where it is
    /// annotated. The addresses of ontologies in the header and in imports are
    /// always written in full, so they do not count.
    pub(crate) async fn observe_part(
        &mut self,
        part: &OntologyPart,
        limits: OrderingLimits,
        ontology: Option<&Iri<String>>,
    ) -> Result<(), FormatError> {
        // bounded: the IRIs of one part.
        let mut links = Vec::new();
        let mut result = Ok(());
        let names = self.names;
        let is_framed = names == NameSyntax::OwlManchester;
        let full = FullIris::of(part);
        part.iris(limits, |role, iri| {
            if is_framed && full.has(role, iri) {
                return;
            }
            let is_link = match role {
                // No writer writes the second.
                IriRole::Address | IriRole::ImpliedOperand => return,
                IriRole::Value => true,
                // In a frame, it is the name of the frame.
                IriRole::Subject => !is_framed && Some(iri) == ontology,
                // OWL/XML always writes these in full.
                IriRole::LiteralDatatype | IriRole::Facet
                    if names == NameSyntax::OwlXml =>
                {
                    return;
                },
                // Terms, and what else has to be short.
                _ => false,
            };
            let Some(split) = Self::split_name(names, iri) else {
                return;
            };
            if is_link {
                links.push(split);
            } else if result.is_ok() {
                result = self.terms.add(split.namespace());
            }
        })?;
        result?;
        for split in links {
            self.links.add(split).await?;
        }
        Ok(())
    }

    /// How `iri` is divided, if the syntax can write it with a prefix that a
    /// document can declare.
    fn split_name(
        names: NameSyntax,
        iri: &Iri<String>,
    ) -> Option<IriSplit<'_>> {
        let split = IriSplit::of(iri).ok()?;
        let is_standard = StandardPrefix::of(names)
            .iter()
            .any(|it| it.namespace() == split.namespace()) &&
            // Its codec knows only the names of OWL 2 without a declaration.
            (names != NameSyntax::OwlManchester || StandardName::is(iri));
        let grammar = names.local_grammar()?;
        let is_name = grammar.validate(split.local()).is_ok();
        (!is_standard && is_name).then_some(split)
    }

    /// Whether a document can declare the prefix of `binding`. Turtle allows
    /// a few that XML does not. OWL 2 gives some prefixes their namespace, and
    /// that namespace has no other prefix.
    fn accepts(names: NameSyntax, binding: &PrefixBinding) -> bool {
        let label = binding.label();
        names.accepts_prefix(label) &&
            StandardPrefix::of(names).iter().all(|it| {
                (it.label() == label.as_str()) ==
                    (it.namespace() == binding.namespace().as_str())
            })
    }

    /// The namespaces of all terms, and those of links that `is_known`
    /// accepts.
    async fn used(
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

    /// As [`Self::used`], for links that the document itself or a file of
    /// `project` has a prefix for.
    pub(crate) async fn used_in(
        self,
        document: &[PrefixBinding],
        project: &ProjectPrefixes,
    ) -> Result<Vec<String>, FormatError> {
        let is_known = |namespace: &str| {
            let mut own = document.iter();
            own.any(|own| own.namespace().as_str() == namespace) ||
                project.has(namespace)
        };
        self.used(is_known).await
    }

    /// Choose the prefixes, given those that the document declares itself.
    pub(crate) async fn resolve(
        mut self,
        document: Vec<PrefixBinding>,
        project: &ProjectPrefixes,
        precedence: PrefixPrecedence,
    ) -> Result<ChosenPrefixes, FormatError> {
        let mut resolver = PrefixResolver::new().with_precedence(precedence);
        // It must not hold the collector, which only one thread at a time can
        // use.
        let names = self.names;
        let mut declare = |source, bindings: &mut dyn Iterator<Item = _>| {
            let usable = bindings.filter(|it| Self::accepts(names, it));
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
