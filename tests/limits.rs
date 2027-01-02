//! The command line for files that reach a limit: exit code 6, a message with
//! the place, and an unchanged file.

mod common;

use {common::Folder, std::fmt::Write as _};

const RDF: &str = "xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"";

/// A document in Turtle with `count` namespaces of 64 KiB, all in use.
fn long_namespaces(count: usize) -> String {
    let long = "n".repeat(64 * 1024);
    let mut text = String::new();
    for number in 0..count {
        writeln!(
            text,
            "@prefix p{number}: <http://e.x/{number}/{long}/> ."
        )
        .unwrap();
    }
    for number in 0..count {
        writeln!(text, "p{number}:s <urn:b> 1 .").unwrap();
    }
    text
}

/// A document type with a chain of entities, and a use of the last one.
fn long_chain(root: &str) -> (String, &'static str) {
    let mut text = format!("<!DOCTYPE {root} [\n<!ENTITY e0 \"x\">\n");
    for number in 1..40 {
        writeln!(text, "<!ENTITY e{number} \"&e{};\">", number - 1).unwrap();
    }
    text.push_str("]>\n");
    (text, "&e39;")
}

/// The command refuses `text` and says `reason`.
async fn is_refused(name: &str, text: &str, to: &[&str], reason: &str) {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write(name, text).await;
    let ran = folder.run(&[&[name], to].concat(), "").await;
    let start = ran.errors.chars().take(400).collect::<String>();
    assert_eq!(ran.code, 6, "{name}: {start}");
    assert!(start.starts_with(name), "{start}");
    assert!(start.contains(reason), "{start}");
    assert_eq!(ran.output, "");
    assert!(
        folder.read(name).await == text,
        "{name} is changed"
    );
    assert_eq!(folder.names().await, [".git", name]);
}

/// They may take 16 MiB together, as in RDF/XML.
#[tokio::test]
async fn the_namespaces_of_a_document_have_a_limit() {
    let reader = "error: prefixes and their namespaces exceed 16777216 bytes";
    // For Notation3, graphfmt counts them itself before the reader does.
    let survey =
        "error: the namespaces of the document take more than 16777216 bytes";
    let (written, refused) = (long_namespaces(80), long_namespaces(260));
    for (name, reason) in
        [("a.ttl", reader), ("a.trig", reader), ("a.n3", survey)]
    {
        is_refused(name, &refused, &[], reason).await;
        is_refused(name, &refused, &["--check"], reason).await;

        let folder = Folder::new().await;
        folder.write(".git", "").await;
        folder.write(name, &written).await;
        let ran = folder.run(&[name], "").await;
        assert_eq!((ran.code, ran.errors.as_str()), (0, ""), "{name}");
        let check = folder.run(&["--check", name], "").await;
        assert_eq!(check.code, 0, "{name}");
    }
}

/// Only a conversion reads the graph. The names count, also those of an object
/// at the top of the file.
#[tokio::test]
async fn a_node_in_json_ld_has_a_limit() {
    let mut text = String::from("{\"@id\": \"http://e.x/a\"");
    for number in 0..250_000 {
        write!(text, ",\n\"http://e.x/p{number:07}\": 1").unwrap();
    }
    text.push_str("}\n");
    let to = ["--to", "turtle", "--output", "-"];
    let reason = "item exceeds 16777216 bytes";
    is_refused("a.jsonld", &text, &to, reason).await;
}

/// Each term is defined with the next one.
#[tokio::test]
async fn a_chain_of_terms_in_json_ld_has_a_limit() {
    let mut text = String::from("{\"@context\": {\n");
    for number in 0..300 {
        writeln!(text, "\"t{number}\": \"t{}:a\",", number + 1).unwrap();
    }
    text.push_str("\"t300\": \"http://e.x/\"},\n");
    text.push_str("\"@id\": \"http://e.x/a\", \"t0\": 1}\n");
    let to = ["--to", "turtle", "--output", "-"];
    is_refused("a.jsonld", &text, &to, "more than 256 terms").await;
}

/// Each element outside another one in an XML literal declares its namespace,
/// so the literal is much longer than the file.
#[tokio::test]
async fn an_xml_literal_has_a_limit() {
    let long = "n".repeat(1024);
    let elements = "<x:a/>".repeat(17 * 1024);
    let text = format!(
        "<rdf:RDF {RDF} xmlns:e=\"http://e.x/\" xmlns:x=\"http://e.x/{long}\">\
         \n<rdf:Description rdf:about=\"http://e.x/a\">\
         <e:p rdf:parseType=\"Literal\">{elements}</e:p>\
         </rdf:Description></rdf:RDF>\n"
    );
    is_refused("a.rdf", &text, &[], "the text of the XML literal").await;
}

#[tokio::test]
async fn triple_terms_in_rdf_xml_have_a_limit() {
    let open = "<rdf:Description rdf:about=\"http://e.x/a\"><e:p \
                rdf:parseType=\"Triple\">";
    let close = "</e:p></rdf:Description>";
    let text = format!(
        "<rdf:RDF {RDF} xmlns:e=\"http://e.x/\" rdf:version=\"1.2\">{}\
         <rdf:Description rdf:about=\"http://e.x/a\"><e:p>1</e:p>\
         </rdf:Description>{}</rdf:RDF>\n",
        open.repeat(200),
        close.repeat(200)
    );
    is_refused(
        "a.rdf",
        &text,
        &[],
        "triple terms nest deeper than",
    )
    .await;
}

#[tokio::test]
async fn entities_in_a_page_have_a_limit() {
    let (doctype, entity) = long_chain("html");
    let page = format!(
        "{doctype}<html xmlns=\"http://www.w3.org/1999/xhtml\"><body>\
         <p about=\"http://e.x/a\" property=\"http://e.x/p\">{entity}</p>\
         </body></html>\n"
    );
    let to = ["--to", "turtle", "--output", "-"];
    is_refused("a.xhtml", &page, &to, "nest deeper than 16").await;
}

/// The declaration has to end within 1,024 bytes.
#[tokio::test]
async fn an_xml_declaration_has_a_limit() {
    let start = format!("<?xml version=\"1.0\"{}?>\n", " ".repeat(2_000));
    let reason = "the XML declaration is longer than 1024 bytes";
    let to = ["--to", "turtle", "--output", "-"];
    for (name, root, to) in [
        ("a.rdf", format!("<rdf:RDF {RDF}/>"), &[][..]),
        (
            "a.owx",
            "<Ontology xmlns=\"http://www.w3.org/2002/07/owl#\"/>".to_owned(),
            &[],
        ),
        (
            "a.xhtml",
            "<html xmlns=\"http://www.w3.org/1999/xhtml\"/>".to_owned(),
            &to,
        ),
    ] {
        is_refused(name, &format!("{start}{root}\n"), to, reason).await;
    }
}
