//! What the command cannot show: the check of the result.

use {
    super::{codec::OwlJsonSyntax, shape::Shape},
    crate::{
        FormatBudget,
        formats::ontology::{Digest, Intake, OntologySyntax},
    },
    owl_canonical_form::OrderingLimits,
};

async fn summary(document: &str) -> (blake3::Hash, Shape) {
    let budget = FormatBudget::default();
    let reader =
        OwlJsonSyntax::reader(document.as_bytes(), &budget, None, true, ());
    let mut intake = Intake::new(reader, &budget);
    let mut digest = Digest::new(OrderingLimits::default(), false);
    while let Some(entry) = intake.next().await.unwrap() {
        digest
            .add(&entry.item, entry.comments.as_event_comments())
            .unwrap();
    }
    let shape = OwlJsonSyntax::shape(intake.reader());
    (digest.finish(), shape)
}

/// The check before a document is written finds every loss.
#[tokio::test]
async fn the_check_finds_every_difference() {
    let document = r#"{"owlJson": "1",
        "prefixes": {"e": "urn:e:"},
        "ontology": "<urn:o>",
        "imports": [["<urn:i>", "a.owj", "b.owj"], "<urn:j>"],
        "annotations": [{"Annotation": ["rdfs:label", {"Literal": ["o"]}]}],
        "axioms": [
            {"DisjointClasses": ["<urn:A>", "<urn:B>"]},
            {"SubObjectPropertyOf": [
                {"ObjectPropertyChain": ["<urn:p>", "<urn:q>"]}, "<urn:r>"]}
        ]}"#;
    let expected = summary(document).await;
    for (from, to) in [
        (
            r#""<urn:A>", "<urn:B>""#,
            r#""<urn:B>", "<urn:A>""#,
        ),
        ("<urn:A>", "\\u003Curn:A>"),
        ("\n", " "),
    ] {
        let other = document.replacen(from, to, 1);
        assert_ne!(other, document);
        assert!(summary(&other).await == expected, "{other}");
    }
    for (from, to) in [
        ("\"e\"", "\"f\""),
        (
            "\"<urn:o>\"",
            "\"<urn:o>\", \"version\": \"<urn:v>\"",
        ),
        (", \"<urn:j>\"", ""),
        ("\"o\"", "\"p\""),
        ("urn:B", "urn:C"),
        (
            r#""<urn:p>", "<urn:q>""#,
            r#""<urn:q>", "<urn:p>""#,
        ),
        // These are no parts of the ontology.
        (r#", "a.owj", "b.owj""#, r#", "b.owj", "a.owj""#),
        (r#", "b.owj""#, ""),
    ] {
        let other = document.replacen(from, to, 1);
        assert_ne!(other, document);
        assert!(summary(&other).await != expected, "{other}");
    }
    let lines = "{\"owlJson\":\"1\"}\n";
    let pretty = "{\"owlJson\":\"1\",\"axioms\":[]}\n";
    let (lines, pretty) = (summary(lines).await, summary(pretty).await);
    assert!(lines.0 == pretty.0 && lines.1 != pretty.1);
}
