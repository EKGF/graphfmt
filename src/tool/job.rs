//! [`Job`] — formats one input.

use {
    super::{
        failure::{BaseAdvice, Failure},
        remark::{ChangeReport, Reporter},
        report::Console,
    },
    crate::{
        CanonicalFormatter,
        CanonicalOptions,
        Comments,
        DocumentSink,
        FiboFormatter,
        FormatBudget,
        FormatError,
        PreparedDocument,
        ProjectPrefixes,
        Syntax,
        formats::{
            functional::FunctionalFormatter,
            jsonld::JsonLdFormatter,
            manchester::ManchesterFormatter,
            n3::{N3Formatter, N3Options},
            ontology::OntologyOptions,
            owl_json::OwlJsonFormatter,
            owl_xml::OwlXmlFormatter,
        },
    },
    async_fs_io::AsyncFile,
    sort_governor::SorterHandle,
    std::path::Path,
    tokio::io::AsyncRead,
};

/// What to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Layout {
    /// The layout of FIBO, in RDF/XML.
    Fibo,
    /// Canonical form 1.
    Canonical {
        /// Those of the input and of the output.
        syntaxes:        (Syntax, Syntax),
        options:         CanonicalOptions,
        /// Whether the new document takes the place of the file that is read.
        replaces_source: bool,
    },
    /// Notation3, in the order of the author.
    N3(N3Options),
    /// JSON-LD, in the shape of the author.
    JsonLd {
        /// Whether only its name says so, and most files with such a name are
        /// something else.
        needs_keyword: bool,
    },
    /// The functional-style syntax of OWL, with the axioms in canonical order.
    Functional(OntologyOptions),
    /// OWL/XML, with the axioms in canonical order.
    OwlXml(OntologyOptions),
    /// The Manchester syntax of OWL, with the axioms in canonical order.
    Manchester(OntologyOptions),
    /// OWL/JSON, with the axioms in canonical order.
    OwlJson(OntologyOptions),
}

/// What a person should look at, although the document could be formatted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Findings {
    None,
    /// Two namespaces are almost equal.
    NearDuplicates,
}

impl Findings {
    const fn of(is_doubtful: bool) -> Self {
        if is_doubtful {
            Self::NearDuplicates
        } else {
            Self::None
        }
    }
}

/// The formatters of all layouts.
pub(crate) struct Formatters {
    fibo:                 FiboFormatter,
    pub(crate) canonical: CanonicalFormatter,
    n3:                   N3Formatter,
    json_ld:              JsonLdFormatter,
    functional:           FunctionalFormatter,
    owl_xml:              OwlXmlFormatter,
    manchester:           ManchesterFormatter,
    owl_json:             OwlJsonFormatter,
}

impl Formatters {
    pub(crate) fn new(
        sorter: &SorterHandle,
        scratch: &Path,
        budget: FormatBudget,
    ) -> Self {
        let scratch = scratch.to_owned();
        Self {
            n3:         N3Formatter::new(scratch.clone(), budget),
            json_ld:    JsonLdFormatter::new(
                sorter.clone(),
                scratch.clone(),
                budget,
            ),
            functional: FunctionalFormatter::new(
                sorter.clone(),
                scratch.clone(),
                budget,
            ),
            owl_xml:    OwlXmlFormatter::new(
                sorter.clone(),
                scratch.clone(),
                budget,
            ),
            manchester: ManchesterFormatter::new(
                sorter.clone(),
                scratch.clone(),
                budget,
            ),
            owl_json:   OwlJsonFormatter::new(
                sorter.clone(),
                scratch.clone(),
                budget,
            ),
            fibo:       FiboFormatter::new(sorter.clone(), budget),
            canonical:  CanonicalFormatter::new(
                sorter.clone(),
                scratch,
                budget,
            ),
        }
    }

    /// Find the first error in the document in `source`, of `length` bytes,
    /// and write nothing. The comments before it that can look different from
    /// what they say are added to `directed`. There are none if `comments`
    /// says that they are removed, and then they are not kept in memory
    /// either, as when the document is formatted.
    #[cfg(feature = "lsp")]
    pub(crate) async fn check(
        &self,
        (source, length): (impl AsyncRead + Unpin + Send, u64),
        syntax: Syntax,
        (comments, relative_iris): (Comments, Option<crate::RelativeIris>),
        directed: &mut crate::DirectedComments,
    ) -> Result<(), FormatError> {
        if syntax == Syntax::JsonLd {
            return self.json_ld.check(source).await;
        }
        let options = (comments, relative_iris);
        if syntax == Syntax::OwlFunctional {
            return self.functional.check(source, options, directed).await;
        }
        if syntax == Syntax::OwlXml {
            return self.owl_xml.check(source, options, directed).await;
        }
        if syntax == Syntax::OwlManchester {
            return self.manchester.check(source, options, directed).await;
        }
        if syntax == Syntax::OwlJson {
            return self.owl_json.check(source, options, directed).await;
        }
        let source = (source, length);
        self.canonical
            .check(source, syntax, comments, directed)
            .await
    }
}

