//! The address of a file, against which relative IRIs are resolved: from
//! `--base`, or from the file.

mod common;

use common::Folder;

/// One statement, with the relative IRIs `a` and `#c`.
struct Document {
    name:  &'static str,
    /// With a gap for a base.
    parts: (&'static str, &'static str),
    /// Where `a` is if there is no base.
    place: &'static str,
}

const TURTLE: Document = Document {
    name:  "in.ttl",
    parts: ("", "<a> <http://e.x/p> <#c> .\n"),
    place: "1:1",
};

const TRIG: Document = Document { name: "in.trig", ..TURTLE };

const RDF_XML: Document = Document {
    name:  "in.rdf",
    parts: (
        "<rdf:RDF ",
        r##"xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
    xmlns:e="http://e.x/">
<rdf:Description rdf:about="a"><e:p rdf:resource="#c"/></rdf:Description>
</rdf:RDF>
"##,
    ),
    place: "3:1",
};

impl Document {
    /// The document, with this base in it.
    fn with(&self, base: Option<&str>) -> String {
        let (before, after) = self.parts;
        let base = match base {
            Some(base) if self.name != RDF_XML.name => {
                format!("@base <{base}> . ")
            },
            Some(base) => format!("xml:base=\"{base}\" "),
            None => String::new(),
        };
        format!("{before}{base}{after}")
    }
}

