//! The layout of OWL/XML, and what the command does with it.

mod common;

use {
    common::{Folder, Ran, random::Random},
    std::path::Path,
};

const INPUT: &[&str] = &["--syntax", "owl-xml"];
const START: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
    <Ontology xmlns=\"http://www.w3.org/2002/07/owl#\" \
    ontologyIRI=\"http://e.x/o\">\n";
const PREFIX: &str = "    <Prefix name=\"ex\" IRI=\"http://e.x/\"/>\n";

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
    assert_eq!((again.code, again.errors.as_str()), (0, ""));
    (first.output, first.errors)
}

/// A document with these lines in its ontology.
fn ontology(lines: &str) -> String {
    format!("{START}{PREFIX}{lines}\n</Ontology>\n")
}

/// What stands in the ontology of a formatted document.
fn body(document: &str) -> &str {
    let rest = document.strip_prefix(START).expect("the usual start");
    let rest = rest.strip_prefix(PREFIX).unwrap_or(rest);
    rest.strip_suffix("</Ontology>\n")
        .expect("the end")
        .trim_start_matches('\n')
}

/// `text` without the ends and the indents of its lines.
fn joined(text: &str) -> String { text.lines().map(str::trim).collect() }

fn class(name: &str) -> String {
    format!("<Class abbreviatedIRI=\"ex:{name}\"/>")
}

fn below(name: &str, other: &str) -> String {
    let (name, other) = (class(name), class(other));
    format!("    <SubClassOf>{name}{other}</SubClassOf>\n")
}

#[tokio::test]
async fn the_fixture_has_its_layout() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/owl_xml");
    let input = common::read(&root.join("in/shop.owx")).await;
    let expected = common::read(&root.join("out/shop.owx")).await;
    let (output, reported) = formatted(&input).await;
    assert_eq!(output, expected, "{output}");
    assert_eq!(
        reported,
        "<stdin>:50: note: this comment is left out: the OWL API generated \
         it\n"
    );
}

/// The order of the axioms, and the labels of individuals, make no difference.
#[tokio::test]
async fn one_ontology_has_one_document() {
    let node =
        |label: &str| format!("<AnonymousIndividual nodeID=\"{label}\"/>");
    let property = "<ObjectProperty abbreviatedIRI=\"ex:p\"/>";
    let mut lines = vec![
        format!("<Declaration>{}</Declaration>", class("Cup")),
        below("Cup", "Pot"),
        format!(
            "<SubClassOf>{}<ObjectUnionOf>{}{}</ObjectUnionOf></SubClassOf>",
            class("Cup"),
            class("Red"),
            class("Blue")
        ),
        format!(
            "<ClassAssertion>{}{}</ClassAssertion>",
            class("Cup"),
            node("a")
        ),
        format!(
            "<ObjectPropertyAssertion>{property}{}{}</ObjectPropertyAssertion>",
            node("a"),
            node("b")
        ),
    ];
    let (expected, _) = formatted(&ontology(&lines.join("\n"))).await;
    for seed in 0..5 {
        Random::new(seed).shuffle(&mut lines);
        let text = lines.join("\n").replace("\"a\"", "\"z\"");
        let text = text.replace(
            &(class("Red") + &class("Blue")),
            &(class("Blue") + &class("Red")),
        );
        let (output, _) = formatted(&ontology(&text)).await;
        assert_eq!(output, expected);
    }
}

#[tokio::test]
async fn comments_stay_with_their_axiom() {
    let text = format!(
        "<?xml version=\"1.0\"?><!-- The shop -->\n\n<!-- The ontology -->\n\
         <Ontology xmlns=\"http://www.w3.org/2002/07/owl#\" \
         ontologyIRI=\"http://e.x/o\"> <!-- its address -->\n\
         <!-- ours -->\n<Prefix name=\"ex\" IRI=\"http://e.x/\"/> \
         <!-- short -->\n<!-- == Pots == -->\n\n<!-- a pot -->\n\
         <SubClassOf>{}<!-- what -->{}</SubClassOf> <!-- really -->\n\
         <!-- a cup -->\n{}<!-- the end -->\n</Ontology> <!-- done -->\n\
         <!-- below -->\n",
        class("Pot"),
        class("Thing"),
        below("Cup", "Pot"),
    );
    let (output, errors) = formatted(&text).await;
    let expected = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- The shop -->\n\n\
         <!-- The ontology -->\n<Ontology \
         xmlns=\"http://www.w3.org/2002/07/owl#\" \
         ontologyIRI=\"http://e.x/o\"> <!-- its address -->\n    \
         <!-- ours -->\n    <Prefix name=\"ex\" IRI=\"http://e.x/\"/> \
         <!-- short -->\n\n    <!-- a cup -->\n{}\n    \
         <!-- == Pots == -->\n\n    <!-- a pot -->\n    <!-- what -->\n    \
         <SubClassOf>{}{}</SubClassOf> <!-- really -->\n    \
         <!-- the end -->\n</Ontology>\n<!-- done -->\n<!-- below -->\n",
        below("Cup", "Pot"),
        class("Pot"),
        class("Thing"),
    );
    assert_eq!(output, expected, "{output}");
    assert_eq!(errors, "");

    let ran = run(&["--remove-comments"], &text).await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    assert!(!ran.output.contains("<!--"), "{}", ran.output);
}

