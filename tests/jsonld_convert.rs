//! Converts JSON-LD to the other formats.

mod common;

use {
    common::{Folder, Ran, turtle::Graph},
    graphfmt::Syntax,
};

const SHOP: &str = r#"{
  "@context": {
    "@vocab": "http://e.x/shop#",
    "shop": "http://e.x/shop#",
    "xsd": "http://www.w3.org/2001/XMLSchema#",
    "price": { "@type": "xsd:decimal" },
    "parts": { "@container": "@list" }
  },
  "@graph": [
    {
      "@id": "shop:cup",
      "@type": "Product",
      "name": { "@value": "kop", "@language": "nl" },
      "price": "40.50",
      "parts": ["ear", { "@id": "shop:saucer" }],
      "maker": { "name": "Ada" }
    }
  ]
}
"#;

async fn repository(files: &[(&str, &str)]) -> Folder {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (name, text) in files {
        folder.write(name, text).await;
    }
    folder
}

/// Convert `text` to Turtle.
async fn turtle(text: &str, more: &[&str]) -> Ran {
    let folder = repository(&[("a.jsonld", text)]).await;
    let mut arguments = vec!["a.jsonld", "--output", "a.ttl"];
    arguments.extend(more);
    let mut ran = folder.run(&arguments, "").await;
    // The source stays as it is.
    assert_eq!(folder.read("a.jsonld").await, text);
    let has_output = folder.names().await.contains(&"a.ttl".to_owned());
    assert_eq!(has_output, ran.code == 0, "{ran:?}");
    if has_output {
        ran.output = folder.read("a.ttl").await;
    }
    ran
}

#[track_caller]
fn check_error(ran: &Ran, code: i32, line: u64, part: &str) {
    assert_eq!(ran.code, code, "{ran:?}");
    let place = format!("a.jsonld:{line}:");
    assert!(ran.errors.starts_with(&place), "{ran:?}");
    assert!(ran.errors.contains(part), "{ran:?}");
}

#[tokio::test]
async fn a_document_becomes_turtle() {
    let ran = turtle(SHOP, &[]).await;
    let expected = r#"PREFIX shop: <http://e.x/shop#>

shop:cup a shop:Product ;
    shop:maker [ shop:name "Ada" ] ;
    shop:name "kop"@nl ;
    shop:parts ( "ear" shop:saucer ) ;
    shop:price 40.50 ;
.
"#;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    assert_eq!(ran.output, expected);
}

#[tokio::test]
async fn every_format_has_the_same_graph() {
    let folder = repository(&[("a.jsonld", SHOP)]).await;
    let mut graphs = Vec::new();
    for (name, syntax) in [
        ("a.ttl", Syntax::Turtle),
        ("a.trig", Syntax::TriG),
        ("a.nt", Syntax::NTriples),
        ("a.nq", Syntax::NQuads),
        ("a.rdf", Syntax::RdfXml),
    ] {
        let ran = folder.run(&["a.jsonld", "-o", name], "").await;
        assert_eq!(ran.code, 0, "{name}: {}", ran.errors);
        let graph = Graph::read_as(&folder.read(name).await, syntax).await;
        assert_eq!(graph.len(), 10, "{name}");
        graphs.push(graph.fingerprint());
        // The new file is in the layout of its format.
        let check = folder.run(&["--check", name], "").await;
        assert_eq!(
            (check.code, check.output.as_str()),
            (0, ""),
            "{name}"
        );
    }
    assert!(graphs.windows(2).all(|two| two[0] == two[1]));
}

#[tokio::test]
async fn a_named_graph_needs_a_format_that_has_them() {
    let text = r#"{
  "@context": {"p": "http://e.x/p"},
  "@id": "http://e.x/g",
  "@graph": [{"@id": "http://e.x/a", "p": {"@id": "_:n"}}],
  "p": {"@id": "_:n"}
}"#;
    let folder = repository(&[("a.jsonld", text)]).await;
    let ran = folder.run(&["a.jsonld", "-o", "a.nq"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    let quads = folder.read("a.nq").await;
    assert_eq!(quads.lines().count(), 2, "{quads}");
    let in_graph = quads.lines().filter(|it| it.ends_with("<http://e.x/g> ."));
    assert_eq!(in_graph.count(), 1, "{quads}");
    // Both name the same node.
    assert_eq!(quads.matches("_:").count(), 2, "{quads}");
    let ran = turtle(text, &[]).await;
    assert_eq!(ran.code, 4);
    assert!(
        ran.errors.contains("has the graph <http://e.x/g>"),
        "{ran:?}"
    );
}

#[tokio::test]
async fn what_the_context_does_not_know_is_named() {
    let text = r#"{
  "@context": {"name": "http://e.x/name", "note": null},
  "@id": "http://e.x/a",
  "note": "is no data",
  "nmae": 1,
  "name": {"@id": "http://e.x/b", "prise": 1, "nmae": 2}
}"#;
    let ran = turtle(text, &[]).await;
    check_error(
        &ran,
        4,
        5,
        r#"gives no meaning to "nmae" and "prise","#,
    );
    // Without them it works, and `null` is the way to leave one out.
    let text = text.replace("nmae", "name").replace("prise", "note");
    let text = text.replace("  \"name\": 1,\n", "");
    let ran = turtle(&text, &[]).await;
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(!ran.output.contains("no data"), "{}", ran.output);
}

