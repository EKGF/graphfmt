//! The layout of the Manchester syntax of OWL, and what the command does with
//! it.

mod common;

use {
    common::{Folder, Ran, random::Random},
    std::path::Path,
};

const INPUT: &[&str] = &["--syntax", "owl-manchester"];
const START: &str = "Prefix: ex: <http://e.x/>\n\nOntology: <http://e.x/o>\n\n";

async fn repository(files: &[(&str, &str)]) -> Folder {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (name, text) in files {
        folder.write(name, text).await;
    }
    folder
}

async fn run(options: &[&str], text: &str) -> Ran {
    let folder = repository(&[]).await;
    folder.run(&[INPUT, options].concat(), text).await
}

/// Format `text`, and check that a second run changes nothing. Returns the new
/// document and what was reported.
async fn formatted(text: &str) -> (String, String) {
    let first = run(&[], text).await;
    assert_eq!(first.code, 0, "{}\n{text}", first.errors);
    let again = run(&[], &first.output).await;
    assert_eq!(
        again.output, first.output,
        "a second run changes it"
    );
    assert_eq!(again.code, 0, "{}", again.errors);
    (first.output, first.errors)
}

/// Format an ontology with these frames, and return its new frames.
async fn frames(text: &str) -> String {
    let (output, errors) = formatted(&(START.to_owned() + text)).await;
    assert_eq!(errors, "", "{text}");
    body(&output).to_owned()
}

/// What comes after the start of a formatted document.
fn body(document: &str) -> &str {
    document.strip_prefix(START).expect("the usual start")
}

/// Expect that an ontology with these frames is refused.
async fn refused(text: &str, code: i32, message: &str) {
    let ran = run(&[], &(START.to_owned() + text)).await;
    assert_eq!(ran.errors, format!("<stdin>:{message}\n"));
    assert_eq!((ran.code, ran.output.as_str()), (code, ""));
}

#[tokio::test]
async fn the_fixtures_have_their_layout() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/owl_manchester");
    for (name, expected_report) in [
        (
            "shop.omn",
            "<stdin>:22: note: this axiom about two names is already in the \
             file above, and is written once\n",
        ),
        ("axioms.omn", ""),
    ] {
        let input = common::read(&root.join("in").join(name)).await;
        let expected = common::read(&root.join("out").join(name)).await;
        let (output, reported) = formatted(&input).await;
        assert_eq!(output, expected, "{output}");
        assert_eq!(reported, expected_report);
    }
}

/// The order of the frames, and the labels of individuals, make no difference.
#[tokio::test]
async fn one_ontology_has_one_document() {
    let mut lines = vec![
        "Class: ex:Cup\n    SubClassOf: ex:Pot, ex:Red or ex:Blue",
        "Class: ex:Pot\n    DisjointWith: ex:Red",
        "Class: ex:Red\n    HasKey: ex:p",
        "Class: ex:Blue",
        "ObjectProperty: ex:p\n    InverseOf: ex:q",
        "ObjectProperty: ex:q",
        "Individual: _:a\n    Types: ex:Cup\n    Facts: ex:p _:b",
        "Individual: _:b\n    Types: ex:Pot",
        "EquivalentClasses: ex:Cup, ex:Pot, ex:Blue",
    ];
    let expected = frames(&(lines.join("\n") + "\n")).await;
    for seed in 0..6 {
        Random::new(seed).shuffle(&mut lines);
        let text = lines
            .join("\n")
            .replace("_:a", "_:z")
            .replace("ex:Red or ex:Blue", "ex:Blue or ex:Red");
        assert_eq!(frames(&(text + "\n")).await, expected);
    }
}

