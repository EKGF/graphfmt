//! [`Job`] — formats one input.

use {
    super::{failure::Failure, report::Console},
    crate::{
        CanonicalFormatter,
        CanonicalOptions,
        Comments,
        DocumentSink,
        FiboFormatter,
        FormatBudget,
        FormatError,
        ProjectPrefixes,
        Syntax,
    },
    async_fs_io::AsyncFile,
    sort_governor::SorterHandle,
    std::path::Path,
};

/// What to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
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
pub(super) enum Findings {
    None,
    /// Two namespaces are almost equal.
    NearDuplicates,
}

/// The formatters of all layouts.
pub(super) struct Formatters {
    fibo:                 FiboFormatter,
    pub(super) canonical: CanonicalFormatter,
}

impl Formatters {
    pub(super) fn new(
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
        let result = match self.layout {
            Layout::Fibo => {
                self.fibo(&formatters.fibo, &mut source, console, sink)
                    .await
            },
            Layout::Canonical { syntaxes, options } => {
                let formatter = &formatters.canonical;
                self.canonical(
                    formatter,
                    syntaxes,
                    options,
                    &mut source,
                    console,
                    sink,
                )
                .await
            },
        };
        match result {
            Ok(findings) => Ok(findings),
            Err(error) => Err(Failure::locate(error, &mut source).await?),
        }
    }

    async fn fibo(
        &self,
        formatter: &FiboFormatter,
        source: &mut AsyncFile,
        console: &mut Console,
        sink: &mut impl DocumentSink,
    ) -> Result<Findings, FormatError> {
        let length = source.metadata().await?.len();
        let mut changes = console.changes(self.name);
        let omissions = formatter
            .format(source, Some(length), sink, &mut changes)
            .await?;
        console
            .omissions(self.name, omissions)
            .await
            .map_err(FormatError::Write)?;
        Ok(Findings::None)
    }

    async fn canonical(
        &self,
        formatter: &CanonicalFormatter,
        syntaxes: (Syntax, Syntax),
        options: CanonicalOptions,
        source: &mut AsyncFile,
        console: &mut Console,
        sink: &mut impl DocumentSink,
    ) -> Result<Findings, FormatError> {
        let length = source.metadata().await?.len();
        let mut document = Box::pin(formatter.prepare(
            source,
            Some(length),
            syntaxes,
            self.project,
            options,
        ))
        .await?;
        if options.comments != Comments::Remove {
            document.refuse_omissions()?;
        }
        console
            .lost(self.name, document.lost_comments())
            .await
            .map_err(FormatError::Write)?;
        console
            .generated_comments(self.name, document.generated_comments())
            .await
            .map_err(FormatError::Write)?;
        let kept = document.kept_comments();
        console
            .notes(self.name, document.take_notes(), kept)
            .await?;
        console
            .renames(self.name, document.renames())
            .await
            .map_err(FormatError::Write)?;
        let is_doubtful = console
            .findings(self.name, document.prefixes())
            .await
            .map_err(FormatError::Write)?;
        let generated = document.write(sink).await?;
        console
            .generated(self.name, &generated)
            .await
            .map_err(FormatError::Write)?;
        Ok(if is_doubtful {
            Findings::NearDuplicates
        } else {
            Findings::None
        })
    }
}
