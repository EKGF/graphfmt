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
        syntaxes: (Syntax, Syntax),
        options:  CanonicalOptions,
    },
}

/// What a person should look at, although the document could be formatted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Findings {
    None,
    /// Two namespaces are almost equal.
    NearDuplicates,
}

/// The formatters of all layouts.
pub(crate) struct Formatters {
    fibo:                 FiboFormatter,
    pub(crate) canonical: CanonicalFormatter,
}

impl Formatters {
    pub(crate) fn new(
        sorter: &SorterHandle,
        scratch: &Path,
        budget: FormatBudget,
    ) -> Self {
        let scratch = scratch.to_owned();
        Self {
            fibo:      FiboFormatter::new(sorter.clone(), budget),
            canonical: CanonicalFormatter::new(sorter.clone(), scratch, budget),
        }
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
                Err(Failure::locate(error, &mut source, advice).await?)
            },
        }
    }
}

impl Layout {
    /// The syntax of the document to read.
    #[cfg(feature = "lsp")]
    pub(crate) const fn source(&self) -> Syntax {
        match self {
            Self::Fibo => Syntax::RdfXml,
            Self::Canonical { syntaxes: (from, _), .. } => *from,
        }
    }

    /// What to say if a document needs its address.
    const fn base_advice(&self) -> BaseAdvice {
        match self {
            Self::Fibo => BaseAdvice::None,
            Self::Canonical { .. } => BaseAdvice::Option,
        }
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
        let (syntaxes, options) = match self {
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
            Self::Canonical { syntaxes, options } => (syntaxes, options),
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
        let is_doubtful = Self::report(&mut document, reporter).await?;
        let generated = document.write(sink).await?;
        reporter
            .generated(&generated)
            .await
            .map_err(FormatError::Write)?;
        Ok(if is_doubtful {
            Findings::NearDuplicates
        } else {
            Findings::None
        })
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
            .lost(document.lost_comments())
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
            .findings(document.prefixes())
            .await
            .map_err(FormatError::Write)
    }
}