/// Each kind of a name has its frame, and the start of a frame declares the
/// name. The annotations go into the first one.
#[tokio::test]
async fn every_frame_stays() {
    let text = "Class: ex:Cup\n\nObjectProperty: ex:p\n\nDataProperty: \
                ex:q\n\nDatatype: ex:T\n\nIndividual: \
                ex:c\n\nAnnotationProperty: ex:n\n";
    let output = frames(text).await;
    for frame in text.split("\n\n") {
        assert!(output.contains(frame.trim_end()), "{output}");
    }

    let punned = "Individual: ex:Cup\n    Types: ex:Kind\nClass: ex:Cup\n    \
                  SubClassOf: ex:Kind\n    Annotations: ex:n \"a\"\nClass: \
                  ex:Kind\nAnnotationProperty: ex:n\n";
    assert_eq!(
        frames(punned).await,
        "Class: ex:Cup\n    Annotations: ex:n \"a\"\n    SubClassOf: \
         ex:Kind\n\nIndividual: ex:Cup\n    Types: ex:Kind\n\nClass: \
         ex:Kind\n\nAnnotationProperty: ex:n\n"
    );
}

/// The OWL API reads the annotations of a name only there.
#[tokio::test]
async fn annotations_come_first_in_a_frame() {
    for clause in [
        "SubClassOf: ex:B",
        "EquivalentTo: ex:B",
        "DisjointWith: ex:B",
        "DisjointUnionOf: ex:B, ex:C",
        "HasKey: ex:p",
    ] {
        let text = format!(
            "Class: ex:A\n    {clause}\n    Annotations: ex:n \"a\"\nClass: \
             ex:B\nClass: ex:C\nObjectProperty: ex:p\nAnnotationProperty: \
             ex:n\n"
        );
        let output = frames(&text).await;
        let expected = format!(
            "Class: ex:A\n    Annotations: ex:n \"a\"\n    {clause}\n\n"
        );
        assert!(output.starts_with(&expected), "{output}");
    }
}

/// Two of three versions of the OWL API do not open a file where a disjoint
/// union comes after another clause.
#[tokio::test]
async fn a_disjoint_union_comes_before_the_other_clauses() {
    let text = "ObjectProperty: ex:p\nAnnotationProperty: ex:n\nClass: \
                ex:C\nClass: ex:B\nClass: ex:A\n    HasKey: ex:p\n    \
                EquivalentTo: ex:p some ex:B\n    SubClassOf: ex:D\n    # all \
                of them\n    DisjointUnionOf: ex:C, ex:B\n    Annotations: \
                ex:n \"a\"\nClass: ex:D\n";
    let output = frames(text).await;
    let expected = "Class: ex:A\n    Annotations: ex:n \"a\"\n    # all of \
                    them\n    DisjointUnionOf: ex:B, ex:C\n    SubClassOf: \
                    ex:D\n    EquivalentTo: ex:p some ex:B\n    HasKey: \
                    ex:p\n\nClass: ex:B\n";
    assert!(output.starts_with(expected), "{output}");
}

/// An axiom about two names is written once: in the frame of the first name
/// that has one.
#[tokio::test]
async fn an_axiom_about_two_names_is_in_one_frame() {
    let once = "Class: ex:A\n    DisjointWith: ex:B\n\nClass: ex:B\n";
    let other = "Class: ex:B\n    DisjointWith: ex:A\n\nClass: ex:A\n";
    assert_eq!(frames(once).await, once);
    assert_eq!(frames(other).await, once);

    let both = START.to_owned() + once + "    DisjointWith: ex:A\n";
    let (output, errors) = formatted(&both).await;
    assert_eq!(body(&output), once);
    assert_eq!(
        errors,
        "<stdin>:9: note: this axiom about two names is already in the file \
         above, and is written once\n"
    );

    // An import can declare the first one, so there is no warning.
    let start = START.trim_end().to_owned() + "\nImport: <http://e.x/i>\n\n";
    let imported = start + "Class: ex:B\n    DisjointWith: ex:A\n";
    let (output, errors) = formatted(&imported).await;
    assert_eq!((output, errors), (imported, String::new()));
}

#[tokio::test]
async fn an_axiom_about_more_names_comes_last() {
    let text = "DisjointClasses: ex:C, ex:B, ex:A\nClass: ex:C\nClass: \
                ex:B\nClass: ex:A\n";
    assert_eq!(
        frames(text).await,
        "Class: ex:A\n\nClass: ex:B\n\nClass: ex:C\n\nDisjointClasses: ex:A, \
         ex:B, ex:C\n"
    );
}

