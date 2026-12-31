//! The layout of OWL/JSON, and what the command does with it.

mod common;

use {
    common::{Folder, Ran, random::Random},
    std::{collections::BTreeSet, path::Path},
};

const INPUT: &[&str] = &["--syntax", "owl-json"];
/// The header of a document with a line for each axiom.
const HEADER: &str = "{\"owlJson\":\"1\",\"prefixes\":{\"ex\":\"http://e.x/\
                      \"},\"ontology\":\"<http://e.x/o>\"}\n";

async fn run(options: &[&str], text: &str) -> Ran {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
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

/// Format `text`, which gives no message.
async fn quietly_formatted(text: &str) -> String {
    let (output, errors) = formatted(text).await;
    assert_eq!(errors, "", "{text}");
    output
}

/// The document of `lines` as one object.
fn pretty(lines: &str) -> String {
    let (header, axioms) = lines.split_once('\n').unwrap();
    let header = header.strip_suffix('}').unwrap();
    let axioms = axioms.trim_end().replace('\n', ",\n");
    format!("{header},\"axioms\":[{axioms}]}}\n")
}

/// `text` without white space.
fn joined(text: &str) -> String { text.split_whitespace().collect() }

#[tokio::test]
async fn the_fixture_has_its_layout() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/owl_json");
    let input = common::read(&root.join("in/shop.owj")).await;
    let expected = common::read(&root.join("out/shop.owj")).await;
    let output = quietly_formatted(&input).await;
    assert_eq!(output, expected, "{output}");
}

