//! The local copies of JSON-LD contexts that `.namespaces` files name.

mod common;

use common::{Folder, Ran};

const NODES: &str = r#"[{"uri": "urn:n:b"}, {"uri": "urn:n:a"}]"#;
const SORTED: &str = "ab";
const KEPT: &str = "ba";
const NAMES: &str = r#"{"@context": {"uri": "@id", "g": "@graph"}}"#;

async fn repository(files: &[(&str, &str)]) -> Folder {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (name, text) in files {
        if let Some((parent, _)) = name.rsplit_once('/') {
            let parent = folder.path(parent);
            async_fs_io::ensure_dir(parent).await.unwrap();
        }
        folder.write(name, text).await;
    }
    folder
}

/// Format a document with this context, and give the order of its nodes.
async fn order(folder: &Folder, file: &str, context: &str) -> String {
    let text = format!(r#"{{"g": {NODES}, "@context": {context}}}"#);
    folder.write(file, &text).await;
    let Ran { code, errors, .. } = folder.run(&[file], "").await;
    assert_eq!((code, errors.as_str()), (0, ""), "{context}");
    let output = folder.read(file).await;
    let nodes = output.split("urn:n:").skip(1);
    nodes.filter_map(|it| it.chars().next()).collect()
}

#[tokio::test]
async fn a_local_copy_says_what_the_names_mean() {
    let folder = repository(&[
        (
            ".namespaces",
            "ex http://e.x/\n\
             @context https://e.x/names contexts/names 1.jsonld\n\
             @context https://e.x/none contexts/none.jsonld\n\
             @context https://e.x/other contexts/other.jsonld\n\
             @context https://e.x/dir/far contexts/far.jsonld\n\
             @context https://e.x/import contexts/import.jsonld\n\
             @context https://e.x/scoped contexts/scoped.jsonld\n\
             @context https://e.x/loop contexts/loop.jsonld\n",
        ),
        ("contexts/names 1.jsonld", NAMES),
        ("contexts/none.jsonld", r#"{"@context": {"name": "ex:name"}}"#),
        ("contexts/other.jsonld", r#"{"@context": {"g": "ex:g"}}"#),
        // An address in a copy is relative to that of the copy.
        ("contexts/far.jsonld", r#"{"@context": ["../names", "none"]}"#),
        (
            "contexts/import.jsonld",
            r#"{"x": 1, "@context": [{"g": "@graph", "@import": "names"}]}"#,
        ),
        (
            "contexts/scoped.jsonld",
            r#"{"@context": {"T": {"@id": "ex:T", "@context": {}}}}"#,
        ),
        (
            "contexts/loop.jsonld",
            r#"{"@context": ["loop", "loop", {"@import": "loop"}]}"#,
        ),
    ])
    .await;
    for (context, expected) in [
        (r#""https://e.x/names""#, SORTED),
        (r#"["https://e.x/names"]"#, SORTED),
        (
            r#"["https://e.x/names", {"name": "ex:n"}]"#,
            SORTED,
        ),
        (r#"["https://e.x/names", {"g": "ex:g"}]"#, KEPT),
        (r#"["https://e.x/names", {"uri": null}]"#, KEPT),
        (r#"["https://e.x/names", null]"#, KEPT),
        (
            r#"["https://e.x/names", "https://e.x/none"]"#,
            SORTED,
        ),
        (
            r#"["https://e.x/names", "https://e.x/other"]"#,
            KEPT,
        ),
        (
            r#"["https://e.x/other", "https://e.x/names"]"#,
            SORTED,
        ),
        // Nobody knows what this one says.
        (
            r#"["https://e.x/names", "https://e.x/unknown"]"#,
            KEPT,
        ),
        (
            r#"["https://e.x/unknown", "https://e.x/names"]"#,
            SORTED,
        ),
        (r#"["https://e.x/names", "names"]"#, KEPT),
        (r#"{"@import": "https://e.x/names"}"#, SORTED),
        // What the object itself says counts, wherever the import is.
        (
            r#"{"g": "ex:g", "@import": "https://e.x/names"}"#,
            KEPT,
        ),
        (
            r#"{"@import": "https://e.x/names", "g": "ex:g"}"#,
            KEPT,
        ),
        (r#"{"@import": "https://e.x/unknown"}"#, KEPT),
        (r#""https://e.x/dir/far""#, KEPT),
        (
            r#"["https://e.x/dir/far", "https://e.x/import"]"#,
            SORTED,
        ),
        (
            r#"["https://e.x/names", "https://e.x/scoped"]"#,
            KEPT,
        ),
        (
            r#"["https://e.x/names", "https://e.x/loop"]"#,
            KEPT,
        ),
        (
            r#"["https://e.x/loop", "https://e.x/names"]"#,
            SORTED,
        ),
    ] {
        let found = order(&folder, "a.jsonld", context).await;
        assert_eq!(found, expected, "{context}");
    }
}

#[tokio::test]
async fn the_nearest_file_counts() {
    let line = "@context https://e.x/c c.jsonld\n";
    let folder = repository(&[
        (".namespaces", line),
        ("c.jsonld", r#"{"@context": {}}"#),
        ("near/.namespaces", line),
        ("near/c.jsonld", NAMES),
        ("near/below/.namespaces", "ex http://e.x/\n"),
        ("other/.namespaces", "ex http://e.x/\n"),
    ])
    .await;
    let context = r#""https://e.x/c""#;
    for (file, expected) in [
        ("a.jsonld", KEPT),
        ("near/a.jsonld", SORTED),
        ("near/below/a.jsonld", SORTED),
        ("other/a.jsonld", KEPT),
    ] {
        let found = order(&folder, file, context).await;
        assert_eq!(found, expected, "{file}");
    }
}

#[tokio::test]
async fn a_copy_that_cannot_be_used_is_an_error() {
    let folder = repository(&[
        (
            ".namespaces",
            "@context urn:gone gone.jsonld\n@context urn:broken \
             broken.jsonld\n@context urn:json other.json\n@context urn:leads \
             leads.jsonld\n",
        ),
        ("broken.jsonld", "{\n  \"@context\": {,}\n}"),
        ("other.json", r#"{"a": {"@context": {}}}"#),
        ("leads.jsonld", r#"{"@context": "urn:json"}"#),
    ])
    .await;
    for (context, code, iri, reason) in [
        ("urn:gone", 5, "urn:gone", "gone.jsonld"),
        ("urn:broken", 3, "urn:broken", "broken.jsonld:2: "),
        (
            "urn:json",
            3,
            "urn:json",
            "other.json has no @context at its top\n",
        ),
        (
            "urn:leads",
            3,
            "urn:json",
            "other.json has no @context at its top\n",
        ),
    ] {
        let text = format!(r#"{{"b": 1, "@context": "{context}"}}"#);
        folder.write("a.jsonld", &text).await;
        let ran = folder.run(&["a.jsonld"], "").await;
        let start = format!(
            "a.jsonld: error: cannot use the local copy of the context \
             <{iri}>: "
        );
        assert_eq!(ran.code, code, "{}", ran.errors);
        assert!(ran.errors.starts_with(&start), "{}", ran.errors);
        assert!(ran.errors.contains(reason), "{}", ran.errors);
        assert_eq!(ran.errors.matches("cannot use").count(), 1);
        assert_eq!(folder.read("a.jsonld").await, text);
    }
    // Only a copy that the document needs is read.
    folder.write("a.jsonld", r#"{"@context": {}}"#).await;
    assert_eq!(folder.run(&["a.jsonld"], "").await.code, 0);
}

#[tokio::test]
async fn the_namespaces_command_keeps_the_lines() {
    let text = "@context https://e.x/c c.jsonld\nold http://old.x/\n";
    let folder = repository(&[(".namespaces", text)]).await;
    let ran = folder.run(&["namespaces", "--prune"], "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    let kept = folder.read(".namespaces").await;
    assert_eq!(kept, "@context https://e.x/c c.jsonld\n");
}
