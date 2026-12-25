//! The comments that the OWL API generates are left out, and no others.

mod common;

use {
    common::{
        Folder,
        turtle::{Canonical, Graph},
    },
    graphfmt::Syntax,
};

const TURTLE: [&str; 2] = [
    include_str!("fixtures/form1/in/owl_api.ttl"),
    include_str!("fixtures/form1/out/owl_api.ttl"),
];
const RDF_XML: [&str; 2] = [
    include_str!("fixtures/form1/in/owl_api.rdf"),
    include_str!("fixtures/form1/out/owl_api.rdf"),
];

#[tokio::test]
async fn only_their_exact_shapes_are_left_out() {
    let formatter = Canonical::new();
    for (syntax, [input, expected]) in
        [(Syntax::Turtle, TURTLE), (Syntax::RdfXml, RDF_XML)]
    {
        let (output, notes) = formatter.with_notes(input, syntax).await;
        assert_eq!(output, expected, "{syntax}\n{output}");
        assert_eq!(notes.len(), 1, "{notes:?}");
        let before =
            Graph::read_as(input, syntax).await.with_notes(&notes).await;
        let after = Graph::read_as(&output, syntax).await;
        assert_eq!(before.fingerprint(), after.fingerprint());
        let (again, notes) = formatter.with_notes(expected, syntax).await;
        assert_eq!(again, expected, "{syntax}");
        assert_eq!(notes, []);
    }
}

#[tokio::test]
async fn the_command_counts_them_once_for_a_file() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("shop.owl", RDF_XML[0]).await;
    let ran = folder.run(&["shop.owl"], "").await;
    let reported = "shop.owl:7: note: 9 comments are left out: the OWL API \
                    generated them\n";
    assert_eq!(ran.code, 0, "{}", ran.errors);
    assert!(ran.errors.starts_with(reported), "{}", ran.errors);
    let ran = folder.run(&["--check", "shop.owl"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));

    folder.write("shop.owl", RDF_XML[0]).await;
    let ran = folder.run(&["--keep-comments", "shop.owl"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    let kept = folder.read("shop.owl").await;
    let count = |text: &str| text.matches("<!--").count();
    assert_eq!(count(&kept), count(RDF_XML[0]));
}

/// The first line of a banner waits for the others.
#[tokio::test]
async fn half_a_banner_stays_at_the_top() {
    let formatter = Canonical::new();
    let rule = "#".repeat(65);
    let text = "PREFIX a: <http://a.example/>\n\na:b\n    a:c 1 ;\n.\n";
    for half in ["", "#    Rules\n"] {
        let source = format!("{rule}\n{half}{text}");
        let (output, _) = formatter.with_notes(&source, Syntax::Turtle).await;
        assert_eq!(output, source);
    }
}
