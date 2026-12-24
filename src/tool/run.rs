//! [`Tool`] — runs one command line.

use {
    super::{
        Arguments,
        ExitCode,
        arguments::Work,
        failure::Failure,
        job::{Findings, Formatters, Job},
        replace::{Mode, Outcome, Replacement},
        report::Console,
        spool::Spool,
    },
    crate::{FormatBudget, ProjectLookup, ProjectPrefixes},
    async_fs_io::TempDir,
    sort_governor::{SorterConfig, SorterHandle, StaticPressure},
    std::{
        io,
        path::{Path, PathBuf},
        sync::Arc,
    },
};

/// The command line tool. It owns the scratch directory and the budgets.
pub struct Tool {
    pub(super) arguments: Arguments,
    pub(super) console:   Console,
    pub(super) projects:  ProjectLookup,
}

/// What became of one input.
pub(super) enum Verdict {
    /// It was formatted, or compared with its canonical form.
    Done(Outcome, Findings),
    /// A `.namespaces` file says that it is not to be touched or checked.
    Excluded(PathBuf),
}

impl Tool {
    /// The files that the sorts may have open at the same time. Every common
    /// system allows at least 256 per process.
    const OPEN_FILES: u32 = 64;
    /// The memory for the sorts of one document. Larger ones spill to disk.
    const SORT_BYTES: u64 = 256 * 1024 * 1024;
    /// The name for standard input in messages.
    pub(super) const STANDARD_INPUT: &str = "<stdin>";

    /// A tool for one command line.
    #[must_use]
    pub fn new(arguments: Arguments) -> Self {
        Self {
            arguments,
            console: Console::new(),
            projects: ProjectLookup::new(),
        }
    }

    /// Format every input, report every failure, and return the exit code of
    /// the first one. Must run on a Tokio runtime.
    ///
    /// # Errors
    ///
    /// Only when standard output or standard error cannot be written.
    pub async fn run(mut self) -> io::Result<ExitCode> {
        let work = match self.arguments.work() {
            Ok(work) => work,
            Err(error) => {
                self.console
                    .warn(&format!("graphfmt: error: {error}\n"))
                    .await?;
                return Ok(ExitCode::Usage);
            },
        };
        let root = std::env::temp_dir();
        let scratch = match TempDir::create_private(&root, "graphfmt").await {
            Ok(scratch) => scratch,
            Err(error) => return self.fail(&root, &error.into()).await,
        };
        let sorter = SorterHandle::spawn(
            SorterConfig::from_fd_limit(4 * Self::OPEN_FILES),
            Self::OPEN_FILES,
            Arc::new(StaticPressure::new(Self::SORT_BYTES, 0)),
            scratch.path().to_owned(),
        );
        let budget = FormatBudget::default();
        let formatters = Formatters::new(&sorter, scratch.path(), budget);
        let code = match work {
            Work::Namespaces(arguments) => {
                let formatter = &formatters.canonical;
                self.namespaces(formatter, &arguments).await?
            },
            Work::Standard => {
                self.standard(&formatters, scratch.path()).await?
            },
            Work::Files(files) => self.files(&formatters, &files).await?,
            Work::Convert(conversion) => {
                self.convert(&formatters, scratch.path(), &conversion)
                    .await?
            },
        };
        drop((formatters, sorter));
        match scratch.remove().await {
            Ok(()) => Ok(code),
            Err(error) => Ok(code.then(self.fail(&root, &error.into()).await?)),
        }
    }

    async fn files(
        &mut self,
        formatters: &Formatters,
        files: &[PathBuf],
    ) -> io::Result<ExitCode> {
        let mut code = ExitCode::Success;
        for file in files {
            code = code.then(match self.file(formatters, file).await {
                Ok(verdict) => self.conclude(file, verdict).await?,
                Err(failure) => self.fail(file, &failure).await?,
            });
        }
        Ok(code)
    }

