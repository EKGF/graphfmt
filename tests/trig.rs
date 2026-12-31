//! Named graphs: their layout, notes and conversions.

mod common;

use {
    common::{
        Folder,
        generate::Generated,
        random::Random,
        remarks::dataset,
        turtle::{Canonical, Graph},
    },
    graphfmt::{ExitCode, Syntax},
};

const INPUT: &str = include_str!("fixtures/form1/in/graphs.trig");
const FORMATTED: &str = include_str!("fixtures/form1/out/graphs.trig");

#[tokio::test]
async fn every_rule_has_its_layout() {
    let formatter = Canonical::new();
    let (output, notes) = formatter.with_notes(INPUT, Syntax::TriG).await;
    assert_eq!(output, FORMATTED);
    let notes: Vec<_> = notes
        .iter()
        .map(|note| (note.graph(), note.subject(), note.text()))
        .collect();
    assert_eq!(notes, [
        (
            Some("http://example.org/week-52"),
            "http://example.org/order-1",
            "Paid in cash."
        ),
        (
            None,
            "http://example.org/shop",
            "Pat comes often."
        ),
    ]);
    let (again, notes) = formatter.with_notes(&output, Syntax::TriG).await;
    assert_eq!((again, notes), (output, vec![]));
}

#[tokio::test]
async fn one_dataset_has_one_document() {
    let formatter = Canonical::new();
    for seed in 0..400 {
        let (source, count) = dataset(&mut Random::new(seed));
        let before = Graph::of_dataset(&source).await;
        let (output, notes) = formatter.with_notes(&source, Syntax::TriG).await;
        for number in 1..=count {
            let mark = format!("z{number}z");
            assert!(
                output.contains(&mark),
                "{seed}: {source}\n{output}"
            );
        }
        let before = before.with_notes(&notes).await;
        let after = Graph::of_dataset(&output).await;
        assert_eq!(
            after.len(),
            before.len(),
            "{seed}: {source}\n{output}"
        );
        assert_eq!(
            after.fingerprint(),
            before.fingerprint(),
            "{seed}: {source}\n{output}"
        );
        let (again, more) = formatter.with_notes(&output, Syntax::TriG).await;
        assert_eq!(more, [], "{seed}: {source}\n{output}");
        assert_eq!(again, output, "{seed}: {source}");
    }
}

/// Without named graphs the text is the same as in Turtle, from any format.
#[tokio::test]
async fn a_dataset_without_named_graphs_is_turtle() {
    let formatter = Canonical::new();
    for seed in 0..100 {
        let source = Generated::graph(&mut Random::new(seed)).document();
        let turtle = formatter.format(&source).await.unwrap();
        let xml = Syntax::RdfXml;
        let made = formatter.convert(&source, Syntax::Turtle, xml).await;
        let in_xml = made.unwrap();
        let from_xml = formatter
            .convert(&in_xml, xml, Syntax::Turtle)
            .await
            .unwrap();
        for (text, from, expected) in [
            (&source, Syntax::Turtle, &turtle),
            (&source, Syntax::TriG, &turtle),
            (&in_xml, xml, &from_xml),
        ] {
            let trig = formatter.convert(text, from, Syntax::TriG).await;
            assert_eq!(
                &trig.unwrap(),
                expected,
                "seed {seed} from {from}"
            );
        }
        let trig = Syntax::TriG;
        let back = formatter.convert(&turtle, trig, Syntax::Turtle).await;
        assert_eq!(back.unwrap(), turtle, "seed {seed}");
        let back = formatter.convert(&turtle, trig, xml).await;
        assert_eq!(back.unwrap(), in_xml, "seed {seed}");
    }
}

/// The note about an ontology is in the graph of that ontology.
#[tokio::test]
async fn a_remark_at_the_top_is_about_the_only_ontology() {
    let formatter = Canonical::new();
    let owl = "http://www.w3.org/2002/07/owl#";
    let one = format!("GRAPH <urn:g> {{ <urn:o> a <{owl}Ontology> }}\n");
    let both = one.replace("urn:g", "urn:h");
    for (text, graph) in [
        (
            format!("# This is our shop.\n\n{one}"),
            Some("urn:g"),
        ),
        (
            format!("# This is our shop.\n\n{one}{both}"),
            None,
        ),
    ] {
        let (output, notes) = formatter.with_notes(&text, Syntax::TriG).await;
        let graphs: Vec<_> = notes.iter().map(|note| note.graph()).collect();
        assert_eq!(
            graphs,
            graph.into_iter().map(Some).collect::<Vec<_>>()
        );
        assert_eq!(
            output.starts_with("# This is our shop."),
            graph.is_none()
        );
    }
}

