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
            return Syntax::of_content(text.as_bytes()).ok();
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
            Syntax::of_content(text.as_bytes())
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
mod tests {
    use {
        super::{Document, Encoding, Unfollowed},
        crate::Syntax,
        async_lsp::lsp_types::{
            Position,
            Range,
            TextDocumentContentChangeEvent,
            TextDocumentItem,
            Url,
        },
    };

    fn open(uri: &str, language: &str, text: &str) -> Document {
        let uri = Url::parse(uri).unwrap();
        let (language, text) = (language.to_owned(), text.to_owned());
        Document::open(TextDocumentItem::new(uri, language, 1, text), 20)
    }

    fn change(
        range: Option<[(u32, u32); 2]>,
        text: &str,
    ) -> TextDocumentContentChangeEvent {
        let range = range.map(|range| {
            let [start, end] = range.map(|(line, at)| Position::new(line, at));
            Range::new(start, end)
        });
        let text = text.to_owned();
        TextDocumentContentChangeEvent { range, range_length: None, text }
    }

    #[test]
    fn the_name_tells_the_syntax_before_the_language() {
        for (uri, language, syntax) in [
            (
                "file:///a/b.ttl",
                "plaintext",
                Some(Syntax::Turtle),
            ),
            ("file:///a/b.rdf", "xml", Some(Syntax::RdfXml)),
            ("file:///a/b.n3", "plaintext", Some(Syntax::N3)),
            ("untitled:Untitled-1", "n3", Some(Syntax::N3)),
            ("file:///a/b.jsonld", "json", Some(Syntax::JsonLd)),
            (
                "untitled:Untitled-1",
                "jsonld",
                Some(Syntax::JsonLd),
            ),
            ("file:///a/b.json", "json", None),
            ("file:///a/b.json", "jsonld", None),
            ("file:///a/b.OWL", "turtle", Some(Syntax::RdfXml)),
            ("file:///a/b.xml", "xml", None),
            ("file:///a/pom.xml", "turtle", None),
            ("file:///a/b.html", "html", None),
            ("file:///a/b.htm", "turtle", None),
            ("file:///a/b.xhtml", "html", None),
            ("untitled:Untitled-1", "html", None),
            ("file:///a/b.txt", "turtle", Some(Syntax::Turtle)),
            (
                "file:///a/b.nt",
                "plaintext",
                Some(Syntax::NTriples),
            ),
            (
                "file:///a/b.nq",
                "plaintext",
                Some(Syntax::NQuads),
            ),
            ("untitled:1", "ntriples", Some(Syntax::NTriples)),
            ("untitled:1", "nquads", Some(Syntax::NQuads)),
            ("file:///a/b.txt", "plaintext", None),
            (
                "untitled:Untitled-1",
                "turtle",
                Some(Syntax::Turtle),
            ),
            ("untitled:Untitled-1", "xml", None),
            ("untitled:/a/b.rdf", "xml", Some(Syntax::RdfXml)),
        ] {
            assert_eq!(open(uri, language, "").syntax, syntax, "{uri}");
        }
    }

    #[test]
    fn a_person_can_choose_any_graph() {
        for (uri, language, syntax) in [
            ("file:///a/b.ttl", "xml", Some(Syntax::Turtle)),
            ("file:///a/b.xml", "xml", Some(Syntax::RdfXml)),
            ("file:///a/b.html", "html", Some(Syntax::Html)),
            ("file:///a/b.txt", "turtle", Some(Syntax::Turtle)),
            ("untitled:Untitled-1", "html", Some(Syntax::Html)),
            ("untitled:Untitled-1", "xml", Some(Syntax::RdfXml)),
            ("untitled:Untitled-1", "plaintext", None),
            ("untitled:Untitled-1", "", None),
        ] {
            let uri = Url::parse(uri).unwrap();
            let found = Document::any_syntax(&uri, language, Some(""));
            assert_eq!(found, syntax, "{uri} {language}");
        }
        let uri = Url::parse("file:///a/b.owl").unwrap();
        for (text, syntax) in [
            (None, Some(Syntax::RdfXml)),
            (Some("[] a <urn:B> ."), Some(Syntax::Turtle)),
            (Some("?"), None),
        ] {
            assert_eq!(Document::any_syntax(&uri, "xml", text), syntax);
        }
    }

    /// While a person types, the format can become another one.
    #[test]
    fn the_content_counts_in_each_version() {
        let mut document = open("file:///a.owl", "xml", "<?xml?>");
        for (text, syntax) in [
            ("<?xml?>", Some(Syntax::RdfXml)),
            ("Ontology()", Some(Syntax::OwlFunctional)),
            ("", None),
            ("[] a <urn:B> .", Some(Syntax::Turtle)),
        ] {
            document.change(2, vec![change(None, text)], Encoding::Utf8, 20);
            let snapshot = document.snapshot().unwrap().unwrap();
            assert_eq!(snapshot.syntax().ok(), syntax, "{text}");
        }
    }

    #[test]
    fn changes_apply_one_after_the_other() {
        let mut document = open("file:///a.ttl", "", "a\u{1F600}b\nc\n");
        let changes = vec![
            change(Some([(0, 1), (0, 3)]), "x"),
            change(Some([(0, 2), (1, 0)]), ""),
            change(Some([(1, 0), (1, 0)]), "d"),
        ];
        document.change(2, changes, Encoding::Utf16, 20);
        let snapshot = document.snapshot().unwrap().unwrap();
        assert_eq!(*snapshot.text, "axc\nd");
        assert_eq!(document.version, 2);
    }

    #[test]
    fn a_text_that_cannot_be_followed_waits_for_a_whole_one() {
        let far = Some([(7, 0), (7, 0)]);
        let start = Some([(0, 0), (0, 0)]);
        let turned = Some([(0, 1), (0, 0)]);
        for (range, text, reason) in [
            (far, "x", Unfollowed::OutOfStep),
            (turned, "x", Unfollowed::OutOfStep),
            (start, "12345678901234567890", Unfollowed::TooLong),
            (None, "123456789012345678901", Unfollowed::TooLong),
        ] {
            let mut document = open("file:///a.ttl", "", "a\n");
            let changes = vec![change(range, text), change(start, "y")];
            document.change(2, changes, Encoding::Utf8, 20);
            assert_eq!(document.snapshot().err(), Some(reason));
            document.change(3, vec![change(None, "z")], Encoding::Utf8, 20);
            let snapshot = document.snapshot().unwrap().unwrap();
            assert_eq!(*snapshot.text, "z");
        }
    }

    #[test]
    fn a_change_stops_what_works_on_the_last_version() {
        let mut document = open("file:///a.ttl", "", "a\n");
        let old = document.snapshot().unwrap().unwrap();
        document.change(2, Vec::new(), Encoding::Utf8, 20);
        let new = document.snapshot().unwrap().unwrap();
        assert!(old.outdated.is_cancelled());
        assert!(!new.outdated.is_cancelled());
    }
}
