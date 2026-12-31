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
        Comments,
        DirectedComments,
        FormatBudget,
        FormatError,
        ProjectLookup,
        ProjectPrefixes,
        RelativeIris,
        tool::{Layout, Reporter, Workshop},
    },
    async_fs_io::{AsyncFile, FsError, Operation},
    async_lsp::lsp_types::{MessageType, TextEdit, Url},
    std::{
        path::{Path, PathBuf},
        sync::Arc,
    },
    tokio::{io::AsyncReadExt, sync::Mutex},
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
        let syntax = order.layout.source();
        let (new, remarks) =
            project.write(workshop, name, &text, order.layout).await?;
        let lines = remarks.into_lines_to_save()?;
        if syntax.is_xml() && project.is_in_utf_16().await? {
            return Err(Failure::Utf16);
        }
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
        let (new, remarks) =
            project.write(workshop, name, &text, layout).await?;
        Ok((new, remarks.into_lines()))
    }

    /// Find the first error in a document, and in `directed` the comments
    /// before it that can look different from what they say. Formatting does
    /// this with the same `options`.
    pub(super) async fn check(
        &self,
        snapshot: &Snapshot,
        options: (Comments, Option<RelativeIris>),
        directed: &mut DirectedComments,
    ) -> Result<(), FormatError> {
        let syntax = snapshot.syntax()?;
        let mut workshop = self.0.lock().await;
        let formatters = Self::ready(&mut workshop).await?.formatters();
        let text = Input::new(Arc::clone(&snapshot.text));
        let source = (text, snapshot.text.len() as u64);
        let checked = formatters.check(source, syntax, options, directed);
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

    /// Whether the document is a file that starts with the byte order mark of
    /// UTF-16. Its first line does not have to name that encoding, so the text
    /// from the editor does not tell.
    async fn is_in_utf_16(&self) -> Result<bool, FsError> {
        let Some(path) = &self.path else {
            return Ok(false)
        };
        let Some(file) = AsyncFile::open_if_exists(path).await? else {
            return Ok(false);
        };
        // bounded: by the length of the mark.
        let mut start = Vec::with_capacity(2);
        file.take(2)
            .read_to_end(&mut start)
            .await
            .map_err(|error| FsError::io(Operation::Read, path, error))?;
        Ok(matches!(start[..], [0xFF, 0xFE] | [0xFE, 0xFF]))
    }

    /// The document in this layout, and what there is to say about it.
    async fn write(
        &self,
        workshop: &Workshop,
        name: PathBuf,
        text: &Arc<String>,
        layout: Layout,
    ) -> Result<(String, Remarks), Failure> {
        let source = (Input::new(Arc::clone(text)), text.len() as u64);
        let mut remarks = Remarks::about(name.clone());
        let mut output = Output::default();
        let syntax = layout.source();
        remarks.misnamed(&name, syntax).await.map_err(|error| {
            Failure::format(FormatError::Write(error), text, syntax)
        })?;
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
        Ok((output.into_text(), remarks))
    }

    /// The line for the log if the document is to be left alone.
    fn exclusion(&self, name: &Path) -> Option<String> {
        let file = self.prefixes.excluding(self.path.as_deref()?)?;
        let (name, file) = (name.display(), file.path().display());
        Some(format!("{name}: note: excluded by {file}"))
    }
}

#[cfg(test)]
mod tests {
    use {
        super::{Order, Press},
        crate::{
            Comments,
            DirectedComments,
            FormatBudget,
            FormatError,
            Syntax,
            lsp::{
                document::Document,
                failure::Failure,
                position::Encoding,
                settings::Settings,
            },
            tool::Workshop,
        },
        async_lsp::lsp_types::{TextDocumentItem, Url},
        std::{num::NonZeroUsize, sync::Arc},
        tokio::sync::Mutex,
    };

    /// The bytes of comments that may wait at one place.
    const LIMIT: NonZeroUsize = NonZeroUsize::new(8 * 1024).unwrap();

