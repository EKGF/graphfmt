//! The command line for RDF/XML in canonical form 1.

mod common;

use {
    common::{Folder, turtle::Graph},
    graphfmt::Syntax,
};

const INPUT: &str = include_str!("fixtures/in/lists.rdf");

const FORMATTED: &str = include_str!("fixtures/form1/out/design.rdf");

#[tokio::test]
async fn the_name_of_the_file_tells_the_syntax() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for name in ["a.rdf", "a.owl", "a.xml"] {
        let compact = FORMATTED.replace("    ", "");
        folder.write(name, &compact).await;
        let check = folder.run(&["--check", name], "").await;
        assert_eq!(
            (check.code, check.output),
            (1, format!("{name}\n"))
        );
        let ran = folder.run(&[name], "").await;
        assert_eq!(
            (ran.code, ran.output, ran.errors),
            (0, String::new(), String::new())
        );
        assert_eq!(folder.read(name).await, FORMATTED);
        assert_eq!(folder.run(&["--check", name], "").await.code, 0);
    }
    let ran = folder.run(&["--syntax", "rdf-xml"], FORMATTED).await;
    assert_eq!((ran.code, ran.output.as_str()), (0, FORMATTED));
}

/// Form 1 has only the prefixes in use, so what `--fibo` made of the file
/// before makes no difference.
#[tokio::test]
async fn the_layout_of_the_source_makes_no_difference() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("a.rdf", INPUT).await;
    folder.write("b.rdf", INPUT).await;
    assert_eq!(folder.run(&["--fibo", "b.rdf"], "").await.code, 0);
    assert_ne!(folder.read("b.rdf").await, INPUT);
    assert_eq!(folder.run(&["a.rdf", "b.rdf"], "").await.code, 0);
    assert_eq!(
        folder.read("a.rdf").await,
        folder.read("b.rdf").await
    );
}

/// The entities of a document type are gone, and what they stand for stays.
#[tokio::test]
async fn entities_are_written_out() {
    let input = include_str!("fixtures/form1/in/entities.rdf");
    let expected = include_str!("fixtures/form1/out/entities.rdf");
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("a.rdf", input).await;
    let ran = folder.run(&["a.rdf"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    assert_eq!(folder.read("a.rdf").await, expected);
    assert_eq!(
        folder.run(&["--check", "a.rdf"], "").await.code,
        0
    );
    let xml = Syntax::RdfXml;
    let before = Graph::read_as(input, xml).await.fingerprint();
    let after = Graph::read_as(expected, xml).await.fingerprint();
    assert_eq!(before, after);
}

#[tokio::test]
async fn processing_instructions_are_refused() {
    let text = FORMATTED.replace("\n\n", "\n\n<!-- why --><?tool do?>\n");
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("a.rdf", &text).await;
    let refused = folder.run(&["a.rdf"], "").await;
    assert_eq!((refused.code, refused.output.as_str()), (4, ""));
    assert!(
        refused.errors.contains(
            "error: the document has 2 processing instructions, which would \
             be lost; --remove-comments formats it without them, and without \
             comments\n"
        ),
        "{}",
        refused.errors
    );
    assert_eq!(folder.read("a.rdf").await, text);
    let removed = folder.run(&["--remove-comments", "a.rdf"], "").await;
    assert_eq!(removed.code, 0);
    assert_eq!(folder.read("a.rdf").await, FORMATTED);
}

/// An element name always has a prefix, so XML needs some that Turtle does
/// not, and cannot use an empty one.
#[tokio::test]
async fn names_get_their_prefixes() {
    const DOCUMENT: &str = "<rdf:RDF \
         xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns=\"http://default.example/ns#\">\
         <Thing rdf:about=\"urn:a\"><p xmlns=\"http://b.example/\">1</p>\
         </Thing></rdf:RDF>";
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write(".namespaces", "b http://b.example/\n").await;
    folder.write("a.rdf", DOCUMENT).await;
    let ran = folder.run(&["a.rdf"], "").await;
    assert_eq!((ran.code, ran.output.as_str()), (0, ""));
    assert_eq!(
        ran.errors,
        "a.rdf: warning: no prefix is declared for \
         <http://default.example/ns#>; it gets 'default:'\n"
    );
    let text = folder.read("a.rdf").await;
    assert!(
        text.contains("xmlns:b=\"http://b.example/\""),
        "{text}"
    );
    assert!(
        text.contains("<default:Thing rdf:about=\"urn:a\">"),
        "{text}"
    );
}

#[tokio::test]
async fn what_xml_cannot_say_leaves_the_file() {
    let text = FORMATTED.replace("owl:disjointWith", "ex:1");
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("a.rdf", &text).await;
    // That is not XML to begin with.
    let failed = folder.run(&["a.rdf"], "").await;
    assert_eq!((failed.code, failed.output.as_str()), (3, ""));
    assert_eq!(folder.read("a.rdf").await, text);
}
