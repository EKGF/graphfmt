//! The layout of JSON-LD, and what the command does with it.

mod common;

use {
    common::{Folder, Ran},
    rdf_jsonld_codec::{JsonLdReader, ReadOptions},
    std::{collections::BTreeSet, path::Path},
};

const INPUT: &[&str] = &["--syntax", "json-ld"];

async fn repository(files: &[(&str, &str)]) -> Folder {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (name, text) in files {
        folder.write(name, text).await;
    }
    folder
}

fn ran(code: i32, output: &str, errors: &str) -> Ran {
    Ran {
        code,
        output: output.to_owned(),
        errors: errors.to_owned(),
    }
}

/// Format `text`, and check that a second run changes nothing.
async fn formatted(text: &str) -> String {
    let folder = repository(&[]).await;
    let first = folder.run(INPUT, text).await;
    assert_eq!(
        (first.code, first.errors.as_str()),
        (0, ""),
        "{text}"
    );
    let again = folder.run(INPUT, &first.output).await;
    assert_eq!(again, first, "a second run changes it");
    first.output
}

/// The statements in `text`, which has no blank nodes.
async fn statements(text: &str) -> BTreeSet<String> {
    let scope = iri_rfc3987::Iri::parse("urn:test").unwrap();
    let options = ReadOptions::new(scope.into());
    let mut reader = JsonLdReader::new(text.as_bytes(), options).unwrap();
    let mut statements = BTreeSet::new();
    while let Some(quad) = reader.next_quad().await.unwrap() {
        statements.insert(format!("{quad:?}"));
    }
    statements
}

#[tokio::test]
async fn the_fixtures_have_their_layout() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/jsonld");
    for name in ["shop", "credential", "arrays", "expanded", "escapes"] {
        let name = format!("{name}.jsonld");
        let input = common::read(&root.join("in").join(&name)).await;
        let expected = common::read(&root.join("out").join(&name)).await;
        assert_eq!(formatted(&input).await, expected, "{name}");
    }
}

/// The order of the names in a JSON literal is not part of its value: its
/// canonical form sorts them.
#[tokio::test]
async fn a_json_literal_keeps_its_value() {
    let text = r#"{
        "@context": {"data": {"@id": "urn:data", "@type": "@json"}},
        "@id": "urn:a",
        "data": {"z": [3, 1, 2], "@graph": [{"@id": "b"}, {"@id": "a"}],
                 "@id": 1.50, "é": {"b": "\u2028", "a": null}}
    }"#;
    let output = formatted(text).await;
    let before = statements(text).await;
    assert_eq!(before.len(), 1);
    assert_eq!(statements(&output).await, before);
    let (first, second) = (
        output.find("\"b\" }").unwrap(),
        output.find("\"a\" }").unwrap(),
    );
    assert!(
        first < second,
        "its arrays keep their order: {output}"
    );
}

async fn order(text: &str) -> Vec<char> {
    let output = formatted(text).await;
    output
        .split("urn:n:")
        .skip(1)
        .map(|it| it.chars().next().unwrap())
        .collect()
}

