//! What the command cannot show: the check of the result.

use {
    super::codec::ManchesterSyntax,
    crate::{
        FormatBudget,
        formats::ontology::{Digest, Intake, OntologySyntax},
    },
    owl_canonical_form::OrderingLimits,
};

async fn digest(document: &str) -> blake3::Hash {
    let budget = FormatBudget::default();
    let ahead = ManchesterSyntax::look_ahead(document.as_bytes(), &budget);
    let reader = ManchesterSyntax::reader(
        document.as_bytes(),
        &budget,
        None,
        true,
        ahead.await.unwrap(),
    );
    let mut intake = Intake::new(reader, &budget);
    let mut digest = Digest::new(OrderingLimits::default(), true);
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
    let document = "# top\nPrefix: e: <urn:e:>\nOntology: <urn:o>\nImport: \
                    <urn:i>\nClass: e:A\n    SubClassOf: e:B or e:C # \
                    beside\nObjectProperty: e:r\n    SubPropertyChain: e:p o \
                    e:q\nDatatype: e:T\n    EquivalentTo: xsd:string\n# above \
                    the end\n";
    let expected = digest(document).await;
    for (from, to) in [
        ("e:B or e:C", "e:C or e:B"),
        ("e:A", "<urn:e:A>"),
        ("\n    SubClassOf", " SubClassOf"),
        // One more frame of the same name says nothing new.
        ("Class: e:A\n", "Class: e:A\nClass: e:A\n"),
    ] {
        let other = document.replacen(from, to, 1);
        assert_ne!(other, document);
        assert!(digest(&other).await == expected, "{other}");
    }
    for (from, to) in [
        ("# top\n", ""),
        ("e: <urn", "f: <urn"),
        ("<urn:o>", "<urn:o> <urn:v>"),
        ("Import: <urn:i>\n", ""),
        ("e:C", "e:D"),
        (" # beside", ""),
        ("e:p o e:q", "e:q o e:p"),
        // A frame of another name declares it.
        ("Datatype: e:T", "Class: e:T\nDatatype: e:T"),
        (
            "ObjectProperty: e:r",
            "Class: e:r\nObjectProperty: e:r",
        ),
        ("# above the end\n", ""),
    ] {
        let other = document.replacen(from, to, 1).replace(
            "Prefix: f: <urn:e:>",
            "Prefix: f: <urn:e:>\nPrefix: e: <urn:e:>",
        );
        assert_ne!(other, document);
        assert!(digest(&other).await != expected, "{other}");
    }
}
