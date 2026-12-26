//! The command line for web pages with RDFa.

mod common;

use common::Folder;

const PAGE: &str = r#"<!DOCTYPE html>
<!-- A comment of the page, not of the graph. -->
<html lang="en">
<head><title>Shop</title></head>
<body prefix="shop: http://example.com/shop#
              gr: http://purl.org/goodrelations/v1#">
<br>
<div about="http://example.com/shop#lamp" typeof="gr:Offering">
  <h1 property="gr:name">Desk lamp</h1>
  <p property="shop:stock" datatype="http://www.w3.org/2001/XMLSchema#integer"
     content="7">Seven left, <a href="/relative">see here</a>
  <div rel="shop:maker"><span property="gr:legalName" lang="">Ada &amp; Co</span></div>
</div>
</body>
</html>
"#;

const IN_TURTLE: &str = r#"PREFIX gr: <http://purl.org/goodrelations/v1#>
PREFIX shop: <http://example.com/shop#>

shop:lamp a gr:Offering ;
    shop:maker [ gr:legalName "Ada & Co" ] ;
    shop:stock 7 ;
    gr:name "Desk lamp"@en ;
.
"#;

const READ_ONLY: &str = "graphfmt can read HTML, but not write it; name a \
                         file of another format with --output, or the format \
                         with --to\n";

async fn folder(files: &[(&str, &str)]) -> Folder {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (name, text) in files {
        folder.write(name, text).await;
    }
    folder
}

#[tokio::test]
async fn a_page_becomes_a_graph() {
    let folder = folder(&[("shop.html", PAGE), ("shop.HTM", PAGE)]).await;
    for (name, output) in [("shop.html", "a.ttl"), ("shop.HTM", "b.ttl")] {
        let ran = folder.run(&[name, "--output", output], "").await;
        assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
        assert_eq!(folder.read(output).await, IN_TURTLE);
        assert_eq!(folder.read(name).await, PAGE);
    }
    let through = ["--syntax", "html", "--to", "turtle"];
    let ran = folder.run(&through, PAGE).await;
    assert_eq!(
        (ran.code, ran.output.as_str(), ran.errors.as_str()),
        (0, IN_TURTLE, "")
    );
    let check = ["--check", "shop.html", "--output", "a.ttl"];
    assert_eq!(folder.run(&check, "").await.code, 0);
    let ran = folder.run(&["shop.html", "--output", "a.rdf"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    folder.run(&["a.rdf", "--output", "c.ttl"], "").await;
    assert_eq!(folder.read("c.ttl").await, IN_TURTLE);
}

/// In XML an element can end in `/>`, which HTML does not know.
#[tokio::test]
async fn xhtml_is_read_as_xml() {
    const TEXT: &str = r#"<html xmlns="http://www.w3.org/1999/xhtml"
      xmlns:ex="http://example.com/#"><head><title/></head>
<body><div about="http://example.com/#a"/><p property="ex:p"
      about="http://example.com/#b">x</p></body></html>"#;
    let folder = folder(&[("a.xhtml", TEXT)]).await;
    let ran = folder.run(&["a.xhtml", "--output", "a.ttl"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    assert_eq!(
        folder.read("a.ttl").await,
        "PREFIX ex: <http://example.com/#>\n\nex:b\n    ex:p \"x\" ;\n.\n"
    );
    folder.write("b.xhtml", "<html><p></html>").await;
    let ran = folder.run(&["b.xhtml", "--output", "b.ttl"], "").await;
    assert_eq!(ran.code, 3, "{}", ran.errors);
    assert!(!folder.names().await.contains(&"b.ttl".to_owned()));
}

/// A page is never changed, and no other page is written.
#[tokio::test]
async fn a_page_is_not_formatted() {
    let folder = folder(&[("a.html", PAGE), ("a.ttl", IN_TURTLE)]).await;
    for (arguments, about) in [
        (&["a.html"][..], "a.html"),
        (&["--check", "a.html"], "a.html"),
        (&["--syntax", "html"], "<stdin>"),
        (&["a.html", "--output", "-"], "<stdout>"),
        (&["a.html", "--output", "b.html"], "b.html"),
        (&["a.ttl", "--output", "b.html"], "b.html"),
        (
            &["a.ttl", "--to", "html", "--output", "-"],
            "<stdout>",
        ),
    ] {
        let ran = folder.run(arguments, PAGE).await;
        assert_eq!(
            (ran.code, ran.output, ran.errors),
            (
                2,
                String::new(),
                format!("{about}: error: {READ_ONLY}")
            ),
            "{arguments:?}"
        );
    }
    assert_eq!(folder.read("a.html").await, PAGE);
    assert!(!folder.names().await.contains(&"b.html".to_owned()));
}

#[tokio::test]
async fn json_ld_and_a_page_without_statements_are_warnings() {
    const SCRIPT: &str =
        "<script type=\"application/ld+json\">{\"@id\":\"urn:a\"}</script>\n";
    let one = PAGE.replace("<br>\n", SCRIPT);
    let empty = format!("<title>x</title>\n<p>\n{SCRIPT}{SCRIPT}");
    let folder = folder(&[("one.html", &one), ("empty.html", &empty)]).await;
    let ran = folder.run(&["one.html", "--output", "one.ttl"], "").await;
    assert_eq!((ran.code, ran.output.as_str()), (0, ""));
    assert_eq!(
        ran.errors,
        "one.html:7: warning: the JSON-LD in this script is not read; \
         graphfmt reads only the RDFa of a page\n"
    );
    assert_eq!(folder.read("one.ttl").await, IN_TURTLE);
    let ran = folder
        .run(&["empty.html", "--output", "empty.ttl"], "")
        .await;
    assert_eq!((ran.code, ran.output.as_str()), (0, ""));
    assert_eq!(
        ran.errors,
        "empty.html: warning: the page has no statements in \
         RDFa\nempty.html:3: warning: the JSON-LD in 2 scripts is not read, \
         of which this is the first; graphfmt reads only the RDFa of a page\n"
    );
    assert_eq!(folder.read("empty.ttl").await, "");
}

/// A file does not tell where it was published.
#[tokio::test]
async fn a_relative_iri_needs_a_base_in_the_page() {
    let page = "<!DOCTYPE html>\n<title>x</title>\n\
                <p about=\"#a\" property=\"http://example.com/#p\">x</p>\n";
    let based = page.replace(
        "<title>",
        "<base href=\"http://example.com/page\"><title>",
    );
    let folder = folder(&[("a.html", page), ("b.html", &based)]).await;
    let ran = folder.run(&["a.html", "--output", "a.ttl"], "").await;
    assert_eq!((ran.code, ran.output.as_str()), (3, ""));
    assert!(
        ran.errors
            .starts_with("a.html:3:49: error: relative IRI <#a>"),
        "{}",
        ran.errors
    );
    assert!(!folder.names().await.contains(&"a.ttl".to_owned()));
    let ran = folder.run(&["b.html", "--output", "b.ttl"], "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    let output = folder.read("b.ttl").await;
    assert!(
        output.contains("http://example.com/page#"),
        "{output}"
    );
}