/// Only the exact words, only below the ontology, and not with
/// `--keep-comments`.
#[tokio::test]
async fn the_signature_of_the_owl_api_is_left_out() {
    let signature = "<!-- Generated by the OWL API (version 5.5.1) \
                     https://github.com/owlcs/owlapi/ -->\n";
    let clean = ontology(&format!("\n{}", below("A", "B").trim_end()));
    let signed = format!("{clean}\n{signature}");
    let (output, errors) = formatted(&signed).await;
    assert_eq!(output, clean);
    assert_eq!(
        errors,
        "<stdin>:8: note: this comment is left out: the OWL API generated it\n"
    );
    let kept = run(&["--keep-comments"], &signed).await;
    assert_eq!((kept.code, kept.errors.as_str()), (0, ""));
    assert!(
        kept.output.ends_with(signature),
        "{}",
        kept.output
    );

    let other = signed.replace("Generated by", "Checked with");
    let (output, errors) = formatted(&other).await;
    assert!(output.contains("Checked with"));
    assert_eq!(errors, "");
}

/// Every document has to declare the prefixes that it uses, also those of OWL
/// itself. The type of a literal and the name of a facet are always full, so
/// they need none.
#[tokio::test]
async fn only_the_prefixes_of_names_are_declared() {
    let text = START.to_owned() +
        "<Prefix name=\"xsd\" IRI=\"http://www.w3.org/2001/XMLSchema#\"/>\n\
         <Prefix name=\"t\" IRI=\"http://types.x/\"/>\n\
         <AnnotationAssertion><AnnotationProperty \
         IRI=\"http://www.w3.org/2000/01/rdf-schema#label\"/>\
         <IRI>http://e.x/Cup</IRI>\
         <Literal datatypeIRI=\"http://types.x/T\">a</Literal>\
         </AnnotationAssertion>\n</Ontology>\n";
    let (output, errors) = formatted(&text).await;
    assert!(output.contains("name=\"rdfs\""), "{output}");
    assert!(output.contains("abbreviatedIRI=\"rdfs:label\""));
    assert!(!output.contains("name=\"xsd\""), "{output}");
    assert!(!output.contains("name=\"t\""), "{output}");
    assert!(!errors.contains("types.x"), "{errors}");
}

/// Such a string is written as the OWL API does.
#[tokio::test]
async fn text_with_and_without_the_type_string_is_the_same() {
    let note = |attribute: &str| {
        format!(
            "    <AnnotationAssertion><AnnotationProperty \
             abbreviatedIRI=\"ex:note\"/><AbbreviatedIRI>ex:Cup</\
             AbbreviatedIRI><Literal{attribute}>red</Literal></\
             AnnotationAssertion>\n"
        )
    };
    let typed =
        note(" datatypeIRI=\"http://www.w3.org/2001/XMLSchema#string\"");
    let (output, errors) = formatted(&ontology(&typed)).await;
    assert_eq!(joined(body(&output)), joined(&note("")));
    assert_eq!(errors, "");
    let (output, errors) = formatted(&ontology(&(typed + &note("")))).await;
    assert_eq!(joined(body(&output)), joined(&note("")));
    assert_eq!(
        errors,
        "<stdin>:5: note: this is already in the file above, and is written \
         once\n"
    );
}

