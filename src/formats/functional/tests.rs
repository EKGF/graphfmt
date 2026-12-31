//! What the command cannot show: the check of the result, and the comments of
//! the OWL API.

use {
    super::{codec::FunctionalSyntax, generated::OwlApiComments},
    crate::{
        FormatBudget,
        formats::ontology::{
            Digest,
            GeneratedComments,
            Intake,
            Item,
            OntologyReader,
            OntologySyntax,
        },
    },
    owl_canonical_form::OrderingLimits,
    owl_functional_codec::Comment,
    std::num::NonZeroUsize,
};

fn intake<'a>(
    document: &'a str,
    budget: &FormatBudget,
) -> Intake<impl OntologyReader + 'a> {
    let source = document.as_bytes();
    Intake::new(
        FunctionalSyntax::reader(source, budget, None, true, ()),
        budget,
    )
}

async fn digest(document: &str) -> blake3::Hash {
    let budget = FormatBudget::default();
    let mut intake = intake(document, &budget);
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
        "# top\n",
        "Prefix(e:=<urn:e:>)",
        "Ontology(<urn:o>",
        "Import(<urn:i>)",
        "DisjointClasses(e:A e:B e:C) # beside",
        "ObjectPropertyAssertion(e:p _:x _:y)",
        "SubObjectPropertyOf(ObjectPropertyChain(e:p e:q) e:r)",
        "# above the end\n)",
        "# below\n",
    ]
    .join("\n");
    let expected = digest(&document).await;
    for (from, to) in [
        ("e:A e:B", "e:B e:A"),
        ("\n)", "\n\n)"),
        ("(e:A", "(\n    e:A"),
    ] {
        let other = document.replacen(from, to, 1);
        assert_ne!(other, document);
        assert!(digest(&other).await == expected, "{other}");
    }
    for (from, to) in [
        ("# top\n", ""),
        ("Prefix(e:", "Prefix(f:=<urn:f>)\nPrefix(e:"),
        ("<urn:o>", "<urn:o> <urn:v>"),
        ("Import(<urn:i>)\n", ""),
        (" e:C", ""),
        (" # beside", ""),
        ("_:x _:y", "_:y _:x"),
        ("e:p e:q", "e:q e:p"),
        ("# above the end\n", ""),
        ("# below\n", ""),
    ] {
        let other = document.replacen(from, to, 1);
        assert_ne!(other, document);
        assert!(digest(&other).await != expected, "{other}");
    }
}

/// How many of the comments above the first axiom are left out.
async fn left_out(comments: &str) -> u64 {
    let document = format!("Ontology(<urn:o>\n{comments}Import(<urn:i>)\n)");
    let budget = FormatBudget::default();
    let mut intake = intake(&document, &budget);
    let mut generated = OwlApiComments::default();
    while let Some(mut entry) = intake.next().await.unwrap() {
        let before = entry.comments.above.len();
        generated.sift(&mut entry.comments.above);
        let after = entry.comments.above.len();
        if !matches!(entry.item, Item::Part(_)) {
            assert_eq!(before, after);
        }
    }
    generated.left_out().count()
}

#[tokio::test]
async fn only_the_exact_shapes_of_the_owl_api_are_generated() {
    let rule = "#".repeat(28);
    let banner = |name: &str| format!("{rule}\n#   {name}\n{rule}\n\n");
    for (comments, expected) in [
        (banner("Classes"), 3),
        (banner("Classes") + "# Class: ex:Cup (cup)\n\n", 4),
        (banner("My classes"), 0),
        (banner("Classes").replace("##\n\n", "##\n"), 0),
        (banner("Classes").replace("#   ", "# "), 0),
        (banner("Classes").replacen("##\n", "#\n", 1), 0),
        (
            "# Individual: <urn:a> (a: b (c))\n\n".to_owned(),
            1,
        ),
        ("# Datatype: :age ()\n\n".to_owned(), 1),
        ("# Class: ex:Cup (cup)\n".to_owned(), 0),
        ("# Class: ex:Cup cup\n\n".to_owned(), 0),
        ("# Class: the cup (cup)\n\n".to_owned(), 0),
        ("# Kind: ex:Cup (cup)\n\n".to_owned(), 0),
        ("## Class: ex:Cup (cup)\n\n".to_owned(), 0),
    ] {
        assert_eq!(left_out(&comments).await, expected, "{comments}");
    }
}

/// The comments that belong to nothing have a limit too.
#[tokio::test]
async fn the_comments_around_the_document_have_a_limit() {
    let line = format!("#{}\n\n", "x".repeat(100));
    let document = line.repeat(5) + "Ontology(<urn:o>)";
    let comment = size_of::<Comment>() + 100;
    for (bytes, is_enough) in [(8 * comment, true), (2 * comment, false)] {
        let bytes = NonZeroUsize::new(bytes).unwrap();
        let budget = FormatBudget::default().with_event_bytes(bytes);
        let mut intake = intake(&document, &budget);
        assert_eq!(intake.next().await.is_ok(), is_enough);
    }
}
