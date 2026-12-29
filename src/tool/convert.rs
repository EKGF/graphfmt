//! `graphfmt --output`: one input to an output of its own.

use {
    super::{
        ExitCode,
        Tool,
        arguments::Conversion,
        failure::Failure,
        job::{Formatters, Job},
        replace::{Mode, Outcome, Replacement},
        run::Verdict,
        spool::Spool,
    },
    crate::DocumentSink,
    std::{
        io,
        path::{Path, PathBuf},
    },
};

impl Tool {
    /// The name for standard output in messages.
    const STANDARD_OUTPUT: &str = "<stdout>";

    pub(super) async fn convert(
        &mut self,
        formatters: &Formatters,
        scratch: &Path,
        conversion: &Conversion,
    ) -> io::Result<ExitCode> {
        let input = conversion.input.as_deref();
        let input = input.unwrap_or(Path::new(Self::STANDARD_INPUT));
        let output = conversion.output.as_deref();
        let output = output.unwrap_or(Path::new(Self::STANDARD_OUTPUT));
        let converted = self.converted(formatters, scratch, conversion);
        match Box::pin(converted).await {
            Ok(verdict) => self.conclude(output, verdict).await,
            Err((Side::Input, failure)) => self.fail(input, &failure).await,
            Err((Side::Output, failure)) => self.fail(output, &failure).await,
        }
    }

    async fn converted(
        &mut self,
        formatters: &Formatters,
        scratch: &Path,
        conversion: &Conversion,
    ) -> Result<Verdict, (Side, Failure)> {
        let output = match &conversion.output {
            Some(output) => {
                let target = Target::find(output).await;
                Some(target.map_err(Side::output)?)
            },
            None => None,
        };
        // The prefixes are those for the place where the new file will be.
        let project = match &output {
            Some(target) => {
                let project = self.projects.find(&target.folder).await;
                project.map_err(Side::output)?
            },
            None => self.project_here().await.map_err(Side::output)?,
        };
        if let Some(target) = &output &&
            let Some(file) = project.excluding(&target.path)
        {
            return Ok(Verdict::Excluded(file.path().to_owned()));
        }
        let mut spool = None;
        let (name, path) = if let Some(name) = &conversion.input {
            let path = Self::input(name).await.map_err(Side::input)?;
            (name.as_path(), path)
        } else {
            let input = Spool::create(scratch).await;
            let input = spool.insert(input.map_err(Side::input)?);
            let filled = input.fill(tokio::io::stdin()).await;
            filled.map_err(Side::input)?;
            let name = Path::new(Self::STANDARD_INPUT);
            (name, input.path().to_owned())
        };
        let content = self.arguments.content(name, &path).await;
        let content = content.map_err(Side::input)?;
        let output_name = conversion.output.as_deref();
        let layout = self.arguments.layout(name, content, output_name);
        let layout = layout.map_err(|failure| {
            let is_output = matches!(
                failure,
                Failure::UnknownOutput | Failure::ReadOnly(_)
            );
            (
                if is_output { Side::Output } else { Side::Input },
                failure,
            )
        })?;
        // Both paths are the real ones, so links and other names of the same
        // file make no difference. With `--check` nothing is replaced.
        let is_source = output.as_ref().is_some_and(|it| it.path == path);
        let layout = if is_source && !self.arguments.check {
            layout.in_place()
        } else {
            layout
        };
        let job = Job { name, path: &path, layout, project: &project };
        let Some(target) = output else {
            let mut result =
                Spool::create(scratch).await.map_err(Side::output)?;
            let findings = self.write(&job, formatters, &mut result).await?;
            let printed = result.empty(&mut self.console.output).await;
            printed.map_err(Side::output)?;
            return Ok(Verdict::Done(Outcome::Unchanged, findings));
        };
        let mode = if self.arguments.check {
            Mode::Check
        } else {
            Mode::Write
        };
        let mut sink = target.open(mode).await.map_err(Side::output)?;
        match self.write(&job, formatters, &mut sink).await {
            Ok(findings) => {
                let outcome = sink.commit().await.map_err(Side::output)?;
                Ok(Verdict::Done(outcome, findings))
            },
            Err(failure) => {
                sink.discard().await.map_err(Side::output)?;
                Err(failure)
            },
        }
    }

    async fn write(
        &mut self,
        job: &Job<'_>,
        formatters: &Formatters,
        sink: &mut impl DocumentSink,
    ) -> Result<super::job::Findings, (Side, Failure)> {
        let formatted = job.run(formatters, &mut self.console, sink);
        Box::pin(formatted).await.map_err(Side::input)
    }

    async fn input(name: &Path) -> Result<PathBuf, Failure> {
        let path = async_fs_io::canonicalize(name).await?;
        if async_fs_io::metadata(&path).await?.is_file() {
            Ok(path)
        } else {
            Err(Failure::NotAFile)
        }
    }
}

/// The file that a failure is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Input,
    Output,
}

impl Side {
    fn input(failure: impl Into<Failure>) -> (Self, Failure) {
        (Self::Input, failure.into())
    }

    fn output(failure: impl Into<Failure>) -> (Self, Failure) {
        (Self::Output, failure.into())
    }
}

/// The file to write.
struct Target {
    path:   PathBuf,
    folder: PathBuf,
    is_new: bool,
}

impl Target {
    async fn find(name: &Path) -> Result<Self, Failure> {
        if async_fs_io::try_exists(name).await? {
            // A link stays a link: the file it leads to is replaced.
            let path = Tool::input(name).await?;
            let folder = path.parent().unwrap_or(&path).to_owned();
            return Ok(Self { path, folder, is_new: false });
        }
        let Some(file) = name.file_name() else {
            return Err(Failure::NotAFile);
        };
        let folder = name.parent().filter(|it| !it.as_os_str().is_empty());
        let folder = folder.unwrap_or(Path::new("."));
        let folder = async_fs_io::canonicalize(folder).await?;
        Ok(Self { path: folder.join(file), folder, is_new: true })
    }

    async fn open(self, mode: Mode) -> Result<Replacement, Failure> {
        Ok(if self.is_new {
            Replacement::create(self.path, mode)
        } else {
            Replacement::open(self.path, mode).await?
        })
    }
}