/// One input.
pub(super) struct Job<'a> {
    /// What messages call it.
    pub(super) name:    &'a Path,
    /// The file that has it.
    pub(super) path:    &'a Path,
    pub(super) layout:  Layout,
    pub(super) project: &'a ProjectPrefixes,
}

impl Job<'_> {
    /// Format the input into `sink`.
    pub(super) async fn run(
        &self,
        formatters: &Formatters,
        console: &mut Console,
        sink: &mut impl DocumentSink,
    ) -> Result<Findings, Failure> {
        let mut source = AsyncFile::open(self.path).await?;
        let length = source.metadata().await?.len();
        let mut reporter = console.about(self.name);
        reporter.misnamed(self.name, self.layout.source()).await?;
        let formatted = self.layout.clone().format(
            formatters,
            (&mut source, length),
            self.project,
            &mut reporter,
            sink,
        );
        match formatted.await {
            Ok(findings) => Ok(findings),
            Err(error) => {
                let advice = self.layout.base_advice();
                let source = (&mut source, self.layout.source());
                Err(Failure::locate(error, source, advice).await?)
            },
        }
    }
}

impl Layout {
    /// The syntax of the document to read.
    pub(crate) const fn source(&self) -> Syntax {
        match self {
            Self::Fibo => Syntax::RdfXml,
            Self::Canonical { syntaxes: (from, _), .. } => *from,
            Self::N3(_) => Syntax::N3,
            Self::JsonLd { .. } => Syntax::JsonLd,
            Self::Functional(_) => Syntax::OwlFunctional,
            Self::OwlXml(_) => Syntax::OwlXml,
            Self::Manchester(_) => Syntax::OwlManchester,
            Self::OwlJson(_) => Syntax::OwlJson,
        }
    }

    /// What happens to the comments of the document.
    #[cfg(feature = "lsp")]
    pub(crate) const fn comments(&self) -> Comments {
        match self {
            Self::Canonical { options, .. } => options.comments,
            Self::Functional(options) |
            Self::OwlXml(options) |
            Self::Manchester(options) => options.comments,
            Self::N3(N3Options { keeps_comments: true, .. }) => Comments::Keep,
            // JSON has none.
            Self::Fibo |
            Self::N3(_) |
            Self::JsonLd { .. } |
            Self::OwlJson(_) => Comments::Remove,
        }
    }

    /// What the relative IRIs of the document mean, if a person says it.
    #[cfg(feature = "lsp")]
    pub(crate) const fn relative_iris(&self) -> Option<crate::RelativeIris> {
        match self {
            Self::OwlXml(options) => options.relative_iris,
            _ => None,
        }
    }

    /// What to say if a document needs its address.
    const fn base_advice(&self) -> BaseAdvice {
        match self {
            Self::Fibo |
            Self::N3(_) |
            Self::JsonLd { .. } |
            Self::Functional(_) |
            Self::Manchester(_) |
            Self::OwlJson(_) => BaseAdvice::None,
            Self::Canonical { .. } | Self::OwlXml(_) => BaseAdvice::Option,
        }
    }

    /// The usual layout for a document in the first of the `syntaxes` that is
    /// written in the second one.
    pub(crate) fn usual(
        syntaxes: (Syntax, Syntax),
        options: CanonicalOptions,
    ) -> Result<Self, FormatError> {
        let (from, to) = syntaxes;
        if from == to && from.format().has_own_layout() {
            if options.base.is_some() && from != Syntax::OwlXml {
                return Err(FormatError::UnusedBase(from));
            }
            if from == Syntax::JsonLd {
                let needs_keyword = options.needs_keyword;
                return Ok(Self::JsonLd { needs_keyword });
            }
            if from.is_owl() {
                let own = OntologyOptions {
                    base:          options.base,
                    comments:      options.comments,
                    precedence:    options.precedence,
                    relative_iris: options.relative_iris,
                };
                return Ok(match from {
                    Syntax::OwlXml => Self::OwlXml(own),
                    Syntax::OwlManchester => Self::Manchester(own),
                    Syntax::OwlJson => Self::OwlJson(own),
                    _ => Self::Functional(own),
                });
            }
            return Ok(Self::N3(N3Options {
                keeps_comments: options.comments != Comments::Remove,
                precedence:     options.precedence,
            }));
        }
        Syntax::refuse_conversion(syntaxes)?;
        Ok(Self::Canonical { syntaxes, options, replaces_source: false })
    }

