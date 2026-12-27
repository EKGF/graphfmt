//! A context that comes after its graph is read first.

use {
    super::{
        super::tokens::Tokens,
        context_first::{ContextFirst, Move},
        outline::{LateContext, Outline},
        shared::Shared,
    },
    crate::{FormatBudget, formats::store::Store},
    rdf_jsonld_codec::{DecodeError, JsonToken},
    rdf_structural_model::DocumentPosition,
    tokio::io::{AsyncRead, AsyncReadExt},
};

async fn shared(text: &str) -> Shared {
    let scratch = std::env::temp_dir();
    let store = Store::filled(&scratch, text.as_bytes(), |error| {
        DecodeError::Io(error).into()
    });
    Shared::new(store.await.unwrap()).await.unwrap()
}

async fn outline(text: &str) -> Outline {
    let budget = FormatBudget::default();
    let tokens = Tokens::new(text.as_bytes(), &budget);
    Outline::read(tokens).await.unwrap()
}

/// What a document has at its top, and the place of each token.
async fn members(
    source: impl AsyncRead + Unpin,
) -> Vec<(String, Vec<(JsonToken, DocumentPosition)>)> {
    let budget = FormatBudget::default();
    let mut tokens = Tokens::new(source, &budget);
    let mut depth = 0;
    let mut members = vec![(String::new(), Vec::new())];
    while let Some(placed) = tokens.next().await.unwrap() {
        match &placed.token {
            JsonToken::StartObject | JsonToken::StartArray => depth += 1,
            JsonToken::End => depth -= 1,
            JsonToken::Name(name) if depth == 1 => {
                members.push((name.value().into_owned(), Vec::new()));
            },
            _ => {},
        }
        if depth > 0 {
            let member = members.last_mut().unwrap();
            member.1.push((placed.token, placed.start));
        }
    }
    members
}

#[tokio::test]
async fn an_outline_has_a_late_context() {
    let context = |front, start, next| {
        Outline {
            has_keyword: true,
            late:        Some(LateContext { front, start, next }),
        }
    };
    let none = |has_keyword| Outline { has_keyword, late: None };
    for (text, expected) in [
        (
            r#"{"@graph":[],"@context":{}}"#,
            context(1, 13, 26),
        ),
        (
            r#" {"a":{"@id":1},"@graph":[],"@context":{} , "b":1}"#,
            context(2, 28, 44),
        ),
        (r#"{"@context":{},"@graph":[]}"#, none(true)),
        // Then the order means something, or there is an error to tell.
        (
            r#"{"@graph":[],"@context":{},"@context":{}}"#,
            none(true),
        ),
        (r#"{"a":1,"@context":{}}"#, none(true)),
        (r#"{"a":{"@id":"b"}}"#, none(false)),
        (r#"[{"a":1},{"@id":"b"}]"#, none(true)),
        (r#"[{"a":{"@id":"b"}}]"#, none(false)),
        (r#"[["@id"]]"#, none(false)),
        ("1", none(false)),
    ] {
        assert_eq!(outline(text).await, expected, "{text}");
    }
}

/// The moved document has the same members, each token has the place that it
/// had, and nothing changes its line but the context.
#[tokio::test]
async fn a_moved_context_keeps_its_places() {
    let long = "long, ".repeat(30_000);
    for before in ["", "\"a\": [1, 2],\n", "\n\n\"a\" : {} , "] {
        for context in [
            "{}",
            "\"urn:x,y\"",
            "{\n\"a\": \"urn:a\",\r\n  \"b\":\n[1,\n2]\n}",
            "null ",
        ] {
            for after in ["", "\n", ", \"z\": 1", "\n,\n\"z\": {\"y\": 1}\n"] {
                for text in ["b", &long] {
                    let text = format!(
                        " \n{{{before}\"@graph\": [\"{text}\"\n]\n , \
                         \"@context\"\n:{context}{after}}}\n"
                    );
                    check_moved(&text).await;
                }
            }
        }
    }
}

async fn check_moved(text: &str) {
    let document = shared(text).await;
    let late = outline(text).await.late.unwrap();
    let moved = Move::read(&document, late).await.unwrap().unwrap();
    let read = |moved| {
        async {
            let source = document.read().await.unwrap();
            ContextFirst::new(source, moved)
        }
    };
    let mut same = String::new();
    let mut plain = read(None).await;
    plain.read_to_string(&mut same).await.unwrap();
    assert_eq!(same, text);

    let mut expected = members(text.as_bytes()).await;
    let first = expected.remove(0);
    let at = expected
        .iter()
        .position(|(it, _)| it == "@context")
        .unwrap();
    let context = expected.remove(at);
    expected.splice(0..0, [first, context]);
    let mut actual = members(read(Some(moved.clone())).await).await;
    for (name, tokens) in &mut actual {
        for (_, place) in tokens {
            let line = place.line();
            *place = moved.origin(*place);
            assert!(
                name == "@context" || place.line() == line,
                "{text}"
            );
        }
    }
    assert_eq!(actual, expected, "{text}");
}