#[tokio::test]
async fn a_named_graph_is_never_dropped() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("shop.trig", INPUT).await;
    folder.write("empty.trig", "GRAPH <urn:g> { }").await;
    folder
        .write("plain.trig", "<urn:a> <urn:b> <urn:c> .")
        .await;
    let check = folder.run(&["--check", "shop.trig"], "").await;
    assert_eq!(
        (check.code, check.output.as_str()),
        (1, "shop.trig\n")
    );
    let form = ExitCode::Form as i32;
    for (source, output, graph) in [
        (
            "shop.trig",
            "shop.ttl",
            "http://example.org/week-52",
        ),
        (
            "shop.trig",
            "shop.rdf",
            "http://example.org/week-52",
        ),
        ("empty.trig", "empty.ttl", "urn:g"),
    ] {
        let ran = folder.run(&[source, "-o", output], "").await;
        assert_eq!(ran.code, form, "{}", ran.errors);
        let expected = format!("has the graph <{graph}>");
        assert!(ran.errors.contains(&expected), "{}", ran.errors);
        assert!(!folder.names().await.contains(&output.to_owned()));
    }
    let ran = folder.run(&["plain.trig", "-o", "plain.ttl"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    let expected = "<urn:a>\n    <urn:b> <urn:c> ;\n.\n";
    assert_eq!(folder.read("plain.ttl").await, expected);
    let ran = folder.run(&["shop.trig"], "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    assert_eq!(folder.read("shop.trig").await, FORMATTED);
    let to = ["--syntax", "trig", "--check"];
    assert_eq!(folder.run(&to, FORMATTED).await.code, 0);
}

/// A message calls a graph what the document calls it.
#[tokio::test]
async fn a_message_has_the_name_that_the_document_has() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (text, output, expected) in [
        (
            "\n[] { <urn:a> <urn:b> 1 }",
            "a.ttl",
            "a.trig:2:4: error: the document has a named graph without a name \
             of its own, and Turtle has no named graphs\n",
        ),
        (
            "_:x { <urn:a> <urn:b> 1 }",
            "a.ttl",
            "a.trig: error: the document has the graph _:x, and Turtle has no \
             named graphs\n",
        ),
        // The reader itself calls the first `[]` so.
        (
            "_:_-0 { <urn:a> <urn:b> 1 }",
            "a.ttl",
            "a.trig: error: the document has the graph _:_-0, and Turtle has \
             no named graphs\n",
        ),
        (
            "_:_-0 { }",
            "a.nq",
            "a.trig: error: the graph _:_-0 has no statements, and N-Quads \
             cannot say that a graph is empty\n",
        ),
        (
            "[] { }",
            "a.nq",
            "a.trig: error: a named graph without a name of its own has no \
             statements, and N-Quads cannot say that a graph is empty\n",
        ),
        (
            "_:x { }",
            "a.nq",
            "a.trig: error: the graph _:x has no statements, and N-Quads \
             cannot say that a graph is empty\n",
        ),
        (
            "[] { }",
            "a.jsonld",
            "a.trig: error: a named graph without a name of its own has no \
             statements, and JSON-LD cannot say that a graph is empty\n",
        ),
        (
            "_:x { }",
            "a.jsonld",
            "a.trig: error: the graph _:x has no statements, and JSON-LD \
             cannot say that a graph is empty\n",
        ),
    ] {
        folder.write("a.trig", text).await;
        let ran = folder.run(&["a.trig", "-o", output], "").await;
        assert_eq!(ran.code, ExitCode::Form as i32, "{text}");
        assert_eq!(ran.errors, expected, "{text}");
    }
}

/// The readers of other formats call a node without a name `_:_-0`, but in
/// N-Quads that is a name like any other.
#[tokio::test]
async fn a_message_has_the_label_that_n_quads_has() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for label in ["_:x", "_:_-0", "_:_-d_-0"] {
        let text = format!("<urn:a> <urn:b> <urn:c> {label} .\n");
        folder.write("a.nq", &text).await;
        let ran = folder.run(&["a.nq", "-o", "a.ttl"], "").await;
        assert_eq!(ran.code, ExitCode::Form as i32, "{ran:?}");
        let expected = format!("the document has the graph {label}, and");
        assert!(ran.errors.contains(&expected), "{ran:?}");
    }
}

/// The names of graphs count for `.namespaces`, as links do.
#[tokio::test]
async fn graph_names_take_the_prefixes_of_the_project() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder
        .write(".namespaces", "arch http://archive.example/\n")
        .await;
    let text = "<http://archive.example/a> { <urn:a> <urn:b> 1 }\n\
                <http://other.example/b> { <urn:a> <urn:b> 2 }\n";
    folder.write("a.trig", text).await;
    let ran = folder.run(&["a.trig"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    let expected = "PREFIX arch: <http://archive.example/>\n\n\
                    GRAPH arch:a {\n    <urn:a>\n        <urn:b> 1 ;\n    .\n}\n\n\
                    GRAPH <http://other.example/b> {\n    <urn:a>\n        \
                    <urn:b> 2 ;\n    .\n}\n";
    assert_eq!(folder.read("a.trig").await, expected);
    let ran = folder.run(&["namespaces", "--check"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
}

/// The name of a graph is an IRI like the others.
#[tokio::test]
async fn relative_graph_names_become_full_ones() {
    let folder = Folder::new().await;
    folder
        .write("a.trig", "GRAPH <g> { <a> <urn:b> 1 }\n")
        .await;
    let base = ["--base", "https://example.com/c/file", "a.trig"];
    let ran = folder.run(&base, "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    let written = folder.read("a.trig").await;
    for part in ["<https://example.com/c/>", ":g {", ":a\n"] {
        assert!(written.contains(part), "{written}");
    }
    assert_eq!(
        folder.run(&["--check", "a.trig"], "").await.code,
        0
    );
}
