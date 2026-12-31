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
        (
            "axioms.omn",
            "<stdin>:60: note: a key with more than one property is written \
             with commas, which the standard does not have; no version of the \
             OWL API that we tried, the library in Protégé and ROBOT, reads \
             it without them\n",
        ),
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

/// The second frame would have to declare the datatype without annotations.
#[tokio::test]
async fn a_second_definition_needs_a_frame_without_annotations() {
    let text = "Datatype: Annotations: rdfs:comment \"a\" ex:T\n    \
                EquivalentTo: xsd:string\nDatatype: Annotations: rdfs:comment \
                \"a\" ex:T\n    EquivalentTo: xsd:integer\n";
    refused(
        text,
        4,
        " error: the datatype <http://e.x/T> has more than one definition, \
         and all its frames have annotations before the name. graphfmt cannot \
         write this without adding a frame, so the file stays as it is. Add \
         the line `Datatype: <http://e.x/T>` yourself, or remove the \
         annotations of one of the frames",
    )
    .await;
    // Both ways out of it.
    let added = text.to_owned() + "Datatype: <http://e.x/T>\n";
    let removed =
        text.replacen("Annotations: rdfs:comment \"a\" ex:T", "ex:T", 1);
    for text in [added, removed] {
        let (output, _) = formatted(&(START.to_owned() + &text)).await;
        assert_eq!(
            body(&output),
            "Datatype: ex:T\n\nDatatype: Annotations: rdfs:comment \"a\" \
             ex:T\n    EquivalentTo: xsd:integer\n\nDatatype: ex:T\n    \
             EquivalentTo: xsd:string\n"
        );
    }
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

const NAMES: &str = "ObjectProperty: ex:p\nObjectProperty: ex:q\nClass: \
                     ex:A\nClass: ex:B\nClass: ex:C\nIndividual: \
                     ex:i\nIndividual: ex:j\n";

/// Format an ontology with [`NAMES`] and these frames, and return the frames
/// after those of the names, and what was reported.
async fn wider(text: &str) -> (String, String) {
    let text = format!("{START}{NAMES}{text}");
    let (output, errors) = formatted(&text).await;
    let names = "ObjectProperty: ex:q\n";
    let (_, frames) = output.split_once(names).expect("the last name");
    (frames.trim_start().to_owned(), errors)
}

/// What programs with the OWL API write, and the standard does not have.
#[tokio::test]
async fn an_expression_can_have_a_frame() {
    let (output, errors) = wider(
        "Class: ex:B and ex:A\n    HasKey: ex:p\n    # why\n    SubClassOf: \
         ex:C # yes\nClass: ex:p some ex:A\n    SubClassOf: ex:C, \
         ex:B\nClass: ex:A and ex:B\n    SubClassOf: ex:B\n",
    )
    .await;
    assert_eq!(
        output,
        "Class: ex:A and ex:B\n    SubClassOf: ex:B\n    # why\n    \
         SubClassOf: ex:C # yes\n\nClass: ex:p some ex:A\n    SubClassOf: \
         ex:B\n    SubClassOf: ex:C\n\nClass: ex:A and ex:B\n    HasKey: \
         ex:p\n"
    );
    assert_eq!(
        errors,
        "<stdin>:12: note: a class expression after `Class:`; the standard \
         has only a name there, and this is the first of 3. Programs with \
         some versions of the OWL API, such as Protégé, read it, others do \
         not\n"
    );
}

#[tokio::test]
async fn a_declaration_can_have_annotations() {
    let (output, errors) = formatted(
        &(START.to_owned() +
            "Class: Annotations: ex:n true, rdfs:comment \"new\" ex:A\n    \
             SubClassOf: ex:B\n    Annotations: rdfs:label \
             \"a\"@en\nAnnotationProperty: ex:n\nClass: ex:B\n"),
    )
    .await;
    assert_eq!(
        body(&output),
        "Class: Annotations: rdfs:comment \"new\", ex:n true ex:A\n    \
         Annotations: rdfs:label \"a\"@en\n    SubClassOf: ex:B\n\nClass: \
         ex:B\n\nAnnotationProperty: ex:n\n"
    );
    assert_eq!(
        errors,
        "<stdin>:5: note: annotations before the name of a frame; the \
         standard has none there. Programs with some versions of the OWL API, \
         such as Protégé, read it, others do not\n"
    );
}

/// No version of the OWL API finds the name behind these annotations.
#[tokio::test]
async fn a_hidden_name_gets_a_warning() {
    const NOTE: &str = "note: annotations before the name";
    let hidden = "Class: Annotations: rdfs:comment \"new\"@en ex:A\n";
    let message = |line: u32, names: &str| {
        format!(
            "<stdin>:{line}: warning: no version of the OWL API that we \
             tried, the library in Protégé and ROBOT, opens a file with a \
             language or a datatype in the annotations before {names}; one \
             more line such as `Class: ex:A` helps\n"
        )
    };
    for (text, expected) in [
        (hidden.to_owned(), message(5, "ex:A")),
        // It is the name of an individual too, and that is something else.
        (
            format!("Individual: ex:A\n{hidden}"),
            message(6, "ex:A"),
        ),
        (
            format!("{hidden}{}", hidden.replace("ex:A", "ex:B")),
            message(5, "ex:A and another name"),
        ),
        (
            format!("{hidden}{}", hidden.replace("new", "old")),
            message(5, "ex:A"),
        ),
        // Before or after it.
        (format!("{hidden}Class: ex:A\n"), String::new()),
        (format!("Class: ex:A\n{hidden}"), String::new()),
    ] {
        let (output, errors) = formatted(&(START.to_owned() + &text)).await;
        let warnings: String = errors
            .split_inclusive('\n')
            .filter(|it| !it.contains(NOTE))
            .collect();
        assert_eq!(warnings, expected, "{text}");
        // Both frames stay.
        assert_eq!(
            output.contains("Class: ex:A\n"),
            text.contains("\nClass: ex:A\n") || text.starts_with("Class: ex:A"),
            "{output}"
        );
        assert!(output.contains("@en ex:A\n"), "{output}");
    }
    // An import can have the other frame.
    let import = START.replace("o>\n", "o>\nImport: <http://e.x/i>\n");
    let ran = run(&[], &(import + hidden)).await;
    assert!(!ran.errors.contains("warning"), "{}", ran.errors);
}

/// The OWL API does not open a frame that starts with two brackets, so another
/// operand goes first.
#[tokio::test]
async fn a_frame_starts_with_an_operand_that_can_be_opened() {
    for (texts, expected) in [
        (
            ["({ex:i} or ex:B) and ex:C", "ex:C and ({ex:i} or ex:B)"],
            "ex:C and (ex:B or {ex:i})",
        ),
        // It can be opened, so it stays in the usual order.
        (
            ["(ex:A or ex:B) and ex:C", "ex:C and (ex:B or ex:A)"],
            "ex:C and (ex:A or ex:B)",
        ),
        (
            [
                "({ex:i} or ex:B) and ({ex:j} or ex:C)",
                "(ex:C or {ex:j}) and ({ex:i} or ex:B)",
            ],
            "(ex:B or {ex:i}) and (ex:C or {ex:j})",
        ),
    ] {
        for text in texts {
            let frame = format!("Class: {text}\n    SubClassOf: ex:A\n");
            let (output, _) = wider(&frame).await;
            assert_eq!(
                output,
                format!("Class: {expected}\n    SubClassOf: ex:A\n")
            );
        }
    }
}

/// The standard has spaces in a key, and programs with the OWL API read only
/// commas.
#[tokio::test]
async fn a_key_with_more_properties_has_commas() {
    const NOTE: &str = "note: a key with more than one property is written \
                        with commas, which the standard does not have; no \
                        version of the OWL API that we tried, the library in \
                        Protégé and ROBOT, reads it without them\n";
    const NAMES: &str = "Class: ex:A\n    HasKey: ex:p\n    HasKey: ";
    const PROPERTIES: &str = "\n\nObjectProperty: ex:p\n\nObjectProperty: \
                              ex:q\n\nDataProperty: ex:r\n";
    let expected = format!("{NAMES}ex:p, inverse ex:q, ex:r{PROPERTIES}");
    for (key, code) in [
        ("ex:p, inverse ex:q, ex:r", 0),
        ("ex:p inverse ex:q ex:r", 1),
        ("ex:r, inverse (ex:q), ex:p", 1),
    ] {
        let text = format!("{START}{NAMES}{key}{PROPERTIES}");
        let (output, errors) = formatted(&text).await;
        assert_eq!(body(&output), expected, "{key}");
        assert_eq!(errors, format!("<stdin>:7: {NOTE}"), "{key}");

        let folder = repository(&[("a.omn", &text)]).await;
        let checked = folder.run(&["--check", "a.omn"], "").await;
        assert_eq!(checked.code, code, "{key}: {}", checked.errors);
        assert_eq!(folder.run(&["a.omn"], "").await.code, 0, "{key}");
        let checked = folder.run(&["--check", "a.omn"], "").await;
        assert_eq!(checked.code, 0, "{key}: {}", checked.errors);
    }
    // One property has no comma, and there is nothing to tell.
    let one = "Class: ex:A\n    HasKey: ex:p\n\nObjectProperty: ex:p\n";
    assert_eq!(frames(one).await, one);
}

#[tokio::test]
async fn other_forms_are_refused() {
    refused(
        "ObjectProperty: ex:p\nObjectProperty: inverse (ex:p)\n    Domain: \
         ex:A\n",
        4,
        "6:17: error: an inverse property after `ObjectProperty:`; the \
         standard has only a name there. graphfmt does not support this form \
         of Protégé and other programs with the OWL API yet, so the file \
         stays as it is",
    )
    .await;
    refused(
        "Class: ex:A\n    SubClassOf: ex:B\nClass: ({ex:i} or {ex:j}) and \
         ({ex:i} or {ex:k})\n    SubClassOf: ex:A\n",
        4,
        "7:8: error: no version of the OWL API that we tried opens a file \
         with this class expression after `Class:`, because each part of it \
         starts with brackets, `{` or `inverse`; Protégé and ROBOT use the \
         OWL API, so the file stays as it is. A class with a name for one of \
         the parts helps",
    )
    .await;
    refused(
        "Class: ex:A\nRule: ex:A(?x) -> ex:B(?x)\n",
        4,
        "6:1: error: rules (SWRL) are not supported yet, so the file stays as \
         it is",
    )
    .await;
}

/// Only a frame of the same kind helps.
#[tokio::test]
async fn the_warning_has_the_kind_of_the_frame() {
    for frame in [
        "Class:",
        "Datatype:",
        "ObjectProperty:",
        "DataProperty:",
        "AnnotationProperty:",
        "Individual:",
    ] {
        let hidden =
            format!("{frame} Annotations: rdfs:comment \"new\"@en ex:pours\n");
        let (_, errors) = formatted(&(START.to_owned() + &hidden)).await;
        let expected = format!(
            "annotations before ex:pours; one more line such as `{frame} \
             ex:pours` helps\n"
        );
        assert!(errors.ends_with(&expected), "{errors}");
        let helped = format!("{START}{hidden}{frame} ex:pours\n");
        let (_, errors) = formatted(&helped).await;
        assert!(!errors.contains("warning"), "{errors}");
    }
}

/// The OWL API reads `5` in a facet by the datatype before it, and with quotes
/// as an integer.
#[tokio::test]
async fn numbers_in_facets_keep_what_the_owl_api_reads() {
    let quoted = "Datatype: ex:A\n    EquivalentTo: xsd:double[>= \
                  \"5\"^^xsd:integer]\n\nDatatype: ex:B\n    EquivalentTo: \
                  xsd:string[length \"5\"^^xsd:integer]\n";
    let bare = quoted.replace("\"5\"^^xsd:integer", "5");
    for text in [quoted, &bare] {
        assert_eq!(frames(text).await, text);
    }
    // These are the same for every program, and do not decide it.
    let same = "\nDatatype: ex:C\n    EquivalentTo: xsd:integer[>= \
                5]\n\nDataProperty: ex:d\n\nIndividual: ex:i\n    Facts: ex:d \
                5\n";
    assert_eq!(
        frames(&(quoted.to_owned() + same)).await,
        quoted.to_owned() + same
    );
}

#[tokio::test]
async fn numbers_in_facets_with_and_without_quotes_get_a_warning() {
    let lines = |numbers: &[&str]| {
        let frames: Vec<_> = (10..)
            .zip(numbers)
            .map(|(name, number)| {
                format!("Datatype: ex:T{name}\n    EquivalentTo: {number}\n")
            })
            .collect();
        frames.join("\n")
    };
    let quoted = "xsd:double[< \"7.5\"^^xsd:decimal, >= \"5\"^^xsd:integer]";
    let bare = "xsd:double[< 7.5, >= 5]";
    let many = [&[bare][..], &[quoted; 23]].concat();
    let twenty: Vec<_> = (0..20).map(|it| (9 + 3 * it).to_string()).collect();
    for (numbers, expected) in [
        (&[bare, quoted][..], "line 9".to_owned()),
        (
            &[quoted, bare, quoted],
            "lines 6 and 12".to_owned(),
        ),
        (
            &[quoted, quoted, quoted, bare],
            "lines 6, 9 and 12".to_owned(),
        ),
        (
            &many,
            format!("lines {} and 3 more", twenty.join(", ")),
        ),
    ] {
        let text = START.to_owned() + &lines(numbers);
        let (output, errors) = formatted(&text).await;
        assert_eq!(
            body(&output),
            lines(numbers).replace(quoted, bare)
        );
        let first = expected
            .trim_start_matches(char::is_alphabetic)
            .trim_start()
            .split([',', ' '])
            .next()
            .unwrap();
        assert_eq!(
            errors,
            format!(
                "<stdin>:{first}: warning: this file has numbers in facets \
                 with quotes and without, as in `xsd:double[>= 5]`, and all \
                 are written without. The standard makes no difference, but \
                 programs with the OWL API, such as Protégé, then read \
                 another datatype in {expected}\n"
            )
        );
        assert_eq!(run(&[], &output).await.errors, "");
    }
}

/// Protégé needs a frame for every name, unless an import can have it.
#[tokio::test]
async fn names_without_a_frame_get_a_warning() {
    const END: &str = "so some versions of Protégé do not open it; a line \
                       that says what it is helps, such as `Class: ex:B` for \
                       a class\n";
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
