//! What the command cannot show: the check of the result.

use {
    super::codec::OwlXmlSyntax,
    crate::{
        FormatBudget,
        formats::ontology::{Digest, Intake, OntologySyntax},
    },
    owl_canonical_form::OrderingLimits,
};

async fn digest(document: &str) -> blake3::Hash {
    let budget = FormatBudget::default();
    let reader =
        OwlXmlSyntax::reader(document.as_bytes(), &budget, None, true, None);
    let mut intake = Intake::new(reader, &budget);
    let mut digest = Digest::new(OrderingLimits::default(), false);
    while let Some(entry) = intake.next().await.unwrap() {
        for comment in intake.take_start() {
            digest.comment(&comment);
        }
        digest
            .add(&entry.item, entry.comments.as_event_comments())
            .unwrap();
    }
    for comment in intake.take_end() {
        digest.comment(&comment);
    }
    digest.finish()
}

/// The check before a document is written finds every loss.
#[tokio::test]
async fn the_digest_shows_every_difference() {
    let document = [
        "<!-- top -->\n",
        "<Ontology xmlns=\"http://www.w3.org/2002/07/owl#\" \
         ontologyIRI=\"urn:o\">",
        "<Prefix name=\"e\" IRI=\"urn:e:\"/>",
        "<Import>urn:i</Import>",
        "<DisjointClasses><Class IRI=\"urn:A\"/><Class \
         IRI=\"urn:B\"/></DisjointClasses> <!-- beside -->",
        "<SubObjectPropertyOf><ObjectPropertyChain><ObjectProperty \
         IRI=\"urn:p\"/><ObjectProperty \
         IRI=\"urn:q\"/></ObjectPropertyChain><ObjectProperty \
         IRI=\"urn:r\"/></SubObjectPropertyOf>",
        "<!-- above the end -->\n</Ontology>",
        "<!-- below -->\n",
    ]
    .join("\n");
    let expected = digest(&document).await;
    let (a, b) = ("<Class IRI=\"urn:A\"/>", "<Class IRI=\"urn:B\"/>");
    let (a_b, b_a) = (format!("{a}{b}"), format!("{b}{a}"));
    for (from, to) in [
        (a_b.as_str(), b_a.as_str()),
        ("\n</Ontology>", "\n\n</Ontology>"),
        ("\"urn:A\"", "\"&#117;rn:A\""),
    ] {
        let other = document.replacen(from, to, 1);
        assert_ne!(other, document);
        assert!(digest(&other).await == expected, "{other}");
    }
    let (p, q) = (
        "<ObjectProperty IRI=\"urn:p\"/>",
        "<ObjectProperty IRI=\"urn:q\"/>",
    );
    let (p_q, q_p) = (format!("{p}{q}"), format!("{q}{p}"));
    for (from, to) in [
        ("<!-- top -->\n", ""),
        ("name=\"e\"", "name=\"f\""),
        ("\"urn:o\"", "\"urn:o\" versionIRI=\"urn:v\""),
        ("<Import>urn:i</Import>\n", ""),
        ("urn:B", "urn:C"),
        (" <!-- beside -->", ""),
        (p_q.as_str(), q_p.as_str()),
        ("<!-- above the end -->\n", ""),
        ("<!-- below -->\n", ""),
    ] {
        let other = document.replacen(from, to, 1);
        assert_ne!(other, document);
        assert!(digest(&other).await != expected, "{other}");
    }
}
