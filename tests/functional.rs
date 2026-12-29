//! The layout of the functional syntax of OWL, and what the command does with
//! it.

mod common;

use {
    common::{Folder, Ran, random::Random},
    std::path::Path,
};

const INPUT: &[&str] = &["--syntax", "owl-functional"];

async fn repository(files: &[(&str, &str)]) -> Folder {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (name, text) in files {
        folder.write(name, text).await;
    }
    folder
}

async fn run(text: &str) -> Ran { repository(&[]).await.run(INPUT, text).await }

/// Format `text`, and check that a second run changes nothing. Returns the new
/// document and what was reported.
async fn formatted(text: &str) -> (String, String) {
    let first = run(text).await;
    assert_eq!(first.code, 0, "{}\n{text}", first.errors);
    let again = run(&first.output).await;
    assert_eq!(
        again.output, first.output,
        "a second run changes it"
    );
    assert_eq!((again.code, again.errors.as_str()), (0, ""));
    (first.output, first.errors)
}

/// A document with these lines in its ontology.
fn ontology(lines: &str) -> String {
    format!("Prefix(ex:=<http://e.x/>)\nOntology(<http://e.x/o>\n{lines}\n)\n")
}

/// What stands in the ontology of a formatted document.
fn body(document: &str) -> &str {
    let start = "Prefix(ex:=<http://e.x/>)\n\nOntology(<http://e.x/o>\n";
    let rest = document.strip_prefix(start).expect("the usual start");
    rest.strip_suffix(")\n")
        .expect("the end")
        .trim_start_matches('\n')
}

#[tokio::test]
async fn the_fixtures_have_their_layout() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/functional");
    for (name, errors) in [
        ("shop", ""),
        (
            "owl_api",
            "<stdin>:18: note: 9 comments are left out: the OWL API generated \
             them\n",
        ),
    ] {
        let name = format!("{name}.ofn");
        let input = common::read(&root.join("in").join(&name)).await;
        let expected = common::read(&root.join("out").join(&name)).await;
        let (output, reported) = formatted(&input).await;
        assert_eq!(output, expected, "{name}\n{output}");
        assert_eq!(reported, errors, "{name}");
    }
}

/// The order of the axioms, and the labels of individuals, make no difference.
#[tokio::test]
async fn one_ontology_has_one_document() {
    let mut lines = vec![
        "Declaration(Class(ex:Cup))",
        "Declaration(NamedIndividual(ex:mine))",
        "SubClassOf(ex:Cup ex:Pot)",
        "SubClassOf(ex:Cup ObjectUnionOf(ex:Red ex:Blue))",
        "AnnotationAssertion(rdfs:label ex:Cup \"a # and a )\")",
        "ClassAssertion(ex:Cup _:a)",
        "ObjectPropertyAssertion(ex:beside _:a _:b)",
        "ObjectPropertyAssertion(ex:beside _:b ex:mine)",
        "SubObjectPropertyOf(ObjectPropertyChain(ex:p ex:q) ex:p)",
        "HasKey(ex:Cup (ex:p) (ex:number))",
    ];
    let (expected, _) = formatted(&ontology(&lines.join("\n"))).await;
    assert!(
        expected.contains("ObjectPropertyChain(ex:p ex:q)"),
        "a chain keeps its order"
    );
    for seed in 0..5 {
        Random::new(seed).shuffle(&mut lines);
        let text = lines.join("\n");
        let text = text
            .replace("_:a", "_:z")
            .replace("Red ex:Blue", "Blue ex:Red");
        let (output, _) = formatted(&ontology(&text)).await;
        assert_eq!(output, expected);
    }
}

#[tokio::test]
async fn comments_stay_with_their_axiom() {
    let text = "# The shop\n\n# Prefixes\nPrefix(ex:=<http://e.x/>) # ours\n\
        # not needed\nPrefix(owl:=<http://www.w3.org/2002/07/owl#>)\n\
        # The ontology\nOntology(<http://e.x/o> # its address\n\
        # == Pots ==\n\n# a pot\nSubClassOf(ex:Pot # what\nex:Thing) # really\n\
        # a cup\nSubClassOf(ex:Cup ex:Pot)\n# the end\n) # done\n# below\n";
    let (output, errors) = formatted(text).await;
    let expected = "# The shop\n\n# Prefixes\n# not needed\n\
        Prefix(ex:=<http://e.x/>) # ours\n\n\
        # The ontology\nOntology(<http://e.x/o> # its address\n\n\
        # a cup\nSubClassOf(ex:Cup ex:Pot)\n\n\
        # == Pots ==\n\n# a pot\n# what\nSubClassOf(ex:Pot ex:Thing) # really\n\
        # the end\n)\n# done\n# below\n";
    assert_eq!(output, expected, "{output}");
    assert_eq!(errors, "");

    let folder = repository(&[]).await;
    let ran = folder
        .run(&[INPUT, &["--remove-comments"]].concat(), text)
        .await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    assert_eq!(
        body(&ran.output),
        "SubClassOf(ex:Cup ex:Pot)\n\nSubClassOf(ex:Pot ex:Thing)\n"
    );
}