    /// The same for an input whose file is replaced. What the new document
    /// cannot have would then be gone.
    pub(super) const fn in_place(mut self) -> Self {
        if let Self::Canonical { replaces_source, .. } = &mut self {
            *replaces_source = true;
        }
        self
    }

    /// Write the document in `source`, which has `length` bytes, in this
    /// layout. The command and the language server both format with this.
    pub(crate) async fn format(
        self,
        formatters: &Formatters,
        (source, length): (impl AsyncRead + Unpin + Send, u64),
        project: &ProjectPrefixes,
        reporter: &mut impl Reporter,
        sink: &mut impl DocumentSink,
    ) -> Result<Findings, FormatError> {
        let (syntaxes, options, replaces_source) = match self {
            Self::Fibo => {
                let mut changes = ChangeReport(reporter);
                let omissions = formatters
                    .fibo
                    .format(source, Some(length), sink, &mut changes)
                    .await?;
                reporter
                    .omissions(omissions)
                    .await
                    .map_err(FormatError::Write)?;
                return Ok(Findings::None);
            },
            Self::Canonical { syntaxes, options, replaces_source } => {
                (syntaxes, options, replaces_source)
            },
            Self::N3(options) => {
                let formatter = &formatters.n3;
                let work =
                    formatter.format(source, project, options, reporter, sink);
                return Ok(Findings::of(Box::pin(work).await?));
            },
            Self::JsonLd { needs_keyword } => {
                let formatter = &formatters.json_ld;
                Box::pin(formatter.format(
                    source,
                    project,
                    needs_keyword,
                    sink,
                ))
                .await?;
                return Ok(Findings::None);
            },
            Self::Functional(options) => {
                let formatter = &formatters.functional;
                let work =
                    formatter.format(source, project, options, reporter, sink);
                return Ok(Findings::of(Box::pin(work).await?));
            },
            Self::OwlXml(options) => {
                let formatter = &formatters.owl_xml;
                let work =
                    formatter.format(source, project, options, reporter, sink);
                return Ok(Findings::of(Box::pin(work).await?));
            },
            Self::OwlJson(options) => {
                let formatter = &formatters.owl_json;
                let work =
                    formatter.format(source, project, options, reporter, sink);
                return Ok(Findings::of(Box::pin(work).await?));
            },
            Self::Manchester(options) => {
                let formatter = &formatters.manchester;
                let work =
                    formatter.format(source, project, options, reporter, sink);
                return Ok(Findings::of(Box::pin(work).await?));
            },
        };
        let comments = options.comments;
        let mut document = Box::pin(formatters.canonical.prepare(
            source,
            Some(length),
            syntaxes,
            project,
            options,
        ))
        .await?;
        if comments != Comments::Remove {
            document.refuse_omissions()?;
        }
        if replaces_source {
            document.refuse_lost_comments()?;
        }
        let is_doubtful = Self::report(&mut document, reporter).await?;
        let generated = document.write(sink).await?;
        reporter
            .generated(&generated)
            .await
            .map_err(FormatError::Write)?;
        Ok(Findings::of(is_doubtful))
    }

    /// Report what is known before the document is written. Returns whether
    /// two of its namespaces are almost equal.
    async fn report(
        document: &mut PreparedDocument,
        reporter: &mut impl Reporter,
    ) -> Result<bool, FormatError> {
        reporter
            .source(document.remarks())
            .await
            .map_err(FormatError::Write)?;
        reporter
            .lost(document.lost_comments(), document.syntax())
            .await
            .map_err(FormatError::Write)?;
        reporter
            .directed(document.directed_comments())
            .await
            .map_err(FormatError::Write)?;
        reporter
            .generated_comments(document.generated_comments())
            .await
            .map_err(FormatError::Write)?;
        let kept = document.kept_comments();
        reporter.notes(document.take_notes(), kept).await?;
        reporter
            .renames(document.renames())
            .await
            .map_err(FormatError::Write)?;
        reporter
            .findings(document.prefixes().findings())
            .await
            .map_err(FormatError::Write)
    }
}
