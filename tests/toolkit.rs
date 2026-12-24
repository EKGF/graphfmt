//! Compares the output with what rdf-toolkit 2.0 wrote for the same input.
//!
//! `fixtures/out` holds the output of rdf-toolkit 2.0 with the options
//! `--use-dtd-subset --inline-blank-nodes --infer-base-iri
//! --omit-xmlns-namespace` for the files in `fixtures/in`. The files in
//! `fixtures/refused` say something that rdf-toolkit changes or drops.

mod common;

use {
    common::{
        Formatter,
        fingerprint::Fingerprint,
        random::Random,
        shuffle::Shuffler,
    },
    graphfmt::{ExitCode, FormatError, SourceError},
    rdf_xml_codec::Error as ReadError,
};

struct Fixture {
    name:     &'static str,
    input:    &'static str,
    expected: &'static str,
}

macro_rules! fixtures {
    ($($name:literal),* $(,)?) => {
        [$(Fixture {
            name:     $name,
            input:    include_str!(concat!("fixtures/in/", $name, ".rdf")),
            expected: include_str!(concat!("fixtures/out/", $name, ".rdf")),
        }),*]
    };
}

const FIXTURES: [Fixture; 11] = fixtures![
    "base",
    "dupns",
    "empty",
    "escapes",
    "lists",
    "lits",
    "onts",
    "order",
    "otherrdf",
    "restrictions",
    "types",
];

#[tokio::test]
async fn the_output_is_that_of_rdf_toolkit() {
    let formatter = Formatter::new();
    for fixture in FIXTURES {
        let (output, _) = formatter.format(fixture.input).await.unwrap();
        assert_eq!(output, fixture.expected, "{}", fixture.name);
    }
}

#[tokio::test]
async fn formatted_documents_do_not_change() {
    let formatter = Formatter::new();
    for fixture in FIXTURES {
        let again = formatter.format(fixture.expected).await.unwrap();
        assert_eq!(
            again,
            (fixture.expected.to_owned(), 0),
            "{}",
            fixture.name
        );
    }
}

#[tokio::test]
async fn the_order_of_the_statements_makes_no_difference() {
    let formatter = Formatter::new();
    let mut random = Random::new(1);
    for fixture in FIXTURES {
        let shuffler = Shuffler::new(fixture.expected).await;
        for _ in 0..20 {
            let document = shuffler.document(&mut random);
            let (output, _) = formatter.format(&document).await.unwrap();
            assert_eq!(
                output, fixture.expected,
                "{}\n{document}",
                fixture.name
            );
        }
    }
}

/// Only the reported changes of literals make the graph another one.
#[tokio::test]
async fn the_graph_is_kept() {
    let formatter = Formatter::new();
    for fixture in FIXTURES {
        let (output, changes) = formatter.format(fixture.input).await.unwrap();
        let before = Fingerprint::of(fixture.input).await;
        let after = Fingerprint::of(&output).await;
        // The reader of the test keeps unused namespaces in XML literals.
        if fixture.name != "escapes" {
            assert_eq!(before == after, changes == 0, "{}", fixture.name);
        }
    }
}

#[tokio::test]
async fn what_the_layout_cannot_say_is_refused() {
    let formatter = Formatter::new();
    for (input, expected) in [
        (
            include_str!("fixtures/refused/defaultns.rdf"),
            "cannot write the property <http://e.x/o#hasX>: only the default \
             namespace covers the IRI, and it is not written",
        ),
        (
            include_str!("fixtures/refused/unbound.rdf"),
            "cannot write the property <http://unbound.example/ns/p>: only \
             the default namespace covers the IRI, and it is not written",
        ),
        (
            include_str!("fixtures/refused/names.rdf"),
            "cannot write the subject <http://e.x/foo-bar>: the abbreviation \
             would stand for <http://e.x/foo-foo-bar>",
        ),
        (
            include_str!("fixtures/refused/shapes.rdf"),
            "cannot write the type rdf:Description of <http://e.x/A>",
        ),
        // The lists of SWRL rules, which rdf-toolkit writes without the types.
        (
            include_str!("fixtures/refused/cells.rdf"),
            "cannot write the collection under \
             <http://www.w3.org/2003/11/swrl#body> of <http://e.x/rule>: a \
             cell of the collection has an rdf:type",
        ),
    ] {
        let error = formatter.format(input).await.unwrap_err();
        assert_eq!(error.to_string(), expected);
        assert_eq!(error.exit_code(), ExitCode::Form);
    }
}

fn document(body: &str) -> String {
    format!(
        "<rdf:RDF \
         xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns:rdfs=\"http://www.w3.org/2000/01/rdf-schema#\" \
         xmlns:x=\"http://e.x/o#\">{body}</rdf:RDF>"
    )
}

/// rdf-toolkit leaves these three out, or ends without a document.
#[tokio::test]
async fn blank_nodes_that_cannot_be_nested_are_refused() {
    let formatter = Formatter::new();
    let shared = document(
        "<rdf:Description rdf:about=\"http://e.x/o#a\">\
         <x:p rdf:nodeID=\"b\"/></rdf:Description>\
         <rdf:Description rdf:about=\"http://e.x/o#c\">\
         <x:q rdf:nodeID=\"b\"/></rdf:Description>",
    );
    let error = formatter.format(&shared).await.unwrap_err().to_string();
    for part in [
        "2 statements refer to it",
        "<http://e.x/o#a> <http://e.x/o#p>",
        "<http://e.x/o#c> <http://e.x/o#q>",
    ] {
        assert!(error.contains(part), "{error}");
    }
    let cycle = document(
        "<rdf:Description rdf:nodeID=\"a\"><x:p \
         rdf:nodeID=\"b\"/></rdf:Description><rdf:Description \
         rdf:nodeID=\"b\"><x:q rdf:nodeID=\"a\"/></rdf:Description>",
    );
    let error = formatter.format(&cycle).await.unwrap_err();
    assert!(error.to_string().contains("cycle"), "{error}");
    assert_eq!(error.exit_code(), ExitCode::Form);
}

#[tokio::test]
async fn relative_iris_without_a_base_are_refused() {
    let text = document(
        "<rdf:Description \
         rdf:about=\"#a\"><rdfs:label>a</rdfs:label></rdf:Description>",
    );
    let error = Formatter::new().format(&text).await.unwrap_err();
    assert!(
        matches!(
                   &error,
                   FormatError::Read {
        error: SourceError::RdfXml(ReadError::RelativeIri { reference }),
        position: Some(_),
        }
                       if &**reference == "#a"
               ),
        "{error:?}"
    );
    assert_eq!(error.exit_code(), ExitCode::Parse);
}

#[tokio::test]
async fn the_three_changes_of_literals_are_counted() {
    let text = document(
        "<rdf:Description rdf:about=\"http://e.x/o#a\"><rdfs:label>  a \
         </rdfs:label><rdfs:label>b&#13;\nc&#13;d</rdfs:label><rdfs:label \
         xml:lang=\"en-us\">e</rdfs:label><rdfs:label \
         xml:lang=\"zh-hant\">f</rdfs:label><rdfs:label>g</rdfs:label></rdf:\
         Description>",
    );
    let (output, changes) = Formatter::new().format(&text).await.unwrap();
    assert_eq!(changes, 3);
    for line in [
        "<rdfs:label>a</rdfs:label>",
        "<rdfs:label>b\nc\nd</rdfs:label>",
        "<rdfs:label xml:lang=\"en-US\">e</rdfs:label>",
        "<rdfs:label xml:lang=\"zh-hant\">f</rdfs:label>",
    ] {
        assert!(output.contains(line), "{output}");
    }
}
