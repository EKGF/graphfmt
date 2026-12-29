//! Files that end in `.owl`: the content tells the format.

mod common;

use common::Folder;

const XML: &str = include_str!("fixtures/form1/in/entities.rdf");
const TURTLE: &str = include_str!("fixtures/form1/in/design.ttl");
const FUNCTIONAL: &str = include_str!("fixtures/functional/in/shop.ofn");

async fn repository() -> Folder {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder
}

/// Each keeps its format, and becomes what a file with a clear name does.
#[tokio::test]
async fn the_content_tells_the_format() {
    let folder = repository().await;
    for (clear, text) in
        [("a.rdf", XML), ("a.ttl", TURTLE), ("a.ofn", FUNCTIONAL)]
    {
        for text in [text.to_owned(), format!("\u{FEFF}\n{text}")] {
            if text.starts_with("\u{FEFF}\n<?xml") {
                // Nothing may be before this.
                continue;
            }
            folder.write(clear, &text).await;
            folder.write("a.owl", &text).await;
            let expected = folder.run(&[clear], "").await;
            assert_eq!(expected.code, 0, "{}", expected.errors);
            let ran = folder.run(&["a.owl"], "").await;
            assert_eq!(ran.code, 0, "{}", ran.errors);
            assert_eq!(
                ran.errors,
                expected.errors.replace(clear, "a.owl")
            );
            let formatted = folder.read("a.owl").await;
            assert_ne!(formatted, text);
            assert_eq!(formatted, folder.read(clear).await);
            let ran = folder.run(&["--check", "a.owl"], "").await;
            assert_eq!(ran.code, 0);
        }
    }
}

#[tokio::test]
async fn a_conversion_reads_the_format_of_the_content() {
    let folder = repository().await;
    folder.write("a.owl", TURTLE).await;
    folder.write("a.ttl", TURTLE).await;
    for name in ["a.owl", "a.ttl"] {
        let output = format!("{name}.rdf");
        let ran = folder.run(&[name, "-o", &output], "").await;
        assert_eq!(ran.code, 0, "{}", ran.errors);
    }
    assert_eq!(
        folder.read("a.owl.rdf").await,
        folder.read("a.ttl.rdf").await
    );
    // A new file is RDF/XML, as its name says.
    let ran = folder.run(&["a.ttl", "-o", "new.owl"], "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    assert_eq!(
        folder.read("new.owl").await,
        folder.read("a.ttl.rdf").await
    );

    folder.write("f.owl", FUNCTIONAL).await;
    let ran = folder.run(&["f.owl", "-o", "f.ttl"], "").await;
    assert_eq!(ran.code, 2);
    assert!(
        ran.errors.contains("cannot convert"),
        "{}",
        ran.errors
    );
}

#[tokio::test]
async fn what_fits_nothing_is_left_alone() {
    let folder = repository().await;
    for (text, message) in [
        (
            "{}",
            "the start of the file does not tell its format: it is not \
             RDF/XML, OWL/XML, OWL functional syntax or Turtle. If it has \
             another one, add --syntax",
        ),
        (
            "Prefix: ex: <http://e.x/>\nOntology: <http://e.x/o>\n",
            "this is OWL Manchester syntax, which graphfmt cannot format yet. \
             If it is something else, add --syntax",
        ),
    ] {
        folder.write("a.owl", text).await;
        let ran = folder.run(&["a.owl"], "").await;
        assert_eq!(ran.code, 3);
        assert_eq!(
            ran.errors,
            format!("a.owl:1:1: error: {message}\n")
        );
        assert_eq!(folder.read("a.owl").await, text);
    }
}

/// Only XML can be in UTF-16.
#[tokio::test]
async fn utf_16_is_decoded_before_it_is_judged() {
    let folder = repository().await;
    let utf_16 = |text: &str| -> Vec<u8> {
        let text = format!("\u{FEFF}{text}");
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    };
    let path = folder.path("a.owl");
    let xml = XML.replacen("<?xml version=\"1.0\"?>", "", 1);
    async_fs_io::write_bytes(&path, &utf_16(&xml))
        .await
        .unwrap();
    folder.write("a.rdf", &xml).await;
    for name in ["a.owl", "a.rdf"] {
        let ran = folder.run(&[name], "").await;
        assert_eq!(ran.code, 0, "{}", ran.errors);
    }
    assert_eq!(
        folder.read("a.owl").await,
        folder.read("a.rdf").await
    );

    let xml = "<Ontology xmlns=\"http://www.w3.org/2002/07/owl#\"/>";
    async_fs_io::write_bytes(&path, &utf_16(xml)).await.unwrap();
    let ran = folder.run(&["a.owl"], "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    assert_eq!(
        ran.errors.lines().next(),
        Some("a.owl: note: the file is in UTF-16LE; graphfmt writes UTF-8")
    );
    let expected = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}\n</Ontology>\n",
        xml.replace("/>", ">")
    );
    assert_eq!(folder.read("a.owl").await, expected);

    let bytes = utf_16(FUNCTIONAL);
    async_fs_io::write_bytes(&path, &bytes).await.unwrap();
    let ran = folder.run(&["a.owl"], "").await;
    assert_eq!(ran.code, 3);
    assert_eq!(
        ran.errors,
        "a.owl:1:1: error: this is OWL functional syntax in UTF-16, but OWL \
         functional syntax is always in UTF-8; save it so\n"
    );
    let left = async_fs_io::read_bounded(&path, 1 << 20).await.unwrap();
    assert!(left == bytes, "the file changed");
}

