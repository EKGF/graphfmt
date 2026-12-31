//! What RDF/XML has no meaning for: it is refused, or a person is told.

mod common;

use {common::Folder, graphfmt::ExitCode};

/// A document with `body`, which starts at line 5.
fn document(attributes: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?>\n<rdf:RDF {attributes}\n    \
         xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"\n    \
         xmlns:its=\"http://www.w3.org/2005/11/its\" \
         xmlns:ex=\"http://e.x/\">\n{body}\n</rdf:RDF>\n"
    )
}

const VERSION: &str = "rdf:version=\"1.2\"";

const TRIPLE_TERM: &str = "<rdf:Description rdf:about=\"http://e.x/a\">\n  \
                           <ex:says rdf:parseType=\"Triple\">\n    \
                           <rdf:Description rdf:about=\"http://e.x/b\" \
                           ex:p=\"v\"/>\n  </ex:says>\n</rdf:Description>";

const DIRECTION: &str = "<rdf:Description rdf:about=\"http://e.x/a\">\n  \
                         <ex:name xml:lang=\"ar\" its:version=\"2.0\" \
                         its:dir=\"rtl\">x</ex:name>\n</rdf:Description>";

/// Three attributes that no statement has, and one statement for each.
const ATTRIBUTES: &str =
    "<rdf:Description rdf:about=\"http://e.x/a\">\n  <ex:n xml:lang=\"en\" \
     rdf:datatype=\"http://www.w3.org/2001/XMLSchema#integer\">1</ex:n>\n  \
     <ex:n xml:id=\"i\">b</ex:n>\n  <ex:n xml:lang=\"de\" \
     rdf:datatype=\"http://www.w3.org/2001/XMLSchema#integer\">2</ex:n>\n\
     </rdf:Description>";

/// Every way to read a document in a file.
const WAYS: [&[&str]; 5] =
    [&[], &["--check"], &["--remove-comments"], &["--fibo"], &[
        "--output", "b.ttl",
    ]];

async fn folder(text: &str) -> Folder {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("a.rdf", text).await;
    folder
}

#[tokio::test]
async fn parts_of_rdf_1_2_need_the_version() {
    for (body, place, part) in [
        (
            TRIPLE_TERM,
            "6:3",
            "a triple term (`rdf:parseType=\"Triple\"`)",
        ),
        (DIRECTION, "6:3", "a base direction (`its:dir`)"),
    ] {
        let text = document("", body);
        for way in WAYS {
            let folder = folder(&text).await;
            let names = folder.names().await;
            let ran = folder.run(&[way, &["a.rdf"]].concat(), "").await;
            assert_eq!(ran.code, ExitCode::Form as i32, "{way:?} {ran:?}");
            let expected = format!(
                "a.rdf:{place}: error: {part} has no meaning without \
                 {VERSION}, so it would be lost; add {VERSION} to rdf:RDF\n"
            );
            assert_eq!(ran.errors, expected, "{way:?}");
            assert_eq!(folder.read("a.rdf").await, text, "{way:?}");
            assert_eq!(folder.names().await, names, "{way:?}");
        }
    }
}

/// The advice in the message is right.
#[tokio::test]
async fn with_the_version_they_stay() {
    for (body, kept) in [
        (TRIPLE_TERM, "rdf:parseType=\"Triple\""),
        (DIRECTION, "its:dir=\"rtl\""),
    ] {
        let folder = folder(&document(VERSION, body)).await;
        let ran = folder.run(&["a.rdf"], "").await;
        assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
        let formatted = folder.read("a.rdf").await;
        assert!(formatted.contains(kept), "{formatted}");
        assert!(formatted.contains(VERSION), "{formatted}");
        assert_eq!(
            folder.run(&["--check", "a.rdf"], "").await.code,
            0
        );
    }
}

#[tokio::test]
async fn other_attributes_are_left_out_with_one_warning() {
    let expected = "a.rdf:6: warning: 3 attributes are left out, because the \
                    graph has no place for them; the first is \
                    `xml:lang=\"en\"` on a value with a datatype\n";
    for way in WAYS {
        let folder = folder(&document("", ATTRIBUTES)).await;
        let ran = folder.run(&[way, &["a.rdf"]].concat(), "").await;
        let code = i32::from(way == ["--check"]);
        assert_eq!(ran.code, code, "{way:?} {ran:?}");
        assert_eq!(ran.errors, expected, "{way:?}");
        // The new document has nothing more to leave out.
        if way.is_empty() || way == ["--fibo"] {
            let again = folder.run(&[way, &["a.rdf"]].concat(), "").await;
            assert_eq!((again.code, again.errors.as_str()), (0, ""));
        }
    }
}

#[tokio::test]
async fn each_attribute_has_its_name() {
    for (property, version, what) in [
        ("<ex:n xml:id=\"i\">b</ex:n>", "", "`xml:id`"),
        (
            "<ex:n its:version=\"2.0\" its:dir=\"rtl\">b</ex:n>",
            VERSION,
            "`its:dir=\"rtl\"` on a text without a language",
        ),
    ] {
        let body = format!(
            "<rdf:Description rdf:about=\"http://e.x/a\">\n  \
             {property}</rdf:Description>"
        );
        let folder = folder(&document(version, &body)).await;
        let ran = folder.run(&["a.rdf"], "").await;
        let expected = format!(
            "a.rdf:6: warning: {what} is left out, because the graph has no \
             place for it\n"
        );
        assert_eq!((ran.code, ran.errors), (0, expected));
    }
}

/// The reader keeps only some of what it leaves out between two statements, and
/// counts the rest.
#[tokio::test]
async fn many_between_two_statements_all_count() {
    let nodes = "<rdf:Description xml:id=\"i\"/>\n".repeat(300);
    let folder = folder(&document("", &nodes)).await;
    let ran = folder.run(&["a.rdf"], "").await;
    assert_eq!(ran.code, 0, "{ran:?}");
    let expected = "a.rdf:5: warning: 300 attributes are left out, ";
    assert!(ran.errors.starts_with(expected), "{ran:?}");
    let text = document("", &(nodes + TRIPLE_TERM));
    folder.write("a.rdf", &text).await;
    let ran = folder.run(&["a.rdf"], "").await;
    assert_eq!(ran.code, ExitCode::Form as i32, "{ran:?}");
    let expected = "a.rdf: error: a triple term ";
    assert!(ran.errors.starts_with(expected), "{ran:?}");
    assert_eq!(folder.read("a.rdf").await, text);
}