/// A datatype can have one definition in a frame.
#[tokio::test]
async fn a_second_definition_has_a_second_frame() {
    let text = START.to_owned() +
        "Datatype: ex:T\n    EquivalentTo: xsd:string\nDatatype: ex:T\n    \
         EquivalentTo: xsd:integer\n";
    let (output, errors) = formatted(&text).await;
    assert_eq!(errors, "");
    assert_eq!(
        body(&output),
        "Datatype: ex:T\n    EquivalentTo: xsd:integer\n\nDatatype: ex:T\n    \
         EquivalentTo: xsd:string\n"
    );
}

/// Many files repeat a frame, which says nothing twice. A repeated clause does.
#[tokio::test]
async fn only_what_a_person_repeats_is_reported() {
    let text = "Class: ex:A\nClass: ex:A\n    SubClassOf: ex:B\nClass: ex:B\n";
    let expected = "Class: ex:A\n    SubClassOf: ex:B\n\nClass: ex:B\n";
    assert_eq!(frames(text).await, expected);

    let text = START.to_owned() + text + "Class: ex:A\n    SubClassOf: ex:B\n";
    let (output, errors) = formatted(&text).await;
    assert_eq!(body(&output), expected);
    assert_eq!(
        errors,
        "<stdin>:10: note: this is already in the file above, and is written \
         once\n"
    );
}

#[tokio::test]
async fn comments_stay_with_their_axiom() {
    let text = "# The shop\n\n# Prefixes\nPrefix: ex: <http://e.x/> # short\n\
                # The ontology\nOntology: <http://e.x/o>\n\n\
                # == Pots ==\n\n# a pot\nClass: ex:Pot # what\n    \
                # why\n    SubClassOf: ex:Ware, # really\n        ex:Thing\n    \
                # the last clause\n\n# a cup\nClass: ex:Cup\n\
                # ware\nClass: ex:Ware\nClass: ex:Thing\n    \
                SubClassOf: ex:Ware\n# the end\n";
    let (output, errors) = formatted(text).await;
    assert_eq!(errors, "");
    assert_eq!(
        output,
        "# The shop\n\n# Prefixes\nPrefix: ex: <http://e.x/> # short\n\n\
         # The ontology\nOntology: <http://e.x/o>\n\n\
         # a cup\nClass: ex:Cup\n\n\
         # == Pots ==\n\n# a pot\nClass: ex:Pot # what\n    \
         # the last clause\n    SubClassOf: ex:Thing\n    \
         # why\n    SubClassOf: ex:Ware # really\n\n\
         Class: ex:Thing\n    SubClassOf: ex:Ware\n\n\
         # ware\nClass: ex:Ware\n\
         # the end\n",
        "{output}"
    );
    let ran = run(&["--remove-comments"], text).await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    assert!(!ran.output.contains("# "), "{}", ran.output);
}

/// An indented comment below the last clause of a frame is about that frame.
#[tokio::test]
async fn an_indented_comment_stays_in_its_frame() {
    let text = |comment: &str| {
        format!(
            "Class: ex:Z\n    SubClassOf: ex:A\n{comment}Class: ex:B\n    \
             SubClassOf: ex:A\n\nClass: ex:A\n"
        )
    };
    let output = frames(&text("    # about Z\n\n")).await;
    assert!(
        output.ends_with("Class: ex:Z\n    # about Z\n    SubClassOf: ex:A\n"),
        "{output}"
    );
    for comment in ["# about B\n", "\n    # about B\n"] {
        let output = frames(&text(comment)).await;
        assert!(
            output.contains("# about B\nClass: ex:B\n"),
            "{output}"
        );
    }
    // A frame without clauses can have one too.
    let output = frames("Class: ex:B\n    # about B?\nClass: ex:A\n").await;
    assert_eq!(output, "Class: ex:A\n\n# about B?\nClass: ex:B\n");
}