#[tokio::test]
async fn what_comes_twice_is_written_once_and_reported() {
    let text = ontology(
        "SubClassOf(ex:A ex:B) # one\nSubClassOf(ex:C ex:B)\nSubClassOf(ex:A \
         ex:B) # two\nSubClassOf(ex:C ex:B)\nDisjointClasses(ex:A ex:B \
         ex:A)\nSubClassOf(Annotation(rdfs:label \"x\") Annotation(rdfs:label \
         \"x\") ex:D ex:B)",
    );
    let (output, errors) = formatted(&text).await;
    assert_eq!(
        body(&output),
        "# two\nSubClassOf(ex:A ex:B) # one\nDisjointClasses(ex:A \
         ex:B)\n\nSubClassOf(ex:C ex:B)\n\nSubClassOf(Annotation(rdfs:label \
         \"x\") ex:D ex:B)\n"
    );
    assert_eq!(
        errors,
        "<stdin>:5: note: 2 axioms, imports or annotations are already in the \
         file above, and are written once; this is the first\n<stdin>:7: \
         note: an operand is twice in the same set, and is written \
         once\n<stdin>:8: note: an annotation is twice on the same axiom, and \
         is written once\n"
    );
}

/// The structural specification of OWL 2 says for each of the three object
/// cardinalities (8.3): "If CE is missing, it is taken to be owl:Thing", and
/// for each of the three data cardinalities (8.5): "If DR is not present, it is
/// taken to be rdfs:Literal".
#[tokio::test]
async fn a_cardinality_of_everything_has_no_last_argument() {
    for (kind, property, all) in [
        ("Object", "ex:hasPart", "owl:Thing"),
        ("Data", "ex:price", "rdfs:Literal"),
    ] {
        for bound in ["Min", "Max", "Exact"] {
            let short = format!(
                "SubClassOf(ex:Cup {kind}{bound}Cardinality(1 {property}))\n"
            );
            let long = short.replace("))", &format!(" {all}))"));
            let (output, errors) = formatted(&ontology(&long)).await;
            assert_eq!(body(&output), short);
            assert_eq!(errors, "");

            let both = ontology(&format!("{long}{short}"));
            let (output, errors) = formatted(&both).await;
            assert_eq!(body(&output), short);
            assert_eq!(
                errors,
                "<stdin>:4: note: this is already in the file above, and is \
                 written once\n"
            );
        }
    }
}

#[tokio::test]
async fn text_with_and_without_the_type_string_is_the_same() {
    let text = ontology(
        "AnnotationAssertion(ex:note ex:Cup \
         \"red\"^^xsd:string)\nAnnotationAssertion(ex:note ex:Cup \
         \"red\")\nAnnotationAssertion(ex:note ex:Pot \"blue\"^^xsd:string)",
    );
    let (output, errors) = formatted(&text).await;
    assert_eq!(
        body(&output),
        "AnnotationAssertion(ex:note ex:Cup \
         \"red\")\n\nAnnotationAssertion(ex:note ex:Pot \"blue\")\n"
    );
    assert_eq!(
        errors,
        "<stdin>:4: note: this is already in the file above, and is written \
         once\n"
    );
}

/// The text of `rdf:PlainLiteral` holds its language.
#[tokio::test]
async fn text_of_the_type_plain_literal_is_written_in_the_short_form() {
    for (text, short) in [
        ("red@en", "\"red\"@en"),
        ("a@b@en", "\"a@b\"@en"),
        ("red@", "\"red\""),
        ("red", "\"red\""),
        ("jane.doe@example.com", "\"jane.doe@example.com\""),
    ] {
        let line = |value: &str| {
            format!("AnnotationAssertion(ex:note ex:Cup {value})\n")
        };
        let long = line(&format!("\"{text}\"^^rdf:PlainLiteral"));
        let (output, errors) = formatted(&ontology(&long)).await;
        assert_eq!(body(&output), line(short));
        assert_eq!(errors, "");

        let both = ontology(&format!("{long}{}", line(short)));
        let (output, errors) = formatted(&both).await;
        assert_eq!(body(&output), line(short));
        assert_eq!(
            errors,
            "<stdin>:4: note: this is already in the file above, and is \
             written once\n"
        );
    }
}