/// The base in the file, `--base`, and the subject and object in the result.
type Case = (
    Option<&'static str>,
    Option<&'static str>,
    [&'static str; 2],
);

const CASES: [Case; 8] = [
    (None, Some("http://given.example/c/file"), [
        "http://given.example/c/a",
        "http://given.example/c/file#c",
    ]),
    (Some("http://own.example/d/file"), None, [
        "http://own.example/d/a",
        "http://own.example/d/file#c",
    ]),
    (
        Some("http://own.example/d/file"),
        Some("http://given.example/c/file"),
        ["http://own.example/d/a", "http://own.example/d/file#c"],
    ),
    (
        Some("sub/file"),
        Some("http://given.example/c/file"),
        [
            "http://given.example/c/sub/a",
            "http://given.example/c/sub/file#c",
        ],
    ),
    (None, Some("http://given.example/c/file#part"), [
        "http://given.example/c/a",
        "http://given.example/c/file#c",
    ]),
    // RFC 3986, section 5.2: the last segment of the base goes away, also if
    // it is `..`, and a reference without a path takes the path of the base as
    // it is.
    (None, Some("http://given.example/c/d/.."), [
        "http://given.example/c/d/a",
        "http://given.example/c/d/..#c",
    ]),
    (Some("http://own.example/c/d/.."), None, [
        "http://own.example/c/d/a",
        "http://own.example/c/d/..#c",
    ]),
    (Some("http://own.example/c/d/."), None, [
        "http://own.example/c/d/a",
        "http://own.example/c/d/.#c",
    ]),
];

/// The result has full IRIs and no base, so it stays the same without the
/// option.
#[tokio::test]
async fn relative_iris_become_full_ones() {
    let folder = Folder::new().await;
    for document in [TURTLE, TRIG, RDF_XML] {
        let name = document.name;
        for (own, given, [subject, object]) in CASES {
            folder.write(name, &document.with(own)).await;
            let mut arguments = vec![name];
            arguments.extend(given.iter().flat_map(|it| ["--base", it]));
            let convert = ["--to", "turtle", "--output", "-"];
            let as_turtle = [&arguments[..], &convert].concat();
            let ran = folder.run(&as_turtle, "").await;
            assert_eq!(ran.code, 0, "{name}: {}", ran.errors);
            let graph = full(&ran.output);
            assert!(
                graph.contains(&format!("<{subject}>")) &&
                    graph.contains(&format!("<{object}>")),
                "{name}, {own:?}, {given:?}: {}",
                ran.output
            );

            let ran = folder.run(&arguments, "").await;
            assert_eq!((ran.code, ran.output.as_str()), (0, ""));
            let ran = folder.run(&["--check", name], "").await;
            assert_eq!(
                (ran.code, ran.output.as_str()),
                (0, ""),
                "{name}: {}",
                ran.errors
            );
        }
    }
}

/// The dots of a full IRI are not ours to remove, with or without a base.
#[tokio::test]
async fn full_iris_stay_as_they_are() {
    let folder = Folder::new().await;
    let turtle = "<http://e.x/a> <http://e.x/p> <http://e.x/c/../d/..> .\n";
    let rdf_xml = r#"<rdf:RDF xmlns:e="http://e.x/"
    xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="http://e.x/a">
<e:p rdf:resource="http://e.x/c/../d/.."/></rdf:Description></rdf:RDF>
"#;
    for (name, text) in
        [("in.ttl", turtle), ("in.trig", turtle), ("in.rdf", rdf_xml)]
    {
        folder.write(name, text).await;
        for base in [&[][..], &["--base", "http://given.example/c/file"]] {
            let to_turtle = [name, "--to", "turtle", "--output", "-"];
            let ran = folder.run(&[&to_turtle, base].concat(), "").await;
            assert_eq!(ran.code, 0, "{name}: {}", ran.errors);
            assert!(
                ran.output.contains("<http://e.x/c/../d/..>"),
                "{name}: {}",
                ran.output
            );
        }
    }
}

/// A small document in Turtle with every prefix written out.
fn full(turtle: &str) -> String {
    let mut graph = turtle.to_owned();
    for line in turtle.lines() {
        let Some(line) = line.strip_prefix("PREFIX ") else {
            continue;
        };
        let (label, namespace) = line.split_once(": <").unwrap();
        let namespace = namespace.trim_end_matches('>');
        for name in ["a", "file\\#c"] {
            let full = name.replace('\\', "");
            graph = graph.replace(
                &format!("{label}:{name}"),
                &format!("<{namespace}{full}>"),
            );
        }
        graph =
            graph.replace(&format!("{label}:c"), &format!("<{namespace}c>"));
    }
    graph
}

#[tokio::test]
async fn without_an_address_the_message_says_how_to_give_it() {
    let folder = Folder::new().await;
    for document in [TURTLE, TRIG, RDF_XML] {
        let Document { name, place, .. } = document;
        for own in [None, Some("sub/")] {
            let text = document.with(own);
            folder.write(name, &text).await;
            let ran = folder.run(&[name], "").await;
            assert_eq!((ran.code, ran.output.as_str()), (3, ""));
            let end = " without a base; if you know the address of the file, \
                       add --base, as in --base https://example.com/file\n";
            assert!(ran.errors.contains("error: relative IRI <"));
            assert!(ran.errors.ends_with(end), "{}", ran.errors);
            if own.is_none() {
                let start = format!("{name}:{place}: error: relative IRI <a>");
                assert!(ran.errors.starts_with(&start), "{}", ran.errors);
            }
            assert_eq!(folder.read(name).await, text);
        }
    }
}

/// `graphfmt namespaces` reads many files, so it has no `--base`.
#[tokio::test]
async fn the_command_for_a_folder_says_to_add_a_base_to_the_file() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("in.ttl", &TURTLE.with(None)).await;
    folder.write("in.rdf", &RDF_XML.with(None)).await;
    let ran = folder.run(&["namespaces"], "").await;
    assert_eq!(ran.code, 3);
    for line in [
        "in.ttl:1:1: error: relative IRI <a> without a base; add the \
         address of the file as a base, such as BASE <https://example.com/file>\n",
        "in.rdf:3:1: error: relative IRI <a> without a base; add the \
         address of the file as a base, such as xml:base=\"https://example.com/file\" in the first \
         element\n",
    ] {
        assert!(ran.errors.contains(line), "{}", ran.errors);
    }
    assert!(!ran.errors.contains("--base"), "{}", ran.errors);
}

#[tokio::test]
async fn a_base_is_the_address_of_one_file() {
    let folder = Folder::new().await;
    let given = "https://example.com/file";
    for (arguments, message) in [
        (
            ["--base", given, "a.ttl", "b.ttl"],
            "--base is the address of one file; name one input",
        ),
        (
            ["--base", "file.ttl", "--check", "a.ttl"],
            "this is not an absolute IRI",
        ),
        (
            ["--base", given, "--fibo", "a.rdf"],
            "cannot be used with",
        ),
    ] {
        let ran = folder.run(&arguments, "").await;
        assert_eq!(ran.code, 2, "{arguments:?}");
        assert!(ran.errors.contains(message), "{}", ran.errors);
    }
}