/// The order of the axioms, and the labels of individuals, make no difference.
/// A document with lines has the same order as one with an object.
#[tokio::test]
async fn one_ontology_has_one_document() {
    let mut lines = vec![
        r#"{"Class":"ex:Cup"}"#,
        r#"{"SubClassOf":["ex:Cup","ex:Pot"]}"#,
        r#"{"SubClassOf":["ex:Cup",{"ObjectUnionOf":["ex:Red","ex:Blue"]}]}"#,
        r#"{"ClassAssertion":["ex:Cup","_:a"]}"#,
        r#"{"ObjectPropertyAssertion":["ex:p","_:a","_:b"]}"#,
        r#"{"ObjectProperty":"ex:p"}"#,
    ];
    let document = |lines: &[&str]| format!("{HEADER}{}\n", lines.join("\n"));
    let expected = quietly_formatted(&document(&lines)).await;
    assert!(expected.starts_with(HEADER), "{expected}");
    assert!(!expected.contains("\n\n") && !expected.contains(": "));
    let object = quietly_formatted(&pretty(&expected)).await;
    assert!(object.contains("},\n\n    {"), "{object}");
    assert_eq!(joined(&object), joined(&pretty(&expected)));
    for seed in 0..5 {
        Random::new(seed).shuffle(&mut lines);
        let text = document(&lines)
            .replace("_:a", "_:z")
            .replace(r#""ex:Red","ex:Blue""#, r#""ex:Blue","ex:Red""#);
        assert_eq!(quietly_formatted(&text).await, expected);
        assert_eq!(quietly_formatted(&pretty(&text)).await, object);
    }
}

/// The names in each line, in their order. Declarations and other axioms have
/// the same ones in both syntaxes.
fn names(text: &str) -> Vec<Vec<String>> {
    let is_name = |it: char| it.is_alphanumeric() || ":_".contains(it);
    let names = |line: &str| {
        line.split(|it| !is_name(it))
            .filter(|it| it.starts_with("ex:") || it.starts_with("_:"))
            // The declaration of the prefix.
            .filter(|it| *it != "ex:")
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    text.lines()
        .map(names)
        .filter(|it| !it.is_empty())
        .collect()
}

#[tokio::test]
async fn the_order_and_the_labels_are_those_of_functional_syntax() {
    let functional = "Prefix(ex:=<http://e.x/>)\nOntology(<http://e.x/o>\n\
        ObjectPropertyAssertion(ex:p _:x _:y)\n\
        ClassAssertion(ex:Cup _:x)\n\
        DisjointClasses(ex:Pot ex:Cup)\n\
        Declaration(ObjectProperty(ex:p))\n\
        AnnotationAssertion(ex:note ex:Cup _:y)\n\
        SubClassOf(ex:Cup ObjectSomeValuesFrom(ex:p ex:Pot))\n\
        Declaration(Class(ex:Cup))\n)\n";
    let json = HEADER.to_owned() +
        "{\"Class\":\"ex:Cup\"}\n{\"SubClassOf\":[\"ex:Cup\",{\"\
         ObjectSomeValuesFrom\":[\"ex:p\",\"ex:Pot\"]}]}\n{\"\
         AnnotationAssertion\":[\"ex:note\",\"ex:Cup\",\"_:k\"]}\n{\"\
         ClassAssertion\":[\"ex:Cup\",\"_:l\"]}\n{\"DisjointClasses\":[\"ex:\
         Cup\",\"ex:Pot\"]}\n{\"ObjectProperty\":\"ex:p\"}\n{\"\
         ObjectPropertyAssertion\":[\"ex:p\",\"_:l\",\"_:k\"]}\n";
    let folder = Folder::new().await;
    let ran = folder
        .run(&["--syntax", "owl-functional"], functional)
        .await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    let expected = names(&ran.output);
    assert_eq!(expected.len(), 7, "{}", ran.output);
    let output = quietly_formatted(&json).await;
    assert_eq!(names(&output), expected, "{output}");
}

/// What the header says that is no part of an ontology in OWL 2.
#[tokio::test]
async fn the_locations_of_imports_stay_in_their_order() {
    let imports = |list: &str| {
        HEADER
            .replace("\"}\n", &format!("\",\"imports\":[{list}]}}\n"))
            .replace("\"prefixes\":{\"ex\":\"http://e.x/\"},", "")
    };
    let text = imports(
        "[\"<http://e.x/z>\",\"z.owj\",\"s3://files/z.owj\",\"a.owj\"],\
         \"<http://e.x/b>\"",
    );
    let expected = imports(
        "\"<http://e.x/b>\",[\"<http://e.x/z>\",\"z.owj\",\"s3://files/z.\
         owj\",\"a.owj\"]",
    );
    assert_eq!(quietly_formatted(&text).await, expected);

    // The second entry has one that the first one does not have.
    let twice = imports(
        "[\"<http://e.x/z>\",\"b.owj\",\"a.owj\"],\"<http://e.x/z>\",\
         [\"<http://e.x/z>\",\"a.owj\",\"c.owj\"]",
    );
    let (output, errors) = formatted(&twice).await;
    let once = "[\"<http://e.x/z>\",\"b.owj\",\"a.owj\",\"c.owj\"]";
    assert_eq!(output, imports(once));
    assert_eq!(
        errors,
        "<stdin>:1: note: 2 axioms, imports or annotations are already in the \
         file above, and are written once; this is the first\n"
    );
}

/// Those of OWL 2 are never declared. The addresses of the header are always
/// full.
#[tokio::test]
async fn only_the_prefixes_of_names_are_declared() {
    let text = "{\"owlJson\":\"1\",\"prefixes\":{\"xsd\":\"http://www.w3.org/\
                2001/XMLSchema#\",\"u\":\"http://unused.x/\",\"o\":\
                \"http://e.x/\"},\"ontology\":\"o:o\",\"version\":\"o:1\",\
                \"imports\":[\"o:i\"]}\n{\"DataPropertyAssertion\":\
                [\"<http://d.x/p>\",\"<http://d.x/a>\",{\"Literal\":[\"1\",\
                \"<http://www.w3.org/2001/XMLSchema#integer>\"]}]}\n";
    let (output, _) = formatted(text).await;
    let (header, axiom) = output.split_once('\n').unwrap();
    assert!(
        header.ends_with(
            "\"ontology\":\"<http://e.x/o>\",\"version\":\"<http://e.x/1>\",\
             \"imports\":[\"<http://e.x/i>\"]}"
        ),
        "{header}"
    );
    assert!(header.contains("\"http://d.x/\"}"), "{header}");
    for unused in ["XMLSchema", "unused", "\"o\""] {
        assert!(!header.contains(unused), "{header}");
    }
    assert!(
        axiom.contains("[\"1\",\"xsd:integer\"]"),
        "{axiom}"
    );
}

/// Nobody sees these characters, so they are written as codes. Others stay.
#[tokio::test]
async fn invisible_characters_become_codes() {
    let line = |text: &str| {
        format!(
            "{HEADER}{{\"AnnotationAssertion\":[\"ex:note\",\"ex:Cup\",{{\"\
             Literal\":[\"{text}\"]}}]}}\n"
        )
    };
    let text = line("a\u{200B}b\u{202E}c \u{E9} \\u00e9 \u{1F600} \\n");
    let output = quietly_formatted(&text).await;
    let expected = line("a\\u200bb\\u202ec \u{E9} \u{E9} \u{1F600} \\n");
    assert_eq!(output.to_lowercase(), expected.to_lowercase());
}

/// As in the other syntaxes of OWL 2.
#[tokio::test]
async fn what_can_be_left_out_is_left_out() {
    let line = |axiom: &str| format!("{HEADER}{axiom}\n");
    for (from, to) in [
        (
            "{\"AnnotationAssertion\":[\"ex:note\",\"ex:Cup\",{\"Literal\":[\"\
             red\",\"xsd:string\"]}]}",
            "{\"AnnotationAssertion\":[\"ex:note\",\"ex:Cup\",{\"Literal\":[\"\
             red\"]}]}",
        ),
        (
            "{\"SubClassOf\":[\"ex:Cup\",{\"ObjectMinCardinality\":[\"1\",\"\
             ex:p\",\"owl:Thing\"]}]}",
            "{\"SubClassOf\":[\"ex:Cup\",{\"ObjectMinCardinality\":[\"1\",\"\
             ex:p\"]}]}",
        ),
    ] {
        let (output, errors) = formatted(&line(from)).await;
        assert_eq!((output, errors.as_str()), (line(to), ""));
        let both = format!("{}{to}\n", line(from));
        let (output, errors) = formatted(&both).await;
        assert_eq!(output, line(to));
        assert_eq!(
            errors,
            "<stdin>:3: note: this is already in the file above, and is \
             written once\n"
        );
    }
}

#[tokio::test]
async fn a_long_value_is_opened_and_a_long_text_is_not() {
    let names: Vec<_> = (0..9).map(|it| format!("\"ex:Teapot{it}\"")).collect();
    let text = "tea ".repeat(50);
    let lines = format!(
        "{HEADER}{{\"DisjointClasses\":[{}]}}\n{{\"AnnotationAssertion\":[\"\
         ex:note\",\"ex:Cup\",{{\"Literal\":[\"{text}\"]}}]}}\n",
        names.join(",")
    );
    let output = quietly_formatted(&pretty(&lines)).await;
    let opened = format!(
        "    {{\"DisjointClasses\": [\n      {}\n    ]}}\n",
        names.join(",\n      ")
    );
    assert!(output.contains(&opened), "{output}");
    assert!(output.contains(&text), "{output}");
}

#[tokio::test]
async fn an_ontology_without_axioms_keeps_its_form() {
    for (text, expected) in [
        ("{\"owlJson\":\"1\"}\n", "{\"owlJson\":\"1\"}\n"),
        (
            "{\"owlJson\":\"1\",\"axioms\":[ ]}",
            "{\n  \"owlJson\": \"1\",\n  \"axioms\": []\n}\n",
        ),
    ] {
        assert_eq!(quietly_formatted(text).await, expected);
    }
}

#[tokio::test]
async fn windows_line_ends_become_others() {
    let line = "{\"Class\":\"ex:Cup\"}\n";
    for text in [
        format!("{HEADER}{line}"),
        pretty(&format!("{HEADER}{line}")),
    ] {
        let expected = quietly_formatted(&text).await;
        let windows = expected.replace('\n', "\r\n");
        assert_eq!(quietly_formatted(&windows).await, expected);
    }
}

/// The file stays as it was, and the message says where and why.
#[tokio::test]
async fn what_is_not_valid_is_refused() {
    let axiom = |text: &str| format!("{HEADER}{text}\n");
    let cup = "{\"Class\":\"ex:Cup\"}";
    for (text, code, message) in [
        (
            axiom("{\"Class\":\"x:Cup\"}"),
            3,
            "2:10: error: $.Class: prefix \"x\" is not declared (E11)",
        ),
        (
            axiom("{\"Klass\":\"ex:Cup\"}"),
            3,
            "2:2: error: unknown construct \"Klass\" (E06)",
        ),
        (
            axiom("{\"Class\":\"ex:Cup\",\"since\":\"2026\"}"),
            3,
            "2:19: error: member \"since\" is not allowed here (E05)",
        ),
        (
            axiom("{\"DLSafeRule\":[[],[]]}"),
            4,
            "2:2: error: rules (SWRL) are not supported yet, so the file \
             stays as it is",
        ),
        (
            HEADER.replace("\"1\",", "\"1\",\"extensions\":[\"graph\"],") +
                "{\"Class\":\"ex:Cup\",\"graph\":\"<http://e.x/g>\"}\n",
            4,
            "1:1: error: axioms in named graphs are not supported yet, so the \
             file stays as it is",
        ),
        (
            axiom(cup).trim_end().to_owned(),
            3,
            "the last line has no final line feed (E02)",
        ),
        (
            axiom("") + cup + "\n",
            3,
            "2:1: error: empty line (E15)",
        ),
        (String::new(), 3, "the document is empty (E01)"),
        (
            "{\"@context\":{}}\n".to_owned(),
            3,
            "the first object has no owlJson member (E01)",
        ),
    ] {
        let folder = Folder::new().await;
        folder.write("a.owjl", &text).await;
        let ran = folder.run(&["a.owjl"], "").await;
        assert_eq!(ran.code, code, "{text}{}", ran.errors);
        assert!(ran.errors.contains(message), "{}", ran.errors);
        assert_eq!(folder.read("a.owjl").await, text);
    }
}

/// An axiom that needs more stack than there may be is refused as well.
#[tokio::test]
async fn an_axiom_can_be_deep_but_not_too_deep() {
    let axiom = |depth: usize| {
        let open = "{\"ObjectComplementOf\":".repeat(depth);
        let close = "}".repeat(depth);
        format!(
            "{HEADER}{{\"SubClassOf\":[\"ex:Cup\",{open}\"ex:Pot\"{close}]}}\n"
        )
    };
    let text = axiom(200);
    assert_eq!(quietly_formatted(&text).await, text);
    assert_eq!(
        joined(&quietly_formatted(&pretty(&text)).await),
        joined(&pretty(&text))
    );
    for depth in [300, 100_000] {
        let ran = run(&[], &axiom(depth)).await;
        assert_eq!((ran.code, ran.output.as_str()), (6, ""));
        assert!(
            ran.errors.contains("nesting depth"),
            "{}",
            ran.errors
        );
        // Its place is as deep, and only the ends of that are written.
        assert!(ran.errors.contains(" ... "), "{}", ran.errors);
        assert!(ran.errors.len() < 400, "{}", ran.errors);
    }
}

/// JSON has no comments, and this syntax has no relative IRIs.
#[tokio::test]
async fn the_options_for_comments_change_nothing_and_a_base_is_refused() {
    let text = format!("{HEADER}{{\"Class\":\"ex:Cup\"}}\n");
    for option in ["--keep-comments", "--remove-comments"] {
        let ran = run(&[option], &text).await;
        assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
        assert_eq!(ran.output, text);
    }
    let ran = run(&["--base", "http://e.x/shop"], &text).await;
    assert_eq!((ran.code, ran.output.as_str()), (2, ""));
    assert!(
        ran.errors.contains("OWL/JSON files take no address"),
        "{}",
        ran.errors
    );
}

/// The names of the files tell the format, but not the form.
#[tokio::test]
async fn a_file_keeps_its_form_whatever_its_name() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let lines = format!("{HEADER}{{\"Class\":\"ex:Cup\"}}\n");
    let object = quietly_formatted(&pretty(&lines)).await;
    for (name, text) in [("a.owj", &lines), ("b.owjl", &object)] {
        folder.write(name, text).await;
        let ran = folder.run(&["--check", name], "").await;
        assert_eq!((ran.code, ran.errors.as_str()), (0, ""), "{name}");
    }
}

/// `graphfmt namespaces` looks into these files too.
#[tokio::test]
async fn the_namespaces_of_a_project_count() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let text = format!("{HEADER}{{\"Class\":\"ex:Cup\"}}\n");
    folder.write("a.owjl", &text).await;
    let ran = folder.run(&["namespaces"], "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    let table = folder.read(".namespaces").await;
    assert!(table.contains("ex http://e.x/"), "{table}");
    folder.write(".namespaces", "tea http://e.x/\n").await;
    let ran = folder.run(&["--override-prefixes", "a.owjl"], "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    let output = folder.read("a.owjl").await;
    assert!(
        output.contains("{\"Class\":\"tea:Cup\"}"),
        "{output}"
    );
}

#[tokio::test]
async fn it_is_not_converted() {
    let folder = Folder::new().await;
    folder.write("a.owj", &pretty(HEADER)).await;
    let before: BTreeSet<_> = folder.names().await.into_iter().collect();
    for output in ["b.ttl", "b.ofn", "b.jsonld"] {
        let ran = folder.run(&["a.owj", "--output", output], "").await;
        assert_eq!(ran.code, 2);
        assert!(ran.errors.contains(
            "graphfmt formats OWL/JSON, but cannot convert from or to it yet"
        ));
    }
    let after: BTreeSet<_> = folder.names().await.into_iter().collect();
    assert_eq!(after, before);
}
