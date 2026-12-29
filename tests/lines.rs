//! N-Triples and N-Quads: one statement on each line.

mod common;

use {
    common::{
        Folder,
        generate::Generated,
        random::Random,
        remarks::dataset,
        turtle::{Canonical, Graph},
    },
    graphfmt::{ExitCode, FormatError, Syntax},
};

const INPUT: &str = include_str!("fixtures/form1/in/orders.nq");
const FORMATTED: &str = include_str!("fixtures/form1/out/orders.nq");

#[tokio::test]
async fn every_rule_has_its_layout() {
    let formatter = Canonical::new();
    let (output, notes) = formatter.with_notes(INPUT, Syntax::NQuads).await;
    assert_eq!(output, FORMATTED);
    // Every comment stays a comment.
    assert_eq!(notes, []);
    let (again, _) = formatter.with_notes(&output, Syntax::NQuads).await;
    assert_eq!(again, output);
}

/// The lines are those of the canonical form that the W3C specifies, in the
/// order of their code points.
#[tokio::test]
async fn only_the_dataset_decides() {
    let formatter = Canonical::new();
    for seed in 0..300 {
        let random = &mut Random::new(seed);
        let graph = Generated::graph(random);
        let source = graph.plain();
        let output = formatter
            .convert(&source, Syntax::NTriples, Syntax::NTriples)
            .await
            .unwrap();
        let mut lines: Vec<_> = output.lines().collect();
        lines.sort_unstable();
        lines.dedup();
        assert_eq!(
            lines,
            output.lines().collect::<Vec<_>>(),
            "{seed}"
        );
        let before = Graph::read(&source).await;
        let after = Graph::read(&output).await;
        assert_eq!(
            after.fingerprint(),
            before.fingerprint(),
            "{seed}: {source}\n{output}"
        );
        let shuffled = before.shuffled("", random);
        for (text, from) in [
            (&output, Syntax::NTriples),
            (&shuffled, Syntax::NTriples),
            (&shuffled, Syntax::Turtle),
            (&shuffled, Syntax::TriG),
            (&shuffled, Syntax::NQuads),
        ] {
            for to in [Syntax::NTriples, Syntax::NQuads] {
                let again = formatter.convert(text, from, to).await;
                assert_eq!(again.unwrap(), output, "{seed}: {from} to {to}");
            }
        }
    }
}

#[tokio::test]
async fn a_dataset_becomes_lines_and_back() {
    let formatter = Canonical::new();
    let (trig, quads) = (Syntax::TriG, Syntax::NQuads);
    let mut empty = 0;
    for seed in 0..400 {
        let (source, count) = dataset(&mut Random::new(seed));
        let source = source.replace("@EN", "@en").replace("@nl-BE", "@nl-be");
        let made = formatter.convert_with_notes(&source, (trig, quads)).await;
        let (output, notes, lost) = match made {
            Ok(made) => made,
            Err(FormatError::EmptyGraph { .. }) => {
                empty += 1;
                continue;
            },
            Err(error) => panic!("{error}"),
        };
        assert_eq!(lost.count(), 0);
        let before = Graph::of_dataset(&source).await.with_notes(&notes).await;
        let (again, more) = formatter.with_notes(&output, quads).await;
        assert_eq!(
            (&again, more),
            (&output, vec![]),
            "{seed}: {source}"
        );
        let back = formatter.convert(&output, quads, trig).await.unwrap();
        for (text, syntax) in [(&output, quads), (&back, trig)] {
            for number in 1..=count {
                let mark = format!("z{number}z");
                assert!(text.contains(&mark), "{seed}: {source}\n{text}");
            }
            let after = Graph::read_as(text, syntax).await;
            assert_eq!(
                after.fingerprint(),
                before.fingerprint(),
                "{seed}: {source}\n{text}"
            );
        }
    }
    assert!((20..300).contains(&empty), "{empty}");
}

/// A conversion gives the bytes that formatting the same graph in that format
/// gives, whatever the format was before.
#[tokio::test]
async fn every_format_becomes_every_other() {
    const NAMESPACES: &str = "\
        a http://a.example/\n\
        b http://a.example/b#\n\
        c http://c.example/x/\n\
        other http://other.example/NoPrefix/\n\
        undeclared http://undeclared.example/ns#\n\
        x urn:x:\n\
        its http://www.w3.org/2005/11/its\n";
    let formats = ["nt", "nq", "ttl", "trig", "rdf", "jsonld"];
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write(".namespaces", NAMESPACES).await;
    let mut checked = 0;
    let mut without_json = 0;
    for seed in 0..12 {
        let graph = Generated::graph(&mut Random::new(seed));
        folder.write("source.nt", &graph.plain()).await;
        let mut written = Vec::new();
        // JSON-LD has no triple terms.
        let has_terms = graph.plain().contains("<<(");
        without_json += u64::from(has_terms);
        for to in formats.iter().filter(|it| !has_terms || **it != "jsonld") {
            let name = format!("first.{to}");
            let ran = folder.run(&["source.nt", "-o", &name], "").await;
            assert_eq!((ran.code, ran.errors.as_str()), (0, ""), "{seed}");
            written.push((name.clone(), folder.read(&name).await, to));
        }
        for (name, text, _) in &written {
            assert_eq!(folder.run(&["--check", name], "").await.code, 0);
            for (_, expected, to) in &written {
                let output = format!("second.{to}");
                let ran = folder.run(&[name, "-o", &output], "").await;
                assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
                assert_eq!(
                    &folder.read(&output).await,
                    expected,
                    "{seed}: {name} to {to}\n{text}"
                );
                checked += 1;
            }
        }
    }
    assert!((1..12).contains(&without_json), "{without_json}");
    assert_eq!(checked, 12 * 36 - without_json * 11);
}