#[tokio::test]
async fn plain_literal_stays_as_the_range_of_a_property() {
    let line = "DataPropertyRange(ex:note rdf:PlainLiteral)\n";
    let (output, errors) = formatted(&ontology(line)).await;
    assert_eq!((body(&output), errors.as_str()), (line, ""));
}

/// Addresses are always whole, so a prefix that fits only them names nothing,
/// and goes away.
#[tokio::test]
async fn a_prefix_does_not_shorten_addresses() {
    let text = "Prefix(ex:=<http://e.x/>)\n\nOntology(<http://a.x/o> \
                <http://a.x/v>\nImport(<http://a.x/i>)\n\nSubClassOf(ex:A \
                ex:B)\n)\n";
    let input = format!("Prefix(a:=<http://a.x/>)\n{text}");
    let (output, errors) = formatted(&input).await;
    assert_eq!((output.as_str(), errors.as_str()), (text, ""));
}

/// The file of an import is not opened, and an address is not fetched.
#[tokio::test]
async fn an_import_can_be_missing() {
    let lines = "Import(<file:///no/such/file.ofn>)\n\
                 Import(<http://no.such.host.invalid/o>)\n";
    let (output, errors) = formatted(&ontology(lines)).await;
    assert_eq!(errors, "");
    assert!(output.contains(lines), "{output}");
}

#[tokio::test]
async fn a_rule_is_refused_at_its_line() {
    let text = ontology(
        "SubClassOf(ex:A ex:B)\nDLSafeRule(Body(ClassAtom(ex:A \
         Variable(<urn:swrl#x>))) Head(ClassAtom(ex:B \
         Variable(<urn:swrl#x>))))",
    );
    let folder = repository(&[("rules.ofn", &text)]).await;
    let ran = folder.run(&["rules.ofn"], "").await;
    assert_eq!(ran.code, 4);
    assert_eq!(
        ran.errors,
        "rules.ofn:4:1: error: rules (SWRL) are not supported yet, so the \
         file stays as it is\n"
    );
    assert_eq!(folder.read("rules.ofn").await, text);
}

#[tokio::test]
async fn what_is_not_valid_is_refused_at_its_place() {
    for (lines, place) in [
        ("SubClassOf(ex:A ex:B)\nNoSuch(ex:A)", "4:1"),
        ("SubClassOf(ex:A)", "3:16"),
        ("SubClassOf(ex:A no:B)", "3:17"),
    ] {
        let ran = run(&ontology(lines)).await;
        assert_eq!(
            (ran.code, ran.output.as_str()),
            (3, ""),
            "{lines}"
        );
        let start = format!("<stdin>:{place}: error: ");
        assert!(ran.errors.starts_with(&start), "{}", ran.errors);
    }
}

#[tokio::test]
async fn it_is_only_formatted() {
    let folder = repository(&[
        ("shop.ofn", &ontology("")),
        ("a.ttl", "<urn:a> <urn:b> <urn:c> .\n"),
    ])
    .await;
    for (source, target) in [("shop.ofn", "shop.ttl"), ("a.ttl", "a.ofn")] {
        let ran = folder.run(&[source, "--output", target], "").await;
        let message = format!(
            "{source}: error: graphfmt formats OWL functional syntax, but \
             cannot convert from or to it yet\n"
        );
        assert_eq!((ran.code, ran.errors), (2, message));
    }
    let base = ["shop.ofn", "--base", "http://e.x/"];
    let ran = folder.run(&base, "").await;
    assert_eq!(ran.code, 2, "{}", ran.errors);
}

#[tokio::test]
async fn check_lists_the_files_that_would_change() {
    let (formatted, _) = formatted(&ontology("SubClassOf(ex:A ex:B)")).await;
    let files = [
        ("done.ofn", formatted.as_str()),
        ("todo.ofn", &ontology("SubClassOf( ex:A ex:B )")),
    ];
    let folder = repository(&files).await;
    let ran = folder.run(&["--check", "done.ofn", "todo.ofn"], "").await;
    assert_eq!((ran.code, ran.output.as_str()), (1, "todo.ofn\n"));
}

/// The comments at the top, at the end of the ontology and below it count, and
/// those that are left out do not.
#[tokio::test]
async fn directed_comments_count_in_every_place() {
    let text = "# top \u{202E}\nPrefix(ex:=<http://e.x/>) # prefix \
                \u{202D}\nOntology(<http://e.x/o>\n\n# Class: ex:A \
                (\u{202E}A)\n\nDeclaration(Class(ex:A))\n# end \u{2066}\n)\n# \
                below \u{202A}\n";
    let ran = run(text).await;
    let start = "<stdin>:1: warning: 4 comments have a character that changes \
                 the direction of the text";
    assert!(ran.errors.starts_with(start), "{}", ran.errors);
}
