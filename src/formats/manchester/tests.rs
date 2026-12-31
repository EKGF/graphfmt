//! What the command cannot show: the check of the result, and the order of
//! large expressions.

use {
    super::{
        codec::ManchesterSyntax,
        facets::BareFacetNumbers,
        opening::Opening,
    },
    crate::{
        FormatBudget,
        formats::ontology::{Digest, Intake, OntologySyntax},
    },
    owl_canonical_form::OrderingLimits,
    owl_manchester_codec::ManchesterWriter,
    owl_structural_model::{Axiom, ClassExpression, Individual},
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

fn writer() -> ManchesterWriter<tokio::io::Sink> {
    ManchesterSyntax::writer(
        tokio::io::sink(),
        &FormatBudget::default(),
        &BareFacetNumbers::default(),
    )
}

fn class(name: &str) -> ClassExpression {
    ClassExpression::named(
        iri_rfc3987::Iri::parse_owned(format!("urn:e:{name}")).unwrap(),
    )
}

fn one(name: &str) -> ClassExpression {
    let name = iri_rfc3987::Iri::parse_owned(format!("urn:e:{name}")).unwrap();
    ClassExpression::object_one_of(vec![Individual::Named(name)]).unwrap()
}

fn and(operands: Vec<ClassExpression>) -> ClassExpression {
    ClassExpression::object_intersection_of(operands).unwrap()
}

fn or(operands: Vec<ClassExpression>) -> ClassExpression {
    ClassExpression::object_union_of(operands).unwrap()
}

/// Every order of the operands of `class`, at every depth.
fn orders(class: &ClassExpression) -> Vec<ClassExpression> {
    let (operands, join): (_, fn(_) -> _) = match class {
        ClassExpression::ObjectIntersectionOf(it) => (it, and),
        ClassExpression::ObjectUnionOf(it) => (it, or),
        _ => return vec![class.clone()],
    };
    let mut lists = vec![Vec::new()];
    for operand in operands {
        let operands = orders(operand);
        lists = lists
            .iter()
            .flat_map(|list: &Vec<ClassExpression>| {
                operands.iter().flat_map(move |operand| {
                    (0..=list.len()).map(move |at| {
                        let mut list = list.clone();
                        list.insert(at, operand.clone());
                        list
                    })
                })
            })
            .collect();
    }
    lists.into_iter().map(join).collect()
}

/// An order is found if there is one, among all of them.
#[test]
fn an_order_that_can_be_opened_is_found() {
    let writer = writer();
    let opens = |class: &ClassExpression| {
        let any = ClassExpression::thing();
        writer.opens_in_owl_api(&Axiom::sub_class_of(class.clone(), any))
    };
    let leaves = [class("A"), one("i"), class("B")];
    let mut inner = leaves.to_vec();
    for a in &leaves[..2] {
        for b in &leaves[1..] {
            inner.push(or(vec![a.clone(), b.clone()]));
            inner.push(and(vec![a.clone(), b.clone()]));
        }
    }
    let deep: Vec<_> = inner[3..]
        .iter()
        .map(|it| or(vec![it.clone(), one("j")]))
        .collect();
    inner.extend(deep);
    let (mut same, mut moved, mut none) = (0, 0, 0);
    let pairs = inner.iter().flat_map(|a| inner.iter().map(move |b| (a, b)));
    for (a, b) in pairs {
        for join in [and, or] {
            let class = join(vec![a.clone(), b.clone()]);
            let has_order = orders(&class).iter().any(&opens);
            let found = Opening(&writer).arranged(&class);
            assert_eq!(found.is_some(), has_order, "{class:?}");
            if let Some(found) = found {
                assert!(opens(&found));
                // The operands are a set, so this ignores their order.
                assert_eq!(*found, class);
                *(if opens(&class) { &mut same } else { &mut moved }) += 1;
            } else {
                none += 1;
            }
        }
    }
    assert!(
        same > 0 && moved > 0 && none > 0,
        "{same} {moved} {none}"
    );
}

/// The time grows with the size of an expression, also if it is wide or deep.
#[test]
fn a_large_expression_is_arranged_at_once() {
    /// Less than the codec allows.
    const DEPTH: usize = 40;
    let writer = writer();
    let bad = |it: usize| or(vec![one(&format!("i{it}")), one("j")]);
    let wide: Vec<_> = (0..40_000).map(bad).collect();
    // `and` in `or` in `and`, and the same one in itself.
    let deep = |joins: [fn(Vec<ClassExpression>) -> ClassExpression; 2]| {
        (1..DEPTH).fold(bad(0), |deep, it| {
            let more = (0..500).map(|other| bad(it * 1000 + other));
            joins[it % 2](std::iter::once(deep).chain(more).collect())
        })
    };
    let deep = [deep([and, or]), deep([and, and]), deep([or, or])];
    let start = std::time::Instant::now();
    assert!(Opening(&writer).arranged(&and(wide.clone())).is_none());
    // Whether there is an order does not matter here.
    for deep in deep {
        let _ = Opening(&writer).arranged(&deep);
    }
    let last = [wide, vec![class("A")]].concat();
    let last = and(last);
    let found = Opening(&writer).arranged(&last).unwrap();
    let ClassExpression::ObjectIntersectionOf(operands) = &*found else {
        panic!("it is an intersection");
    };
    assert!(matches!(operands[0], ClassExpression::Named(_)));
    // The square of the size would take minutes.
    assert!(
        start.elapsed().as_secs() < 20,
        "{:?}",
        start.elapsed()
    );
}
