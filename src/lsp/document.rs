//! [`Document`] — one document that is open in the editor.

use {
    super::position::{Cursor, Encoding},
    crate::{ContentError, FormatError, Syntax, opening::Opening},
    async_lsp::lsp_types::{
        TextDocumentContentChangeEvent,
        TextDocumentItem,
        Url,
    },
    std::{
        path::{Path, PathBuf},
        sync::Arc,
    },
    tokio_util::{sync::CancellationToken, task::AbortOnDropHandle},
};

/// Why the server does not know the text of a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(super) enum Unfollowed {
    #[error(
        "the open documents are longer than 64 MiB together; close some and \
         open this one again, or use the command"
    )]
    TooLong,
    #[error(
        "the editor sent a change that does not fit the text; close the \
         document and open it again"
    )]
    OutOfStep,
}

/// One document that is open in the editor.
pub(super) struct Document {
    /// What messages call it.
    pub(super) name:    PathBuf,
    /// The syntax by its name, unless graphfmt leaves the document alone. The
    /// content can tell another one.
    pub(super) syntax:  Option<Syntax>,
    /// Whether the content counts, and not only the name.
    has_opening:        bool,
    pub(super) version: i32,
    text:               Result<Arc<String>, Unfollowed>,
    /// Stops what works on this version.
    outdated:           CancellationToken,
    /// Reads this version for errors, now or in a moment.
    check:              Option<AbortOnDropHandle<()>>,
}

/// One version of a document.
pub(super) struct Snapshot {
    pub(super) name:     PathBuf,
    /// As the name or the content tells.
    syntax:              Result<Syntax, ContentError>,
    pub(super) text:     Arc<String>,
    pub(super) outdated: CancellationToken,
}

impl Snapshot {
    /// The syntax, which can be another one in the next version.
    pub(super) fn syntax(&self) -> Result<Syntax, FormatError> {
        Ok(self.syntax?)
    }
}

impl Document {
    /// The document, with at most `room` bytes of text.
    pub(super) fn open(item: TextDocumentItem, room: usize) -> Self {
        let TextDocumentItem { uri, language_id, version, text } = item;
        let syntax = Self::syntax(&uri, &language_id);
        let text = if syntax.is_none() {
            // It is left alone, so its text is not kept.
            String::new()
        } else {
            text
        };
        Self {
            name: Self::name(&uri),
            syntax,
            has_opening: Opening::counts_for(Path::new(uri.path())),
            version,
            text: Self::within(text, room),
            outdated: CancellationToken::new(),
            check: None,
        }
    }

    /// The name of the file tells the syntax, as for the command. The language
    /// is asked only if the name says nothing, because editors do not agree on
    /// it for RDF/XML. A file that is just `.xml` is most often not a graph.
    fn syntax(uri: &Url, language: &str) -> Option<Syntax> {
        let path = Path::new(uri.path());
        let syntax = match Syntax::of_path(path) {
            Some(_) => Syntax::of_graph(path),
            None => Syntax::of_language(language),
        };
        syntax.filter(|it| it.format().is_writable)
    }

    /// The syntax of a document that a person chose to convert, also if most
    /// documents with such a name or language have no graph. The `text` is not
    /// known for a document that is not open.
    pub(super) fn any_syntax(
        uri: &Url,
        language: &str,
        text: Option<&str>,
    ) -> Option<Syntax> {
        let path = Path::new(uri.path());
        if let Some(text) = text &&
            Opening::counts_for(path)
        {
            return Syntax::of_content(path, text.as_bytes()).ok();
        }
        Syntax::of_path(path)
            .or_else(|| Syntax::of_language(language))
            // Editors call HTML and XML by their extensions.
            .or_else(|| {
                Syntax::of_path(&Path::new("a").with_extension(language))
            })
    }

    pub(super) fn name(uri: &Url) -> PathBuf {
        Self::path(uri).unwrap_or_else(|| PathBuf::from(uri.as_str()))
    }

    /// The path of the document, if it is a file.
    pub(super) fn path(uri: &Url) -> Option<PathBuf> {
        if uri.scheme() == "file" {
            uri.to_file_path().ok()
        } else {
            None
        }
    }

    fn within(text: String, room: usize) -> Result<Arc<String>, Unfollowed> {
        if text.len() > room {
            return Err(Unfollowed::TooLong);
        }
        Ok(Arc::new(text))
    }

    /// The bytes that this document takes.
    pub(super) fn size(&self) -> usize {
        self.text.as_ref().map_or(0, |text| text.len())
    }

    /// Take the changes that make the next version, with at most `room` bytes
    /// of text. All that works on the last version stops.
    pub(super) fn change(
        &mut self,
        version: i32,
        changes: Vec<TextDocumentContentChangeEvent>,
        encoding: Encoding,
        room: usize,
    ) {
        self.version = version;
        self.stop();
        if self.syntax.is_none() {
            return;
        }
        for change in changes {
            if let Err(reason) = self.apply(change, encoding, room) {
                self.text = Err(reason);
            }
        }
    }

    fn apply(
        &mut self,
        change: TextDocumentContentChangeEvent,
        encoding: Encoding,
        room: usize,
    ) -> Result<(), Unfollowed> {
        let Some(range) = change.range else {
            self.text = Self::within(change.text, room);
            return Ok(());
        };
        // Only a whole text helps after an earlier failure.
        let text = self.text.as_mut().map_err(|reason| *reason)?;
        let mut cursor = Cursor::new(text, encoding);
        let start = cursor.offset(range.start);
        let end = cursor.offset(range.end);
        let (Some(start), Some(end)) = (start, end) else {
            return Err(Unfollowed::OutOfStep);
        };
        if end < start {
            return Err(Unfollowed::OutOfStep);
        }
        if text.len() - (end - start) + change.text.len() > room {
            return Err(Unfollowed::TooLong);
        }
        Arc::make_mut(text).replace_range(start..end, &change.text);
        Ok(())
    }

    /// Stop all that works on this version.
    pub(super) fn stop(&mut self) {
        self.check = None;
        let next = CancellationToken::new();
        std::mem::replace(&mut self.outdated, next).cancel();
    }

    /// Replace the check of the document.
    pub(super) fn set_check(&mut self, check: AbortOnDropHandle<()>) {
        self.check = Some(check);
    }

    /// This version, unless graphfmt leaves the document alone.
    pub(super) fn snapshot(&self) -> Result<Option<Snapshot>, Unfollowed> {
        let Some(syntax) = self.syntax else {
            return Ok(None);
        };
        let text = self.text.as_ref().map_err(|reason| *reason)?;
        let syntax = if self.has_opening {
            Syntax::of_content(&self.name, text.as_bytes())
        } else {
            Ok(syntax)
        };
        Ok(Some(Snapshot {
            name: self.name.clone(),
            syntax,
            text: Arc::clone(text),
            outdated: self.outdated.clone(),
        }))
    }
}

#[cfg(test)]
mod tests;
