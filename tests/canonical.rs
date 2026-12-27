//! Canonical form 1, rule by rule.
//!
//! `fixtures/form1/out` holds the canonical form of the files in
//! `fixtures/form1/in`, in Turtle and in RDF/XML.

mod common;

use {
    common::{
        random::Random,
        turtle::{Canonical, Graph},
    },
    graphfmt::{ExitCode, Syntax},
};

struct Fixture {
    name:     &'static str,
    input:    &'static str,
    expected: &'static str,
    /// The same in RDF/XML.
    xml:      &'static str,
}

macro_rules! fixtures {
    ($($name:literal),* $(,)?) => {
        [$(Fixture {
            name: $name,
            input: include_str!(
                concat!("fixtures/form1/in/", $name, ".ttl")
            ),
            expected: include_str!(
                concat!("fixtures/form1/out/", $name, ".ttl")
            ),
            xml: include_str!(
                concat!("fixtures/form1/out/", $name, ".rdf")
            ),
        }),*]
    };
}

const FIXTURES: [Fixture; 10] = fixtures![
    "axioms",
    "design",
    "empty",
    "invisible",
    "lists",
    "nodes",
    "order",
    "prefixes",
    "rdf12",
    "width",
];

#[tokio::test]
async fn every_rule_has_its_layout() {
    let formatter = Canonical::new();
    for fixture in FIXTURES {
        let output = formatter.format(fixture.input).await.unwrap();
        assert_eq!(output, fixture.expected, "{}", fixture.name);
    }
}

#[tokio::test]
async fn formatted_documents_do_not_change() {
    let formatter = Canonical::new();
    for fixture in FIXTURES {
        let again = formatter.format(fixture.expected).await.unwrap();
        assert_eq!(again, fixture.expected, "{}", fixture.name);
    }
}

#[tokio::test]
async fn the_graph_stays_the_same() {
    for fixture in FIXTURES {
        let before = Graph::read(fixture.input).await.fingerprint();
        let after = Graph::read(fixture.expected).await.fingerprint();
        assert_eq!(before, after, "{}", fixture.name);
    }
}

#[tokio::test]
async fn the_order_of_the_statements_makes_no_difference() {
    let formatter = Canonical::new();
    let mut random = Random::new(1);
    for fixture in FIXTURES {
        let graph = Graph::read(fixture.input).await;
        let head: String = fixture
            .input
            .lines()
            .filter(|line| line.starts_with("@prefix"))
            .flat_map(|line| [line, "\n"])
            .collect();
        for _ in 0..20 {
            let document = graph.shuffled(&head, &mut random);
            let output = formatter.format(&document).await.unwrap();
            assert_eq!(output, fixture.expected, "{}", fixture.name);
        }
    }
}

const LITERALS: &str = include_str!("fixtures/form1/in/literals.ttl");

/// XML has no way to write some characters, so this is about Turtle alone.
#[tokio::test]
async fn literals_do_not_change() {
    let formatter = Canonical::new();
    let expected = include_str!("fixtures/form1/out/literals.ttl");
    let output = formatter.format(LITERALS).await.unwrap();
    assert_eq!(output, expected);
    assert_eq!(formatter.format(&output).await.unwrap(), output);
    let before = Graph::read(LITERALS).await.fingerprint();
    assert_eq!(Graph::read(&output).await.fingerprint(), before);
    let error = formatter
        .convert(LITERALS, Syntax::Turtle, Syntax::RdfXml)
        .await
        .unwrap_err();
    assert_eq!(error.exit_code(), ExitCode::Form);
    assert!(error.to_string().contains("U+0001"), "{error}");
}

#[tokio::test]
async fn rdf_xml_has_the_same_graph_in_the_same_order() {
    let formatter = Canonical::new();
    for fixture in FIXTURES {
        let (turtle, xml) = (Syntax::Turtle, Syntax::RdfXml);
        let output = formatter.convert(fixture.input, turtle, xml).await;
        assert_eq!(output.unwrap(), fixture.xml, "{}", fixture.name);
        let again = formatter.convert(fixture.xml, xml, xml).await;
        assert_eq!(again.unwrap(), fixture.xml, "{}", fixture.name);
        let before = Graph::read(fixture.input).await.fingerprint();
        let after = Graph::read_as(fixture.xml, xml).await.fingerprint();
        assert_eq!(before, after, "{}", fixture.name);
    }
}