/// The names of OWL 2 have their standard prefix in every document. Other names
/// in these namespaces need a declaration.
#[tokio::test]
async fn standard_prefixes_are_declared_when_they_are_needed() {
    let text = START.to_owned() +
        "Class: ex:A\n    SubClassOf: owl:Thing\n    Annotations: \
         rdfs:label \"a\"^^xsd:string, rdfs:label true\n";
    let (output, errors) = formatted(&text).await;
    assert_eq!(errors, "");
    assert!(!output.contains("Prefix: rdfs"), "{output}");
    assert!(
        output.contains("\"true\"^^xsd:boolean"),
        "{output}"
    );

    let rdf = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
    let text = START.to_owned() +
        &format!(
            "Class: ex:A\n    SubClassOf: <{rdf}List>\nClass: <{rdf}List>\n"
        );
    let (output, errors) = formatted(&text).await;
    assert_eq!(errors, "");
    assert!(
        output.contains(&format!("Prefix: rdf: <{rdf}>\n")),
        "{output}"
    );
    assert!(
        output.contains("SubClassOf: rdf:List\n"),
        "{output}"
    );
    let renamed = text
        .replace(
            "Ontology:",
            &format!("Prefix: r: <{rdf}>\nOntology:"),
        )
        .replace(&format!("<{rdf}List>"), "r:List");
    let ran = run(&[], &renamed).await;
    assert_eq!((ran.code, ran.output), (0, output));
}

/// The OWL API reads only a full IRI there, so a prefix that nothing else needs
/// is not declared.
#[tokio::test]
async fn addresses_in_annotations_are_full() {
    let start = START.replacen("\n\n", "\nPrefix: w: <http://w.x/>\n\n", 1);
    let text = start +
        "Class: ex:A\n    Annotations: ex:n <http://w.x/Cup>\n\
         AnnotationProperty: ex:n\n    Domain: <http://w.x/D>\n";
    let ran = run(&[], &text).await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    assert_eq!(
        body(&ran.output),
        "Class: ex:A\n    Annotations: ex:n <http://w.x/Cup>\n\n\
         AnnotationProperty: ex:n\n    Domain: <http://w.x/D>\n"
    );
}

#[tokio::test]
async fn the_default_prefix_and_numbers_are_short() {
    let text =
        "Prefix: : <http://e.x/>\n\nOntology: <http://e.x/o>\n\nIndividual: \
         a\n    Facts: p 1, p \"1.5\"^^xsd:decimal, p 2.5f, p \
         \"1\"^^xsd:float\nDataProperty: p\n";
    let (output, errors) = formatted(text).await;
    assert_eq!(errors, "");
    for line in [
        "Individual: :a\n",
        "    Facts: :p 1\n",
        "    Facts: :p 1.5\n",
        "    Facts: :p 2.5f\n",
        "DataProperty: :p\n",
    ] {
        assert!(output.contains(line), "{line}{output}");
    }
}

/// graphfmt does not guess what a property is.
#[tokio::test]
async fn a_property_needs_a_frame() {
    refused(
        "Class: ex:Tea\nClass: ex:Pot\n    SubClassOf: ex:Ware,\n        \
         ex:weight some ex:Tea\n",
        3,
        "8:9: error: ex:weight is not declared in this file, so it is not \
         clear whether it is an object or a data property\n  graphfmt does \
         not open imports. Add the frame that fits: `DataProperty: ex:weight` \
         or `ObjectProperty: ex:weight`",
    )
    .await;
    refused(
        "ObjectProperty: ex:p\nDataProperty: ex:p\nClass: ex:A\n    \
         SubClassOf: ex:p some ex:A\n",
        3,
        "8:17: error: ex:p is declared as an object property and as a data \
         property, so it is not clear which one this is; OWL 2 allows only \
         one of them",
    )
    .await;
}

