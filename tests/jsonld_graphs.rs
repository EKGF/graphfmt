//! What a message about a named graph in JSON-LD tells.

mod common;

use {common::Folder, graphfmt::ExitCode};

/// What is reported when `text` has to become Turtle.
async fn refused(text: &str) -> String {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("a.jsonld", text).await;
    let ran = folder.run(&["a.jsonld", "-o", "a.ttl"], "").await;
    assert_eq!(ran.code, ExitCode::Form as i32, "{ran:?}");
    assert!(!folder.names().await.contains(&"a.ttl".to_owned()));
    ran.errors
}

/// A person finds the graph in the document.
#[tokio::test]
async fn a_message_has_the_label_that_the_document_has() {
    for (id, name) in [
        (r#""@id": "_:x","#, "the graph _:x"),
        // Turtle cannot write these labels.
        (r#""@id": "_:a:b","#, "the graph _:a:b"),
        (r#""@id": "_:_-0","#, "the graph _:_-0"),
        ("", "a named graph without a name of its own"),
    ] {
        let text = format!(
            r#"{{
  "@context": {{"p": "http://e.x/p"}},
  "@id": "http://e.x/a",
  "p": {{
    {id} "@graph": [{{"@id": "http://e.x/b", "p": 1}}]
  }}
}}"#
        );
        let place = if id.is_empty() { ":4:8" } else { "" };
        let expected = format!(
            "a.jsonld{place}: error: the document has {name}, and Turtle has \
             no named graphs\n"
        );
        assert_eq!(refused(&text).await, expected);
    }
}

/// The place is told only if no other object can be the graph.
#[tokio::test]
async fn a_graph_without_a_name_has_a_place_if_it_is_certain() {
    let graph = r#"{"@graph": [{"@id": "http://e.x/b", "p": 1}]}"#;
    let context = r#""@context": {"p": "http://e.x/p"}"#;
    for (text, place) in [
        // The document itself is the graph if it says more.
        (
            format!(
                r#"{{{context}, "p": 1, "@graph": [{{"@id": "http://e.x/b", "p": 1}}]}}"#
            ),
            Some("1:1"),
        ),
        // The outer `@graph` is the default graph.
        (
            format!("{{{context},\n\"@graph\": [\n{graph}]}}"),
            Some("3:1"),
        ),
        (
            format!("{{{context},\n\"@graph\": [\n{graph},\n{graph}]}}"),
            None,
        ),
        (
            String::from(
                r#"{"@context": {"p": "http://e.x/p", "g": "@graph"},
"p": {"g": [{"@id": "http://e.x/b", "p": 1}]}}"#,
            ),
            None,
        ),
        (
            String::from(
                r#"{"@context": {"p": "http://e.x/p",
"q": {"@id": "http://e.x/q", "@container": "@graph"}},
"q": {"@id": "http://e.x/b", "p": 1}}"#,
            ),
            None,
        ),
    ] {
        let place = place.map_or(String::new(), |it| format!(":{it}"));
        let expected = format!(
            "a.jsonld{place}: error: the document has a named graph without a \
             name of its own, and Turtle has no named graphs\n"
        );
        assert_eq!(refused(&text).await, expected, "{text}");
    }
}
