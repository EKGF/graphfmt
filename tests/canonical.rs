//! Canonical form 1 in Turtle, rule by rule.
//!
//! `fixtures/form1/out` holds the canonical form of the files in
//! `fixtures/form1/in`.

mod common;

use common::{
    random::Random,
    turtle::{Canonical, Graph},
};

struct Fixture {
    name:     &'static str,
    input:    &'static str,
    expected: &'static str,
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
        }),*]
    };
}

const FIXTURES: [Fixture; 10] = fixtures![
    "axioms", "design", "empty", "lists", "literals", "nodes", "order",
    "prefixes", "rdf12", "width",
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