#[tokio::test]
async fn an_error_tells_where_it_is() {
    let of = |rest: &str| {
        format!("{{\n\"@context\": {{\"p\": \"http://e.x/p\"}},\n{rest}\n}}")
    };
    for (rest, code, line, part) in [
        (
            "\"@id\": \"urn:a\",\n\"p\": 1,\n\"p\": 2",
            3,
            5,
            "\"p\" is twice",
        ),
        (
            "\"@id\": \"urn:a\",\n\"p\": {\"@value\": \"a\", \"@language\": \
             \"a b\"}",
            3,
            4,
            "\"a b\" is not a valid language tag",
        ),
        (
            "\"@id\": \"urn:a\",\n\"p\": {\"@value\": \"cup\", \"@type\": \
             \"http://www.w3.org/1999/02/22-rdf-syntax-ns#langString\"}",
            3,
            4,
            "\"cup\" is a language-tagged string without a language",
        ),
        (
            "\"@id\": \"urn:a\",\n\"p\": {\"@value\": \"cup\", \"@type\": \
             \"http://www.w3.org/1999/02/22-rdf-syntax-ns#dirLangString\"}",
            3,
            4,
            "\"cup\" is a language-tagged string without a language",
        ),
        (
            "\"p\": [1,\n{\"@id\": \"urn:a b\"}]",
            3,
            4,
            "\"urn:a b\" is not a valid IRI",
        ),
        (
            "\"@id\": \"urn:a\",\n\"p\": {\"@value\": 1, \"@id\": \"urn:b\"}",
            3,
            4,
            "invalid value object",
        ),
        (
            "\"@id\": \"urn:a\",\n\"p\": tru",
            3,
            4,
            "not JSON",
        ),
        (
            "\"@id\": \"urn:a\",\n\"_:q\": 1",
            4,
            4,
            "a blank node used as a predicate",
        ),
        (
            "\"@id\": \"urn:a\",\n\"p\":\n{\"@triple\": {\"@id\": \"urn:a\", \
             \"p\": 1}}",
            4,
            5,
            "\"@triple\" is a keyword",
        ),
        (
            "\"@id\": \"urn:a\",\n\"@graph\": []",
            4,
            4,
            "without statements",
        ),
    ] {
        check_error(&turtle(&of(rest), &[]).await, code, line, part);
    }
}

#[tokio::test]
async fn a_relative_iri_needs_an_address() {
    let text = r#"{
  "@context": {"p": "http://e.x/p"},
  "@id": "cup",
  "p": 1
}"#;
    check_error(&turtle(text, &[]).await, 3, 3, "add --base");
    let base = ["--base", "http://e.x/shop/all"];
    let ran = turtle(text, &base).await;
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(
        ran.output.contains("<http://e.x/shop/>"),
        "{}",
        ran.output
    );
    // The address in the document wins.
    let text = text.replace("{\"p\"", "{\"@base\": \"http://e.x/own/\", \"p\"");
    let ran = turtle(&text, &base).await;
    assert!(
        ran.output.contains("<http://e.x/own/>"),
        "{ran:?}"
    );
}