#[tokio::test]
async fn the_option_wins() {
    let folder = repository().await;
    // These are statements of Turtle too, but without a layout of their own.
    let lines = "<urn:b> <urn:p> <urn:c> .\n<urn:a> <urn:p> <urn:c> .\n";
    folder.write("a.owl", lines).await;
    let ran = folder.run(&["--syntax", "n-triples", "a.owl"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    let sorted = "<urn:a> <urn:p> <urn:c> .\n<urn:b> <urn:p> <urn:c> .\n";
    assert_eq!(folder.read("a.owl").await, sorted);
    // The layout of FIBO is always RDF/XML.
    for options in [&["--syntax", "rdf-xml"][..], &["--fibo"]] {
        let ran = folder.run(&[options, &["a.owl"]].concat(), "").await;
        assert_eq!(ran.code, 3, "{}", ran.errors);
        assert!(
            !ran.errors.contains("does not tell"),
            "{}",
            ran.errors
        );
    }
}

/// Such a file is formatted as what it is, with a note.
#[tokio::test]
async fn rdf_xml_can_have_the_name_of_owl_xml() {
    let folder = repository().await;
    folder.write("a.owx", XML).await;
    folder.write("a.rdf", XML).await;
    let expected = folder.run(&["a.rdf"], "").await;
    assert_eq!(expected.code, 0, "{}", expected.errors);
    let ran = folder.run(&["a.owx"], "").await;
    let note = "a.owx: note: this is RDF/XML, although the name says OWL/XML; \
                it stays RDF/XML\n";
    let errors = expected.errors.replace("a.rdf", "a.owx");
    assert_eq!(ran.code, 0, "{}", ran.errors);
    assert_eq!(ran.errors, format!("{note}{errors}"));
    assert_eq!(
        folder.read("a.owx").await,
        folder.read("a.rdf").await
    );
    let ran = folder.run(&["--check", "a.owx"], "").await;
    assert_eq!((ran.code, ran.output.as_str()), (0, ""));

    for output in ["x.ttl", "r.ttl"] {
        let input = if output == "x.ttl" { "a.owx" } else { "a.rdf" };
        let ran = folder.run(&[input, "-o", output], "").await;
        assert_eq!(ran.code, 0, "{}", ran.errors);
    }
    assert_eq!(
        folder.read("x.ttl").await,
        folder.read("r.ttl").await
    );

    // The option wins, and any other content is an error in OWL/XML.
    let ran = folder.run(&["--syntax", "owl-xml", "a.owx"], "").await;
    assert_eq!(ran.code, 3, "{}", ran.errors);
    folder.write("a.owx", TURTLE).await;
    let ran = folder.run(&["a.owx"], "").await;
    assert_eq!(ran.code, 3);
    assert_eq!(
        ran.errors,
        "a.owx:1:1: error: the document does not start with an element of XML \
         but with text: \"@prefix ex:\"\n"
    );
}

/// `graphfmt namespaces` reads each file in its own format.
#[tokio::test]
async fn the_namespaces_of_every_graph_count() {
    let folder = repository().await;
    let turtle =
        "PREFIX shop: <http://shop.example/terms#>\n<urn:a> shop:name 1 .\n";
    folder.write("a.owl", turtle).await;
    folder.write("b.owl", FUNCTIONAL).await;
    let ran = folder.run(&["namespaces"], "").await;
    assert_eq!(
        (ran.code, ran.errors.as_str()),
        (
            0,
            ".namespaces: note: add 'ex:' for <http://example.com/shop#>\n\
             .namespaces: note: add 'shop:' for <http://shop.example/terms#>\n"
        )
    );
}