    /// The errors of the check while typing and of formatting.
    async fn errors(
        press: &Press,
        (name, text): (&str, &str),
        settings: &str,
    ) -> [Option<FormatError>; 2] {
        let uri = Url::parse(&format!("untitled:{name}")).unwrap();
        let item =
            TextDocumentItem::new(uri.clone(), String::new(), 1, text.into());
        let document = Document::open(item, usize::MAX);
        let snapshot = document.snapshot().unwrap().unwrap();
        let settings = serde_json::from_str(settings).unwrap();
        let (settings, _) = Settings::of_section(settings).unwrap();
        let layout = settings.layout(snapshot.syntax().unwrap()).unwrap();
        let mut directed = DirectedComments::NONE;
        let options = (layout.comments(), layout.relative_iris());
        let checked = press.check(&snapshot, options, &mut directed).await;
        if checked.is_ok() {
            let is_kept = layout.comments() != Comments::Remove;
            assert_eq!(directed.first().is_some(), is_kept, "{name}");
        }
        let encoding = Encoding::Utf16;
        let order = Order { uri, snapshot, layout, encoding };
        let formatted = match press.clone().format(order).await {
            Ok(_) => None,
            Err(Failure::Format { error, .. }) => Some(error),
            Err(failure) => panic!("{name}: {failure}"),
        };
        [checked.err(), formatted]
    }

    /// The check while typing finds too many comments at one place exactly if
    /// formatting refuses them.
    #[tokio::test]
    async fn too_many_comments_are_an_error_for_both() {
        let budget = FormatBudget::default().for_text();
        let budget = budget.with_event_bytes(LIMIT);
        let root = std::env::temp_dir();
        let workshop = Workshop::open(&root, budget).await.unwrap();
        let press = Press(Arc::new(Mutex::new(Some(workshop))));
        let statement = "<http://e.x/s> <http://e.x/p> \"1\" .\n";
        let xml = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-\
                   syntax-ns#\">\n";
        for (name, before, after) in [
            ("a.ttl", statement, statement),
            ("a.trig", statement, statement),
            ("a.nt", statement, statement),
            ("a.nq", statement, statement),
            // Inside a declaration of Notation3.
            (
                "a.n3",
                "@prefix e:\n",
                "<http://e.x/> .\ne:a e:b e:c .\n",
            ),
            // And above a statement.
            (
                "b.n3",
                "<urn:a> <urn:b> 1 .\n",
                "<urn:c> <urn:b> 1 .\n",
            ),
            (
                "a.ofn",
                "Ontology(<urn:o>\n",
                "Import(<urn:i>)\n)\n",
            ),
            ("a.rdf", xml, "</rdf:RDF>\n"),
        ] {
            let is_xml = name == "a.rdf";
            for (count, is_much) in [(4, false), (400, true)] {
                let comment = if is_xml {
                    "<!-- \u{202E}a comment of some length -->\n"
                } else {
                    "# \u{202E}a comment of some length\n"
                };
                let comments = comment.repeat(count);
                let text = format!("{before}{comments}{after}");
                for (settings, reads) in [
                    ("{}", true),
                    (r#"{"comments": "keep"}"#, true),
                    (r#"{"comments": "remove"}"#, false),
                    (r#"{"layout": "fibo"}"#, false),
                ] {
                    if settings.contains("fibo") && !is_xml {
                        continue;
                    }
                    let found = errors(&press, (name, &text), settings).await;
                    let [checked, formatted] =
                        found.map(|error| error.map(|it| it.to_string()));
                    let place = format!("{name}, {count}, {settings}");
                    assert_eq!(checked, formatted, "{place}");
                    // N-Triples and N-Quads count the comments that they
                    // remove, and hold those of one place for that. For the
                    // reader of Notation3 a declaration is one token.
                    let reads =
                        reads || matches!(name, "a.nt" | "a.nq" | "a.n3");
                    assert_eq!(
                        checked.is_some(),
                        reads && is_much,
                        "{place}: {checked:?}"
                    );
                }
            }
        }
        press.close().await.unwrap();
    }

    /// Settings with which a document is not formatted say nothing about its
    /// comments; all others say what formatting does.
    #[test]
    fn the_layout_knows_what_happens_to_the_comments() {
        for (settings, syntax, comments) in [
            ("{}", Syntax::Turtle, Comments::ToNotes),
            ("{}", Syntax::N3, Comments::Keep),
            ("{}", Syntax::JsonLd, Comments::Remove),
            ("{}", Syntax::OwlFunctional, Comments::ToNotes),
            (
                r#"{"comments": "remove"}"#,
                Syntax::N3,
                Comments::Remove,
            ),
            (
                r#"{"layout": "fibo"}"#,
                Syntax::RdfXml,
                Comments::Remove,
            ),
        ] {
            let settings = serde_json::from_str(settings).unwrap();
            let (settings, _) = Settings::of_section(settings).unwrap();
            let layout = settings.layout(syntax).unwrap();
            assert_eq!(layout.comments(), comments, "{syntax}");
        }
    }
}