/// What programs with the OWL API write, and the standard does not have.
#[tokio::test]
async fn other_forms_are_refused() {
    const END: &str = " there. graphfmt does not support this form of Protégé \
                       and other programs with the OWL API yet, so the file \
                       stays as it is";
    for (text, message) in [
        (
            "ObjectProperty: ex:p\nClass: ex:p some ex:A\n    SubClassOf: \
             ex:B\n",
            "6:13: error: a class expression after `Class:`; the standard has \
             only a name",
        ),
        (
            "ObjectProperty: ex:p\nObjectProperty: inverse (ex:p)\n    \
             Domain: ex:A\n",
            "6:17: error: an inverse property after `ObjectProperty:`; the \
             standard has only a name",
        ),
        (
            "Class: Annotations: ex:n \"a\" ex:A\n",
            "5:8: error: annotations before the name of a frame; the standard \
             has none",
        ),
        (
            "ObjectProperty: ex:p\nObjectProperty: ex:q\nClass: ex:A\n    \
             HasKey: ex:p, ex:q\n",
            "8:17: error: a comma in `HasKey:`; the standard has only spaces",
        ),
    ] {
        refused(text, 4, &format!("{message}{END}")).await;
    }
    refused(
        "Class: ex:A\nRule: ex:A(?x) -> ex:B(?x)\n",
        4,
        "6:1: error: rules (SWRL) are not supported yet, so the file stays as \
         it is",
    )
    .await;
}

/// Protégé needs a frame for every name, unless an import can have it.
#[tokio::test]
async fn names_without_a_frame_get_a_warning() {
    const END: &str = "so some versions of Protégé do not open it; a line \
                       such as `Class: ex:B` helps\n";
    let start = START.to_owned() + "Class: ex:A\n    SubClassOf: ex:B\n";
    for (more, names) in [
        ("", "ex:B has"),
        ("    SubClassOf: ex:C\n    EquivalentTo: ex:B\n", "ex:B and another name have"),
        (
            "    SubClassOf: ex:C, ex:D\n    \
             Annotations: ex:n \"1\"^^ex:T, rdfs:seeAlso <http://e.x/x>\n",
            "ex:B and 4 other names have",
        ),
    ] {
        let ran = run(&[], &(start.clone() + more)).await;
        assert_eq!(ran.code, 0);
        let last = ran.errors.split_inclusive('\n').next_back().unwrap();
        assert_eq!(
            last,
            format!(
                "<stdin>:6: warning: {names} no frame in this file, {END}"
            )
        );
    }
    let framed = start.clone() + "Class: ex:B\n";
    assert_eq!(run(&[], &framed).await.errors, "");
    let imports = start.replacen(
        "\n\nClass",
        "\nImport: <http://e.x/i>\n\nClass",
        1,
    );
    assert_eq!(run(&[], &imports).await.errors, "");
}

#[tokio::test]
async fn long_clauses_are_opened() {
    let names: Vec<_> = (10..40).map(|it| format!("ex:C{it}")).collect();
    let text = format!(
        "Class: ex:A\n    SubClassOf: {}\nClass: {}\n",
        names.join(" and "),
        names.join("\nClass: ")
    );
    let output = frames(&text).await;
    assert!(
        output.starts_with("Class: ex:A\n    SubClassOf:\n        ex:C10"),
        "{output}"
    );
    assert!(
        output.lines().all(|it| it.len() <= 120),
        "{output}"
    );
}

#[tokio::test]
async fn it_is_not_converted() {
    let text = START.to_owned() + "Class: ex:A\n";
    let folder = repository(&[("a.omn", &text), ("a.ttl", "")]).await;
    for (from, to) in
        [("a.omn", "b.ttl"), ("a.omn", "b.ofn"), ("a.ttl", "b.omn")]
    {
        let ran = folder.run(&[from, "--output", to], "").await;
        assert_eq!(ran.code, 2);
        assert!(
            ran.errors.contains(
                "graphfmt formats OWL Manchester syntax, but cannot convert \
                 from or to it yet"
            ),
            "{}",
            ran.errors
        );
    }
}