/// Older versions of the OWL API gave every text this type.
#[tokio::test]
async fn a_plain_literal_is_a_text() {
    let note = |attributes: &str, text: &str| {
        ontology(&format!(
            "<AnnotationAssertion><AnnotationProperty \
             abbreviatedIRI=\"ex:note\"/><IRI>http://e.x/a</IRI>\
             <Literal{attributes}>{text}</Literal></AnnotationAssertion>"
        ))
    };
    let plain = " datatypeIRI=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\
                 PlainLiteral\"";
    let english = " xml:lang=\"en\"";
    for (language, text) in
        [("", "tea"), ("", "tea@example.com"), (english, "tea")]
    {
        let (output, errors) =
            formatted(&note(&format!("{language}{plain}"), text)).await;
        assert_eq!(output, formatted(&note(language, text)).await.0);
        assert_eq!(errors, "");
    }
    let ran = run(&[], &note(plain, "pl@fr")).await;
    assert_eq!((ran.code, ran.output.as_str()), (3, ""));
    assert!(
        ran.errors.contains("ends in @fr"),
        "{}",
        ran.errors
    );
}

/// As in functional syntax: a missing argument stands for everything.
#[tokio::test]
async fn a_cardinality_of_everything_has_no_last_argument() {
    for (kind, all) in [
        (
            "Object",
            "<Class IRI=\"http://www.w3.org/2002/07/owl#Thing\"/>",
        ),
        (
            "Data",
            "<Datatype IRI=\"http://www.w3.org/2000/01/rdf-schema#Literal\"/>",
        ),
    ] {
        for bound in ["Min", "Max", "Exact"] {
            let axiom = |last: &str| {
                format!(
                    "    <SubClassOf>{}<{kind}{bound}Cardinality \
                     cardinality=\"1\"><{kind}Property \
                     abbreviatedIRI=\"ex:p\"/>{last}</\
                     {kind}{bound}Cardinality></SubClassOf>\n",
                    class("Cup")
                )
            };
            let (output, errors) = formatted(&ontology(&axiom(all))).await;
            assert_eq!(joined(body(&output)), joined(&axiom("")));
            assert_eq!(errors, "");
        }
    }
}

#[tokio::test]
async fn a_long_axiom_is_opened() {
    let names = ["A", "B", "C", "D", "E"];
    let classes: Vec<_> = names.iter().map(|it| class(it)).collect();
    let axiom = |separator: &str, end: &str| {
        let classes = classes.join(separator);
        let inner = format!("{separator}{classes}{end}");
        format!("    <DisjointClasses>{inner}</DisjointClasses>\n")
    };
    let (output, _) = formatted(&ontology(&axiom("", ""))).await;
    assert_eq!(body(&output), axiom("\n        ", "\n    "));
}

#[tokio::test]
async fn an_error_tells_the_element_and_what_is_wrong() {
    for (class, message) in [
        (
            "<Class abbreviatedIRI=\"x:Cup\"/>",
            "<Class>: no Prefix element declares the prefix \"x\" of \"x:Cup\"",
        ),
        (
            "<Class IRI=\"#Tea Cup\"/>",
            "<Class>: \"#Tea Cup\" is not an IRI; write a space as %20",
        ),
    ] {
        let text = START.to_owned() +
            &format!("<Declaration>{class}</Declaration>\n</Ontology>\n");
        let ran = run(&[], &text).await;
        assert_eq!((ran.code, ran.output.as_str()), (3, ""));
        assert_eq!(
            ran.errors,
            format!("<stdin>:3:14: error: {message}\n")
        );
    }
}

#[tokio::test]
async fn relative_iris_need_an_address() {
    let text = START.to_owned() +
        "<Declaration><Class IRI=\"#Cup\"/></Declaration>\n</Ontology>\n";
    let refused = run(&[], &text).await;
    assert_eq!((refused.code, refused.output.as_str()), (3, ""));
    assert_eq!(
        refused.errors,
        "<stdin>:3:14: error: relative IRI <#Cup> without a base; if you know \
         the address of the file, add --base, as in --base \
         https://example.com/file\n"
    );
    let ran = run(&["--base", "http://e.x/shop"], &text).await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    assert!(ran.output.contains("IRI=\"http://e.x/shop#\""));
    assert!(ran.output.contains(":Cup\""), "{}", ran.output);

    let based = text.replace(
        "ontologyIRI",
        "xml:base=\"http://e.x/b\" ontologyIRI",
    );
    let (output, _) = formatted(&based).await;
    assert!(
        output.contains("IRI=\"http://e.x/b#\""),
        "{output}"
    );
    assert!(!output.contains("xml:base"));
}