#[tokio::test]
async fn what_does_not_fit_is_refused() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let quad = "<urn:a> <urn:b> <urn:c> <urn:g> .\n";
    folder.write("a.nq", quad).await;
    folder.write("empty.trig", "<urn:g> { } <urn:h> { }").await;
    folder.write("quad.nt", quad).await;
    let form = ExitCode::Form as i32;
    for (source, output, code, error) in [
        ("a.nq", "a.nt", form, "has the graph <urn:g>"),
        ("a.nq", "a.ttl", form, "has the graph <urn:g>"),
        ("a.nq", "a.rdf", form, "has the graph <urn:g>"),
        (
            "empty.trig",
            "empty.nq",
            form,
            "<urn:g> has no statements",
        ),
        (
            "quad.nt",
            "quad.nq",
            ExitCode::Parse as i32,
            "quad.nt:1:",
        ),
    ] {
        let ran = folder.run(&[source, "-o", output], "").await;
        assert_eq!(ran.code, code, "{}", ran.errors);
        assert!(ran.errors.contains(error), "{}", ran.errors);
        assert!(!folder.names().await.contains(&output.to_owned()));
    }
    let ran = folder.run(&["--check", "a.nq"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    let to = ["--syntax", "n-quads", "--to", "trig"];
    let ran = folder.run(&to, quad).await;
    let expected =
        "GRAPH <urn:g> {\n    <urn:a>\n        <urn:b> <urn:c> ;\n    .\n}\n";
    assert_eq!((ran.code, ran.output.as_str()), (0, expected));
    let ran = folder.run(&["--fibo", "a.nq"], "").await;
    assert_ne!(ran.code, 0);
}

/// The lines have no prefixes, so those of the project and generated ones go
/// into the new document.
#[tokio::test]
async fn prefixes_come_from_the_project() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder
        .write(".namespaces", "shop http://shop.example/\n")
        .await;
    let text = "<http://shop.example/a> <http://other.example/p> \
                <http://shop.example/b> .\n";
    folder.write("a.nt", text).await;
    let ran = folder.run(&["a.nt", "-o", "a.ttl"], "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    assert!(
        ran.errors.contains("it gets 'other:'"),
        "{}",
        ran.errors
    );
    let expected = "PREFIX shop: <http://shop.example/>\n\
                    PREFIX other: <http://other.example/>\n\n\
                    shop:a\n    other:p shop:b ;\n.\n";
    assert_eq!(
        folder.read("a.ttl").await,
        expected,
        "{}",
        ran.errors
    );
    // The survey counts the namespaces of these files too.
    let ran = folder.run(&["namespaces", "--check"], "").await;
    assert_eq!(ran.code, 1);
    assert!(
        ran.errors.contains("add 'other:'"),
        "{}",
        ran.errors
    );
}

/// Comments have a line to go to, wherever they were.
#[tokio::test]
async fn comments_find_their_line() {
    let turtle = "\
        PREFIX : <urn:x:> # on a prefix\n# a shop\n:b # below the name\n  # on \
                  the property\n  :q 1 , # one\n    2 ; # two\n  :p 3 .\n  # \
                  below the last\n# nobody\n:c :p 4 .\n";
    let expected = "\
        # a shop\n\
        # below the name\n\
        <urn:x:b> <urn:x:p> \"3\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n\
        # on the property\n\
        <urn:x:b> <urn:x:q> \"1\"^^<http://www.w3.org/2001/XMLSchema#integer> . # one\n\
        <urn:x:b> <urn:x:q> \"2\"^^<http://www.w3.org/2001/XMLSchema#integer> . # two\n\
        # below the last\n\
        # nobody\n\
        <urn:x:c> <urn:x:p> \"4\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n\
        # on a prefix\n";
    let formatter = Canonical::new();
    let (from, to) = (Syntax::Turtle, Syntax::NTriples);
    let output = formatter.convert(turtle, from, to).await.unwrap();
    assert_eq!(output, expected);
    let xml =
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns:x=\"urn:x:\">\n<rdf:Description \
         rdf:about=\"urn:x:a\">\n<x:p>1</x:p> <!-- two\nlines \
         -->\n</rdf:Description></rdf:RDF>";
    let from = Syntax::RdfXml;
    let output = formatter.convert(xml, from, to).await.unwrap();
    assert_eq!(
        output,
        "# two\n# lines\n<urn:x:a> <urn:x:p> \"1\" .\n"
    );
}

/// These formats have no relative IRIs, so an address would do nothing.
#[tokio::test]
async fn an_address_is_refused() {
    let folder = Folder::new().await;
    let text = "<urn:a> <urn:b> <urn:c> .\n";
    for (name, format) in [("a.nt", "N-Triples"), ("a.nq", "N-Quads")] {
        folder.write(name, text).await;
        let base = ["--base", "https://example.com/file"];
        for more in [&[name][..], &[name, "-o", "new.ttl"]] {
            let ran = folder.run(&[&base[..], more].concat(), "").await;
            assert_eq!(ran.code, ExitCode::Usage as i32);
            let message = format!(
                "{name}: error: {format} files take no address, because \
                 graphfmt leaves the IRIs in them as they are\n"
            );
            assert_eq!(ran.errors, message);
        }
        assert_eq!(folder.read(name).await, text);
    }
}
