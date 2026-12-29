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
        (
            "file:///a/b.ofn",
            "plaintext",
            Some(Syntax::OwlFunctional),
        ),
        (
            "untitled:1",
            "owl-functional",
            Some(Syntax::OwlFunctional),
        ),
        ("untitled:1", "ofn", Some(Syntax::OwlFunctional)),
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