/// The recommendation and the OWL API do not agree about these, and the file
/// does not tell which one its author means.
#[tokio::test]
async fn a_relative_iri_with_two_meanings_is_refused() {
    let text = START.replace(
        "ontologyIRI",
        "xml:base=\"http://e.x/o#\" ontologyIRI",
    ) + "<Declaration><Class \
                    IRI=\"Cup\"/></Declaration>\n</Ontology>\n";
    for options in [&[][..], &["--remove-comments"]] {
        let ran = run(options, &text).await;
        assert_eq!((ran.code, ran.output.as_str()), (4, ""));
        assert_eq!(
            ran.errors,
            "<stdin>:3:14: error: \"Cup\" is <http://e.x/Cup> by the \
             recommendation of the W3C, but <http://e.x/o#Cup> in Protégé, \
             ROBOT and other programs with the OWL API, so the file stays as \
             it is; open it in the program that wrote it, and save it as \
             RDF/XML or in functional syntax, which have full IRIs\n"
        );
    }
}

#[tokio::test]
async fn rules_are_refused() {
    let text = ontology("<DLSafeRule><Body/><Head/></DLSafeRule>");
    let ran = run(&[], &text).await;
    assert_eq!((ran.code, ran.output.as_str()), (4, ""));
    assert_eq!(
        ran.errors,
        "<stdin>:4:1: error: rules (SWRL) are not supported yet, so the file \
         stays as it is\n"
    );
}

/// What cannot be kept is refused, unless the comments go anyway.
#[tokio::test]
async fn nothing_that_a_person_wrote_is_lost_silently() {
    let (opening, rest) = START.split_once('\n').unwrap();
    let end = below("A", "B") + "</Ontology>\n";
    for (found, what, place) in [
        ("<?page a?>\n", "1 processing instruction", "2:1"),
        (
            "<!DOCTYPE Ontology [<!-- why --><!ENTITY e \"x\">]>\n",
            "1 comment",
            "2:21",
        ),
    ] {
        let text = format!("{opening}\n{found}{rest}{PREFIX}{end}");
        let ran = run(&[], &text).await;
        assert_eq!(
            (ran.code, ran.output.as_str()),
            (4, ""),
            "{found}"
        );
        assert_eq!(
            ran.errors,
            format!(
                "<stdin>:{place}: error: the document has {what}, which would \
                 be lost; --remove-comments formats it without them, and \
                 without comments\n"
            )
        );
        let ran = run(&["--remove-comments"], &text).await;
        assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
        assert_eq!(body(&ran.output), below("A", "B"));
    }
}

#[tokio::test]
async fn the_entities_of_a_document_type_are_written_out() {
    let (opening, rest) = START.split_once('\n').unwrap();
    let text = format!(
        "{opening}\n<!DOCTYPE Ontology [<!ENTITY e \"http://e.x/\">]>\n{rest}\
         <Declaration><Class IRI=\"&e;Cup\"/></Declaration>\n</Ontology>\n"
    );
    let (output, _) = formatted(&text).await;
    assert!(!output.contains("DOCTYPE") && !output.contains('&'));
    assert!(output.contains("IRI=\"http://e.x/\""), "{output}");
}

/// The place of an error is that in the file, whatever its encoding.
#[tokio::test]
async fn every_encoding_becomes_utf_8() {
    let label = "<AnnotationAssertion><AnnotationProperty \
                 abbreviatedIRI=\"ex:note\"/><AbbreviatedIRI>ex:Cup</\
                 AbbreviatedIRI><Literal>é</Literal></AnnotationAssertion>";
    let text = ontology(label).replace("UTF-8", "ISO-8859-1");
    let latin: Vec<u8> =
        text.chars().map(|it| u8::try_from(it).unwrap()).collect();
    let folder = repository(&[]).await;
    async_fs_io::write_bytes(&folder.path("a.owx"), &latin)
        .await
        .unwrap();
    let ran = folder.run(&["a.owx"], "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    assert!(ran.errors.ends_with(
        "a.owx: note: the file is in ISO-8859-1; graphfmt writes UTF-8\n"
    ));
    assert_eq!(
        folder.read("a.owx").await,
        formatted(&ontology(label)).await.0
    );
}

#[tokio::test]
async fn it_is_not_converted() {
    let folder = repository(&[("a.owx", &ontology(&below("A", "B")))]).await;
    for output in ["b.ttl", "b.ofn"] {
        let ran = folder.run(&["a.owx", "--output", output], "").await;
        assert_eq!(ran.code, 2);
        assert!(ran.errors.contains(
            "graphfmt formats OWL/XML, but cannot convert from or to it yet"
        ));
    }
}
