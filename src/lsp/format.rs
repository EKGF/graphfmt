//! [`Press`] — formats documents, one at a time.

use {
    super::{
        document::{Document, Snapshot},
        edits::Edits,
        failure::Failure,
        input::{Input, Output},
        position::Encoding,
        remarks::Remarks,
    },
    crate::{
        FormatBudget,
        FormatError,
        ProjectLookup,
        ProjectPrefixes,
        tool::{Layout, Workshop},
    },
    async_fs_io::FsError,
    async_lsp::lsp_types::{MessageType, TextEdit, Url},
    std::{
        path::{Path, PathBuf},
        sync::Arc,
    },
    tokio::sync::Mutex,
};

/// Formats documents, one at a time, with one workshop for all of them.
#[derive(Clone, Default)]
pub(super) struct Press(Arc<Mutex<Option<Workshop>>>);

/// One document to format.
pub(super) struct Order {
    pub(super) uri:      Url,
    pub(super) snapshot: Snapshot,
    pub(super) layout:   Layout,
    pub(super) encoding: Encoding,
}

/// One document to convert.
pub(super) struct Conversion {
    pub(super) uri:    Url,
    pub(super) text:   Arc<String>,
    pub(super) layout: Layout,
}

/// What the command would print.
pub(super) type Lines = Vec<(MessageType, String)>;

/// The edits that format a document, and what the command would print.
pub(super) struct Formatted {
    /// None at all if a `.namespaces` file excludes the document: then it is
    /// not known whether it is formatted.
    pub(super) edits: Option<Vec<TextEdit>>,
    pub(super) lines: Lines,
}

impl Press {
    /// Format a document. Nothing is left behind if this is dropped.
    pub(super) async fn format(
        self,
        order: Order,
    ) -> Result<Formatted, Failure> {
        let mut workshop = self.0.lock().await;
        // The `.namespaces` files can have changed since the last time.
        let project = Project::of(&order.uri).await?;
        let Order { snapshot: Snapshot { name, text, .. }, .. } = order;
        if let Some(line) = project.exclusion(&name) {
            let lines = vec![(MessageType::INFO, line)];
            return Ok(Formatted { edits: None, lines });
        }
        let workshop = Self::ready(&mut workshop).await?;
        let (new, lines) =
            project.write(workshop, name, &text, order.layout).await?;
        let edits = Edits::between(&text, &new, order.encoding);
        Ok(Formatted { edits: Some(edits), lines })
    }

    /// Convert a document. The prefixes are those for its place. A file that
    /// excludes it from formatting does not count: it stays as it is.
    pub(super) async fn convert(
        self,
        conversion: Conversion,
    ) -> Result<(String, Lines), Failure> {
        let mut workshop = self.0.lock().await;
        let Conversion { uri, text, layout } = conversion;
        let project = Project::of(&uri).await?;
        let workshop = Self::ready(&mut workshop).await?;
        let name = Document::name(&uri);
        project.write(workshop, name, &text, layout).await
    }

    /// Find the first error in a document.
    pub(super) async fn check(
        &self,
        snapshot: &Snapshot,
    ) -> Result<(), FormatError> {
        let syntax = snapshot.syntax()?;
        let mut workshop = self.0.lock().await;
        let formatters = Self::ready(&mut workshop).await?.formatters();
        let text = Input::new(Arc::clone(&snapshot.text));
        let length = snapshot.text.len() as u64;
        let checked = formatters.check(text, length, syntax);
        Box::pin(checked).await
    }

    /// The workshop, a new one if there is none or its folder is gone.
    async fn ready(place: &mut Option<Workshop>) -> Result<&Workshop, FsError> {
        let is_usable = match place {
            Some(workshop) => workshop.is_usable().await?,
            None => false,
        };
        if !is_usable {
            let budget = FormatBudget::default().for_text();
            let root = std::env::temp_dir();
            *place = Some(Workshop::open(&root, budget).await?);
        }
        Ok(place.as_ref().expect("it was opened just now"))
    }

    /// Remove the temporary files.
    pub(super) async fn close(self) -> Result<(), FsError> {
        match self.0.lock().await.take() {
            Some(workshop) => workshop.close().await,
            None => Ok(()),
        }
    }
}

/// What the project of a document says about it.
#[derive(Default)]
struct Project {
    /// The path without links, if the document is a file.
    path:     Option<PathBuf>,
    prefixes: ProjectPrefixes,
}

impl Project {
    /// The project of a document. One without a file has none.
    async fn of(uri: &Url) -> Result<Self, Failure> {
        let Some(path) = Document::path(uri) else {
            return Ok(Self::default());
        };
        let path = Self::canonical(&path).await?;
        let folder = path.parent().unwrap_or(&path);
        let prefixes = ProjectLookup::new().find(folder).await?;
        Ok(Self { path: Some(path), prefixes })
    }

    /// The path without links. The file, and folders above it, do not have to
    /// be there yet.
    async fn canonical(path: &Path) -> Result<PathBuf, FsError> {
        for folder in path.ancestors() {
            if async_fs_io::try_exists(folder).await? {
                let found = async_fs_io::canonicalize(folder).await?;
                return Ok(match path.strip_prefix(folder) {
                    Ok(rest) if !rest.as_os_str().is_empty() => {
                        found.join(rest)
                    },
                    _ => found,
                });
            }
        }
        Ok(path.to_owned())
    }

    /// The document in this layout, and what the command would print.
    async fn write(
        &self,
        workshop: &Workshop,
        name: PathBuf,
        text: &Arc<String>,
        layout: Layout,
    ) -> Result<(String, Lines), Failure> {
        let source = (Input::new(Arc::clone(text)), text.len() as u64);
        let mut remarks = Remarks::about(name);
        let mut output = Output::default();
        let syntax = layout.source();
        let formatted = layout.format(
            workshop.formatters(),
            source,
            &self.prefixes,
            &mut remarks,
            &mut output,
        );
        Box::pin(formatted)
            .await
            .map_err(|error| Failure::format(error, text, syntax))?;
        Ok((output.into_text(), remarks.into_lines()))
    }

    /// The line for the log if the document is to be left alone.
    fn exclusion(&self, name: &Path) -> Option<String> {
        let file = self.prefixes.excluding(self.path.as_deref()?)?;
        let (name, file) = (name.display(), file.path().display());
        Some(format!("{name}: note: excluded by {file}"))
    }
}