#[tokio::test]
async fn a_context_comes_from_a_local_copy() {
    let folder = repository(&[
        (
            ".namespaces",
            "@context https://e.x/v1 v1.json\n\
             @context https://e.x/bad bad.json\n\
             @context https://e.x/term term.json\n\
             @context https://e.x/names names.json\n",
        ),
        ("v1.json", r#"{"@context": ["names", {"q": "p:q"}]}"#),
        ("names.json", r#"{"@context": {"p": "http://e.x/p#"}}"#),
        ("bad.json", "{\"@context\":\n{,}}"),
        ("term.json", r#"{"@context": {"x": "no-iri"}}"#),
        (
            "a.jsonld",
            r#"{"@context": "https://e.x/v1", "@id": "urn:a", "q": 1}"#,
        ),
    ])
    .await;
    let ran = folder.run(&["a.jsonld", "-o", "a.ttl"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    let expected = "PREFIX p: <http://e.x/p#>\n\n<urn:a>\n    p:q 1 ;\n.\n";
    assert_eq!(folder.read("a.ttl").await, expected);
    for (iri, part) in [
        (
            "https://e.x/gone/v2.jsonld",
            "graphfmt does not fetch it; save it as a file, and name that in \
             a .namespaces file, as in: @context https://e.x/gone/v2.jsonld \
             contexts/v2.jsonld",
        ),
        ("https://e.x/bad", "bad.json:2: the input is not JSON"),
        ("https://e.x/term", "invalid IRI mapping: x"),
    ] {
        let text = format!(
            "{{\"@id\": \"urn:a\",\n\"p\": \"{iri}\",\n\
             \"@context\": [{{\"p\": \"urn:p\"}},\n\"{iri}\"]}}"
        );
        folder.write("b.jsonld", &text).await;
        let ran = folder.run(&["b.jsonld", "-o", "b.ttl"], "").await;
        assert_eq!(ran.code, 3, "{ran:?}");
        let line = if part.starts_with("invalid") { 3 } else { 4 };
        let place = format!("b.jsonld:{line}:");
        assert!(ran.errors.starts_with(&place), "{ran:?}");
        assert!(ran.errors.contains(part), "{ran:?}");
    }
}

#[tokio::test]
async fn indexes_are_told_in_one_note() {
    let text = r#"{
  "@context": {"p": {"@id": "urn:p", "@container": "@index"}},
  "@id": "urn:a",
  "p": {"one": 1,
        "two": 2}
}"#;
    let ran = turtle(text, &[]).await;
    assert_eq!(ran.code, 0);
    assert!(
        ran.output.contains("<urn:p> 1 , 2 ;"),
        "{}",
        ran.output
    );
    let expected = "a.jsonld:4: note: 2 indexes are left out, of which this \
                    is the first, because they are no part of the graph\n";
    assert_eq!(ran.errors, expected);
}

#[tokio::test]
async fn a_name_can_say_that_json_is_no_json_ld() {
    let package = r#"{"name": "a", "version": "1"}"#;
    let folder = repository(&[
        ("package.json", package),
        ("a.json", r#"{"@id": "urn:a", "urn:p": 1}"#),
    ])
    .await;
    let ran = folder.run(&["package.json", "-o", "b.ttl"], "").await;
    assert_ne!(ran.code, 0);
    assert!(ran.errors.contains("--syntax json-ld"), "{ran:?}");
    let ran = folder.run(&["a.json", "-o", "a.ttl"], "").await;
    assert_eq!(ran.code, 0, "{ran:?}");
    let arguments = ["--syntax", "json-ld", "package.json", "-o", "b.ttl"];
    let ran = folder.run(&arguments, "").await;
    assert_eq!(ran.code, 4, "{ran:?}");
    assert!(
        ran.errors.contains(r#""name" and "version""#),
        "{ran:?}"
    );
}

/// The graph is longer than what is read at once, and the context comes after
/// it.
#[tokio::test]
async fn a_context_after_a_long_graph_is_found() {
    let nodes = |count: usize| {
        let padding = "x".repeat(1000);
        let node = |id| {
            format!("{{\"@id\": \"e:n{id}\", \"label\": \"{padding}\"}},\n")
        };
        (0..count).map(node).collect::<String>()
    };
    let text = |last: &str| {
        format!(
            "{{\"@graph\": [\n{}{last}\n],\n\"@context\": {{\n\
             \"e\": \"http://e.x/\",\n\"label\": \"e:label\"}}}}\n",
            nodes(20_000)
        )
    };
    let ran = turtle(&text(r#"{"@id": "e:z", "label": 1}"#), &[]).await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    assert_eq!(ran.output.matches("e:label").count(), 20_001);
    // The lines are still those of the document.
    let ran = turtle(&text(r#"{"@id": "e:z", "lable": 1}"#), &[]).await;
    check_error(&ran, 4, 20_002, "\"lable\"");
    let ran = turtle(&text(r#"{"@id": "e z", "label": 1}"#), &[]).await;
    check_error(&ran, 3, 20_002, "\"e z\"");
}

#[tokio::test]
async fn one_long_node_reaches_the_limit() {
    let value = format!("\"{}\",\n", "x".repeat(1_000_000));
    let text = format!(
        "{{\n\"@context\": {{\"p\": \"urn:p\"}},\n\"@id\": \"urn:a\",\n\"p\": \
         [{}1]}}\n",
        value.repeat(18)
    );
    let ran = turtle(&text, &[]).await;
    assert_eq!(ran.code, 6, "{ran:?}");
    assert!(ran.errors.starts_with("a.jsonld:"), "{ran:?}");
    assert!(ran.errors.contains("16777216"), "{ran:?}");
}
