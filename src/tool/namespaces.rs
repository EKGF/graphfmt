//! `graphfmt namespaces`: keeps a `.namespaces` file up to date.

use {
    super::{
        ExitCode,
        Tool,
        arguments::NamespacesArguments,
        failure::{BaseAdvice, Failure},
        replace::{Mode, Replacement},
    },
    crate::{
        CanonicalFormatter,
        DocumentSink,
        NamespacesFile,
        NamespacesPlan,
        NamespacesSurvey,
        NamespacesTable,
        ProjectDocuments,
        Syntax,
        Unused,
    },
    async_fs_io::AsyncFile,
    iri_namespace::PrefixFinding,
    std::{
        io,
        path::{Path, PathBuf},
    },
};

/// The file to create or update.
struct Target {
    /// What messages call it.
    name:   PathBuf,
    folder: PathBuf,
    path:   PathBuf,
    /// Notices when another program writes to the file, if there is one.
    old:    Option<Replacement>,
}

impl Target {
    async fn open(folder: &Path, mode: Mode) -> Result<Self, Failure> {
        let name = Tool::name_in(folder, Path::new(NamespacesFile::NAME));
        let folder = async_fs_io::canonicalize(folder).await?;
        if !async_fs_io::metadata(&folder).await?.is_dir() {
            return Err(Failure::NotAFolder);
        }
        let mut path = folder.join(NamespacesFile::NAME);
        let old = if async_fs_io::try_exists(&path).await? {
            // A link stays a link: the file it leads to is replaced.
            path = async_fs_io::canonicalize(&path).await?;
            Some(Replacement::open(path.clone(), mode).await?)
        } else {
            None
        };
        Ok(Self { name, folder, path, old })
    }

    async fn write(self, table: &NamespacesTable) -> Result<(), Failure> {
        let text = table.to_string();
        let Some(mut old) = self.old else {
            // This fails if another program created the file meanwhile.
            let mut file = AsyncFile::create_new(&self.path).await?;
            file.write_all(text.as_bytes()).await?;
            file.flush().await?;
            return Ok(file.sync_all().await?);
        };
        if let Err(error) = DocumentSink::write(&mut old, text.as_bytes()).await
        {
            old.discard().await?;
            return Err(error.into());
        }
        old.commit().await?;
        Ok(())
    }
}

impl Tool {
    /// Run `graphfmt namespaces`.
    pub(super) async fn namespaces(
        &mut self,
        formatter: &CanonicalFormatter,
        arguments: &NamespacesArguments,
    ) -> io::Result<ExitCode> {
        let folder = arguments.folder.as_path();
        match self.update(formatter, folder, arguments).await {
            Ok(code) => Ok(code),
            Err(failure) => self.fail(folder, &failure).await,
        }
    }

    async fn update(
        &mut self,
        formatter: &CanonicalFormatter,
        folder: &Path,
        arguments: &NamespacesArguments,
    ) -> Result<ExitCode, Failure> {
        let mode = if arguments.check {
            Mode::Check
        } else {
            Mode::Write
        };
        let target = Target::open(folder, mode).await?;
        let mut survey = formatter.new_survey();
        let code = self.survey(formatter, folder, &target, &mut survey).await?;
        if code != ExitCode::Success {
            let line = format!(
                "{}: error: not updated, because not every file could be \
                 read\n",
                target.name.display()
            );
            self.console.warn(&line).await?;
            return Ok(code);
        }
        let here = self.projects.find(&target.folder).await?;
        let (mut own, mut above) = (NamespacesTable::default(), Vec::new());
        for file in here.files() {
            if file.path().parent() == Some(&target.folder) {
                own = file.table().clone();
            } else {
                above.push(file.table());
            }
        }
        let unused = if arguments.prune {
            Unused::Prune
        } else {
            Unused::Keep
        };
        let plan = survey.plan(&own, &above, unused);
        self.report(&target.name, &plan).await?;
        if plan.changes().is_empty() {
            return Ok(ExitCode::Success);
        }
        if arguments.check {
            let line = format!("{}\n", target.name.display());
            self.console.print(&line).await?;
            return Ok(ExitCode::WouldChange);
        }
        target.write(plan.table()).await?;
        Ok(ExitCode::Success)
    }

    /// Read every document in the folder of `target`, and report those that
    /// cannot be read.
    async fn survey(
        &mut self,
        formatter: &CanonicalFormatter,
        folder: &Path,
        target: &Target,
        survey: &mut NamespacesSurvey,
    ) -> Result<ExitCode, Failure> {
        let mut code = ExitCode::Success;
        let mut documents = ProjectDocuments::open(&target.folder).await?;
        while let Some((path, syntax)) = documents.next().await? {
            let relative = path.strip_prefix(&target.folder).unwrap_or(&path);
            let name = Self::name_in(folder, relative);
            let read = self.read(formatter, &path, &name, syntax, survey);
            if let Err(failure) = read.await {
                code = code.then(self.fail(&name, &failure).await?);
            }
        }
        Ok(code)
    }

    async fn read(
        &mut self,
        formatter: &CanonicalFormatter,
        path: &Path,
        name: &Path,
        syntax: Syntax,
        survey: &mut NamespacesSurvey,
    ) -> Result<(), Failure> {
        let folder = path.parent().unwrap_or(path);
        let project = self.projects.find(folder).await?;
        if project.excluding(path).is_some() {
            return Ok(());
        }
        let content = self.arguments.content(path, path).await?;
        let syntax = content.unwrap_or(syntax);
        if !syntax.format().is_convertible() {
            // It has no graph.
            return Ok(());
        }
        let mut source = AsyncFile::open(path).await?;
        let length = source.metadata().await?.len();
        let read = Box::pin(formatter.survey(
            &mut source,
            Some(length),
            syntax,
            name,
            &project,
            survey,
        ))
        .await;
        match read {
            Ok(()) => Ok(()),
            Err(error) => {
                let advice = BaseAdvice::InFile(syntax);
                let source = (&mut source, syntax);
                Err(Failure::locate(error, source, advice).await?)
            },
        }
    }

    async fn report(
        &mut self,
        name: &Path,
        plan: &NamespacesPlan,
    ) -> io::Result<()> {
        let name = name.display();
        for conflict in plan.conflicts() {
            let line = format!("{name}: warning: {conflict}\n");
            self.console.warn(&line).await?;
        }
        for finding in plan.near_duplicates() {
            if let PrefixFinding::NearDuplicate {
                namespace,
                known,
                differences,
                ..
            } = finding
            {
                let line = format!(
                    "{name}: warning: <{namespace}> is almost <{known}>; they \
                     differ in: {differences}\n"
                );
                self.console.warn(&line).await?;
            }
        }
        for change in plan.changes() {
            let line = format!("{name}: note: {change}\n");
            self.console.warn(&line).await?;
        }
        Ok(())
    }

    /// What messages call the file `name` in `folder`.
    fn name_in(folder: &Path, name: &Path) -> PathBuf {
        if folder == Path::new(".") {
            name.to_owned()
        } else {
            folder.join(name)
        }
    }
}