#[tokio::test]
async fn nodes_are_sorted_by_the_names_that_the_context_gives() {
    let nodes = r#"[{"uri": "urn:n:b"}, {"uri": "urn:n:a"}]"#;
    let sorted = ['a', 'b'];
    let kept = ['b', 'a'];
    for (context, name, expected) in [
        (r#"{"uri": "@id"}"#, "@graph", sorted),
        (
            r#"{"uri": {"@id": "@id"}, "g": "@graph"}"#,
            "g",
            sorted,
        ),
        // Another document could give the names another meaning, but not what
        // comes after it.
        (
            r#"[{"uri": "@id"}, "https://e.x/c"]"#,
            "@graph",
            kept,
        ),
        (
            r#"["https://e.x/c", {"uri": "@id"}]"#,
            "@graph",
            sorted,
        ),
        (r#"[{"uri": "@id"}, null]"#, "@graph", kept),
        (
            r#"[{"uri": "@id"}, {"@import": "https://e.x/c"}]"#,
            "@graph",
            kept,
        ),
        (
            r#"[{"uri": "@id"}, {"uri": "urn:x"}]"#,
            "@graph",
            kept,
        ),
        (r#""https://e.x/c""#, "@graph", kept),
        (r#"{"uri": "@id"}"#, "other", kept),
    ] {
        for text in [
            format!(r#"{{"@context": {context}, "{name}": {nodes}}}"#),
            format!(r#"{{"{name}": {nodes}, "@context": {context}}}"#),
        ] {
            assert_eq!(order(&text).await, expected, "{text}");
        }
    }
    // The node has another meaning for the name.
    let nodes = r#"[{"uri": "urn:n:b", "@context": {"uri": null}},
                    {"uri": "urn:n:a"}]"#;
    let text =
        format!(r#"{{"@context": {{"uri": "@id"}}, "@graph": {nodes}}}"#);
    assert_eq!(order(&text).await, sorted);
}

/// Strings and names stay as they are written, but what they mean counts for
/// their order.
#[tokio::test]
async fn escapes_stay_and_values_are_sorted() {
    let text = r#"{"@graph": [
        {"p": "\u00e9 \u200b \u2028 \u007F \/ é ‍", "\u0040id": "urn:n:\u0062"},
        {"z": 1, "\u0061": 2, "@id": "urn:n:a"}
    ]}"#;
    let expected = r#"{
  "@graph": [
    {
      "@id": "urn:n:a",
      "\u0061": 2,
      "z": 1
    },
    {
      "\u0040id": "urn:n:\u0062",
      "p": "\u00e9 \u200b \u2028 \u007F \/ é ‍"
    }
  ]
}
"#;
    assert_eq!(formatted(text).await, expected);

    let twice = r#"{"@id": "urn:a", "b": 1, "\u0062": 2}"#;
    let folder = repository(&[("a.json", twice)]).await;
    let refused = folder.run(&["a.json"], "").await;
    let message =
        "a.json:1:26: error: the name \"b\" is twice in the same object\n";
    assert_eq!(refused, ran(3, "", message));
}

/// What nobody sees becomes a code, also in names and in the context. The
/// joiner in an emoji is needed, and stays.
#[tokio::test]
async fn invisible_characters_become_codes() {
    let text = "{\"@context\": {\"e\": \"urn:\u{200B}x:\"}, \"@id\": \
                \"urn:a\", \"e:p\\u200b\": \"a\u{2028}\u{202E}\u{7F}\u{FEFF} \
                \u{1F469}\u{200D}\u{1F373}\"}";
    let output = formatted(text).await;
    let expected = "{\n  \"@context\": {\n    \"e\": \"urn:\\u200Bx:\"\n  \
                    },\n  \"@id\": \"urn:a\",\n  \"e:p\\u200b\": \
                    \"a\\u2028\\u202E\\u007F\\uFEFF \
                    \u{1F469}\u{200D}\u{1F373}\"\n}\n";
    assert_eq!(output, expected);
}

/// Only the `@graph` of the document is a set for certain.
#[tokio::test]
async fn other_arrays_keep_their_order() {
    for text in [
        r#"[{"@id": "urn:n:b"}, {"@id": "urn:n:a"}]"#,
        r#"{"@id": "x", "p": [{"@id": "urn:n:b"}, {"@id": "urn:n:a"}]}"#,
        r#"{"@id": "x", "p": {"@list": [{"@id": "urn:n:b"}, {"@id": "urn:n:a"}]}}"#,
        r#"{"@id": "x", "p": {"@graph": [{"@id": "urn:n:b"}, {"@id": "urn:n:a"}]}}"#,
        r#"{"@type": ["urn:n:b", "urn:n:a"]}"#,
    ] {
        assert_eq!(order(text).await, ['b', 'a'], "{text}");
    }
}

#[tokio::test]
async fn the_command_formats_checks_and_copies() {
    let (messy, neat) = (
        r#"{"name": 1, "@id": "urn:a"}"#,
        "{\n  \"@id\": \"urn:a\",\n  \"name\": 1\n}\n",
    );
    let folder = repository(&[("a.jsonld", messy), ("b.json", messy)]).await;
    for name in ["a.jsonld", "b.json"] {
        let checked = folder.run(&["--check", name], "").await;
        assert_eq!((checked.code, checked.errors.as_str()), (1, ""));
        assert_eq!(folder.run(&[name], "").await, ran(0, "", ""));
        assert_eq!(folder.read(name).await, neat);
        assert_eq!(folder.run(&["--check", name], "").await.code, 0);
    }
    let copied = folder.run(&["a.jsonld", "--output", "c.jsonld"], "").await;
    assert_eq!(copied, ran(0, "", ""));
    assert_eq!(folder.read("c.jsonld").await, neat);
}

#[tokio::test]
async fn what_cannot_be_formatted_stays_as_it_was() {
    for (text, code, message) in [(
        "{\"@id\": \"urn:a\",\n  \"p\": 1,\n  \"p\": 2}",
        3,
        "a.json:3:3: error: the name \"p\" is twice in the same object\n",
    )] {
        let folder = repository(&[("a.json", text)]).await;
        let refused = folder.run(&["a.json"], "").await;
        assert_eq!(refused, ran(code, "", message));
        assert_eq!(folder.read("a.json").await, text);
    }
    let text = "{\n  // a comment\n  \"@id\": \"urn:a\"}";
    let folder = repository(&[("a.json", text)]).await;
    let refused = folder.run(&["a.json"], "").await;
    assert_eq!(refused.code, 3);
    assert!(
        refused.errors.starts_with("a.json:2:3: error: "),
        "{refused:?}"
    );
}

/// Its value is no part of the layout. Converting the file is an error, as
/// `tests/jsonld_convert.rs` shows.
#[tokio::test]
async fn a_language_tagged_string_without_a_language_stays_as_it_is() {
    let kind = "http://www.w3.org/1999/02/22-rdf-syntax-ns#langString";
    let text = format!(
        "{{\n  \"@id\": \"urn:a\",\n  \"urn:p\": {{\"@value\": \"cup\", \
         \"@type\": \"{kind}\"}}\n}}\n"
    );
    let once = formatted(&text).await;
    assert!(
        once.contains(kind) && once.contains("\"cup\""),
        "{once}"
    );
    assert_eq!(formatted(&once).await, once);
    let folder = repository(&[("a.jsonld", &once)]).await;
    assert_eq!(
        folder.run(&["--check", "a.jsonld"], "").await.code,
        0
    );
    let converted = folder.run(&["a.jsonld", "--output", "a.ttl"], "").await;
    assert_eq!(converted.code, 3);
    let message = "\"cup\" is a language-tagged string without a language";
    assert!(
        converted.errors.contains(message),
        "{converted:?}"
    );
}

/// Most `.json` files are not JSON-LD, and the order of their members can
/// matter to people.
#[tokio::test]
async fn other_json_is_never_touched() {
    let message = "error: this JSON does not look like JSON-LD: there is no \
                   @context, @id or other keyword at its top. If it is \
                   JSON-LD, add --syntax json-ld\n";
    for text in [
        r#"{"name": "left-pad", "@types/node": 1, "id": 2, "type": 3}"#,
        // XML and recordings as JSON.
        r#"{"note": {"b": 1, "@id": "5", "a": 2}}"#,
        r#"[[{"z": 1, "@id": "5"}]]"#,
        r#"{"z": "@context", "a": ["@id"]}"#,
        "{ }",
        "[2,1]",
        "\"@id\"",
    ] {
        let names = ["a.json", "b.jsonld", "c.json"];
        let files = names.map(|name| (name, text));
        let folder = repository(&files).await;
        for arguments in [&["a.json"][..], &["--check", "a.json"]] {
            let refused = folder.run(arguments, "").await;
            assert_eq!(
                refused,
                ran(3, "", &format!("a.json: {message}")),
                "{text}"
            );
        }
        assert_eq!(folder.read("a.json").await, text);

        // The person says that it is JSON-LD.
        assert_eq!(
            folder.run(&["b.jsonld"], "").await,
            ran(0, "", "")
        );
        let expected = folder.read("b.jsonld").await;
        let told = ["--syntax", "json-ld", "c.json"];
        assert_eq!(
            folder.run(&told, "").await,
            ran(0, "", ""),
            "{text}"
        );
        assert_eq!(folder.read("c.json").await, expected);
        assert_eq!(formatted(text).await, expected);
    }
}

#[tokio::test]
async fn a_json_file_with_a_keyword_at_its_top_is_json_ld() {
    for text in [
        r#"{"b": 1, "@context": {}}"#,
        r#"{"b": 1, "\u0040id": "urn:a"}"#,
        r#"{"b": 1, "@graph": []}"#,
        r#"[{"b": 1}, {"b": 1, "@type": "urn:t"}]"#,
    ] {
        let folder = repository(&[("a.json", text)]).await;
        assert_eq!(folder.run(&["a.json"], "").await, ran(0, "", ""));
        assert_eq!(folder.read("a.json").await, formatted(text).await);
    }
}

#[tokio::test]
async fn an_address_is_refused() {
    let folder = repository(&[("a.jsonld", "{\"@id\": \"urn:a\"}")]).await;
    let base = ["--base", "https://example.com/a", "a.jsonld"];
    let refused = folder.run(&base, "").await;
    assert_eq!(refused.code, 2, "{refused:?}");
}
