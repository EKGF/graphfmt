//! [`Tool`] — runs one command line.

use {
    super::{
        Arguments,
        ExitCode,
        arguments::Input,
        column::Place,
        failure::Failure,
        replace::{Mode, Outcome, Replacement},
        report::Console,
        spool::Spool,
    },
    crate::{DocumentSink, FiboFormatter, FormatBudget, FormatError},
    async_fs_io::{AsyncFile, FsError, TempDir},
    sort_governor::{SorterConfig, SorterHandle, StaticPressure},
    std::{
        io,
        path::{Path, PathBuf},
        sync::Arc,
    },
};

/// The command line tool. It owns the scratch directory and the budgets.
pub struct Tool {
    arguments: Arguments,
    console:   Console,
}

impl Tool {
    /// The files that the sorts may have open at the same time. Every common
    /// system allows at least 256 per process.
    const OPEN_FILES: u32 = 64;
    /// The memory for the sorts of one document. Larger ones spill to disk.
    const SORT_BYTES: u64 = 256 * 1024 * 1024;
    /// The name for standard input in messages.
    const STANDARD_INPUT: &str = "<stdin>";

    /// A tool for one command line.
    #[must_use]
    pub fn new(arguments: Arguments) -> Self {
        Self { arguments, console: Console::new() }
    }

    /// Format every input, report every failure, and return the exit code of
    /// the first one. Must run on a Tokio runtime.
    ///
    /// # Errors
    ///
    /// Only when standard output or standard error cannot be written.
    pub async fn run(mut self) -> io::Result<ExitCode> {
        let input = match self.arguments.input() {
            Ok(input) => input,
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
        let formatter = FiboFormatter::new(sorter, FormatBudget::default());
        let code = match input {
            Input::Standard => {
                self.standard(&formatter, scratch.path()).await?
            },
            Input::Files(files) => self.files(&formatter, &files).await?,
        };
        drop(formatter);
        match scratch.remove().await {
            Ok(()) => Ok(code),
            Err(error) => Ok(code.then(self.fail(&root, &error.into()).await?)),
        }
    }

    async fn files(
        &mut self,
        formatter: &FiboFormatter,
        files: &[PathBuf],
    ) -> io::Result<ExitCode> {
        let mut code = ExitCode::Success;
        for file in files {
            code = code.then(match self.file(formatter, file).await {
                Ok(outcome) => self.changed(file, outcome).await?,
                Err(failure) => self.fail(file, &failure).await?,
            });
        }
        Ok(code)
    }

    async fn file(
        &mut self,
        formatter: &FiboFormatter,
        name: &Path,
    ) -> Result<Outcome, Failure> {
        // A link stays a link: the file it leads to is replaced.
        let path = async_fs_io::canonicalize(name).await?;
        let before = async_fs_io::metadata(&path).await?;
        if !before.is_file() {
            return Err(Failure::NotAFile);
        }
        let mode = if self.arguments.check {
            Mode::Check
        } else {
            Mode::Write
        };
        let mut replacement = Replacement::open(path.clone(), mode).await?;
        match self.format(formatter, name, &path, &mut replacement).await {
            Ok(()) => replacement.commit(&before).await,
            Err(failure) => {
                replacement.discard().await?;
                Err(failure)
            },
        }
    }

    async fn standard(
        &mut self,
        formatter: &FiboFormatter,
        scratch: &Path,
    ) -> io::Result<ExitCode> {
        let name = Path::new(Self::STANDARD_INPUT);
        let result = if self.arguments.check {
            self.check_standard(formatter, scratch).await
        } else {
            self.pass_standard(formatter, scratch).await
        };
        match result {
            Ok(outcome) => self.changed(name, outcome).await,
            Err(failure) => self.fail(name, &failure).await,
        }
    }

    async fn check_standard(
        &mut self,
        formatter: &FiboFormatter,
        scratch: &Path,
    ) -> Result<Outcome, Failure> {
        let mut input = Spool::create(scratch).await?;
        input.fill(tokio::io::stdin()).await?;
        let path = input.path().to_owned();
        let before = async_fs_io::metadata(&path).await?;
        let mut sink = Replacement::open(path.clone(), Mode::Check).await?;
        let name = Path::new(Self::STANDARD_INPUT);
        self.format(formatter, name, &path, &mut sink).await?;
        sink.commit(&before).await
    }

    async fn pass_standard(
        &mut self,
        formatter: &FiboFormatter,
        scratch: &Path,
    ) -> Result<Outcome, Failure> {
        let mut input = Spool::create(scratch).await?;
        input.fill(tokio::io::stdin()).await?;
        let path = input.path().to_owned();
        let mut output = Spool::create(scratch).await?;
        let name = Path::new(Self::STANDARD_INPUT);
        self.format(formatter, name, &path, &mut output).await?;
        output.empty(&mut self.console.output).await?;
        Ok(Outcome::Unchanged)
    }

    /// Format the file at `path`, which messages call `name`.
    async fn format(
        &mut self,
        formatter: &FiboFormatter,
        name: &Path,
        path: &Path,
        sink: &mut impl DocumentSink,
    ) -> Result<(), Failure> {
        let mut source = AsyncFile::open(path).await?;
        let length = source.metadata().await?.len();
        let mut changes = self.console.changes(name);
        let result = formatter
            .format(&mut source, Some(length), sink, &mut changes)
            .await;
        let Err(error) = result else {
            return Ok(());
        };
        let place = Self::locate(&mut source, &error).await?;
        Err(Failure::Format { error, place })
    }

    async fn locate(
        source: &mut AsyncFile,
        error: &FormatError,
    ) -> Result<Option<Place>, FsError> {
        match error {
            FormatError::Read { position: Some(position), .. } => {
                Place::locate(source, *position).await.map(Some)
            },
            _ => Ok(None),
        }
    }

    /// List a file that would change.
    async fn changed(
        &mut self,
        name: &Path,
        outcome: Outcome,
    ) -> io::Result<ExitCode> {
        if self.arguments.check && outcome == Outcome::Changed {
            self.console.print(&format!("{}\n", name.display())).await?;
            return Ok(ExitCode::WouldChange);
        }
        Ok(ExitCode::Success)
    }

    async fn fail(
        &mut self,
        name: &Path,
        failure: &Failure,
    ) -> io::Result<ExitCode> {
        self.console.warn(&failure.report(name)).await?;
        Ok(failure.exit_code())
    }
}