    async fn file(
        &mut self,
        formatters: &Formatters,
        name: &Path,
    ) -> Result<Verdict, Failure> {
        // A link stays a link: the file it leads to is replaced.
        let path = async_fs_io::canonicalize(name).await?;
        if !async_fs_io::metadata(&path).await?.is_file() {
            return Err(Failure::NotAFile);
        }
        let folder = path.parent().unwrap_or(&path);
        let project = self.projects.find(folder).await?;
        if let Some(file) = project.excluding(&path) {
            return Ok(Verdict::Excluded(file.path().to_owned()));
        }
        let layout = self.arguments.layout(name, None)?;
        let mode = if self.arguments.check {
            Mode::Check
        } else {
            Mode::Write
        };
        let mut sink = Replacement::open(path.clone(), mode).await?;
        let job = Job { name, path: &path, layout, project: &project };
        let formatted = job.run(formatters, &mut self.console, &mut sink);
        match Box::pin(formatted).await {
            Ok(findings) => Ok(Verdict::Done(sink.commit().await?, findings)),
            Err(failure) => {
                sink.discard().await?;
                Err(failure)
            },
        }
    }

    async fn standard(
        &mut self,
        formatters: &Formatters,
        scratch: &Path,
    ) -> io::Result<ExitCode> {
        let name = Path::new(Self::STANDARD_INPUT);
        match self.pass(formatters, scratch).await {
            Ok(verdict) => self.conclude(name, verdict).await,
            Err(failure) => self.fail(name, &failure).await,
        }
    }

    /// Format standard input to standard output, or check it.
    async fn pass(
        &mut self,
        formatters: &Formatters,
        scratch: &Path,
    ) -> Result<Verdict, Failure> {
        let name = Path::new(Self::STANDARD_INPUT);
        let layout = self.arguments.layout(name, None)?;
        let project = self.project_here().await?;
        let mut input = Spool::create(scratch).await?;
        input.fill(tokio::io::stdin()).await?;
        let path = input.path().to_owned();
        let job = Job { name, path: &path, layout, project: &project };
        if self.arguments.check {
            let mut sink = Replacement::open(path.clone(), Mode::Check).await?;
            let checked = job.run(formatters, &mut self.console, &mut sink);
            let findings = Box::pin(checked).await?;
            return Ok(Verdict::Done(sink.commit().await?, findings));
        }
        let mut output = Spool::create(scratch).await?;
        let formatted = job.run(formatters, &mut self.console, &mut output);
        let findings = Box::pin(formatted).await?;
        output.empty(&mut self.console.output).await?;
        Ok(Verdict::Done(Outcome::Unchanged, findings))
    }

    /// The `.namespaces` files that count in the current folder. The layout
    /// of FIBO has no use for them.
    pub(super) async fn project_here(
        &mut self,
    ) -> Result<ProjectPrefixes, Failure> {
        if self.arguments.fibo {
            return Ok(ProjectPrefixes::default());
        }
        let folder = async_fs_io::canonicalize(".").await?;
        Ok(self.projects.find(&folder).await?)
    }

    /// Report what became of an input, and return its exit code.
    pub(super) async fn conclude(
        &mut self,
        name: &Path,
        verdict: Verdict,
    ) -> io::Result<ExitCode> {
        let name = name.display();
        match verdict {
            Verdict::Excluded(file) => {
                let file = file.display();
                let line = format!("{name}: note: excluded by {file}\n");
                self.console.warn(&line).await?;
                Ok(ExitCode::Success)
            },
            Verdict::Done(..) if !self.arguments.check => Ok(ExitCode::Success),
            Verdict::Done(Outcome::Changed, _) => {
                self.console.print(&format!("{name}\n")).await?;
                Ok(ExitCode::WouldChange)
            },
            Verdict::Done(Outcome::Unchanged, Findings::NearDuplicates) => {
                Ok(ExitCode::WouldChange)
            },
            Verdict::Done(Outcome::Unchanged, Findings::None) => {
                Ok(ExitCode::Success)
            },
        }
    }

    pub(super) async fn fail(
        &mut self,
        name: &Path,
        failure: &Failure,
    ) -> io::Result<ExitCode> {
        self.console.warn(&failure.report(name)).await?;
        Ok(failure.exit_code())
    }
}
