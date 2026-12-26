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

/// As most shops and hotels write it.
const TOURS: &str = r#"<!DOCTYPE html>
<html lang="en">
<head><title>Tours</title><link rel="stylesheet" href="/site.css"></head>
<body>
<h1>Our tours</h1>
<div vocab="https://schema.org/" typeof="Product">
  <img property="image" src="tour.jpg" alt="">
  <span property="name">City walk</span>
  <a property="url" href="/tours/7">More</a>
</div>
</body>
</html>
"#;

const TOURS_IN_TURTLE: &str = r#"PREFIX city: <https://tours.example/city/>
PREFIX rdfa: <http://www.w3.org/ns/rdfa#>
PREFIX schema-https: <https://schema.org/>

city:list
    rdfa:usesVocabulary <https://schema.org/> ;
.

[] a schema-https:Product ;
    schema-https:image city:tour.jpg ;
    schema-https:name "City walk"@en ;
    schema-https:url <https://tours.example/tours/7> ;
.
"#;

const ADD_BASE: &str =
    "if you know it, add --base, as in --base https://example.com/page\n";

/// A file does not tell where it was published.
#[tokio::test]
async fn an_ordinary_page_needs_its_address() {
    let folder = folder(&[("a.html", TOURS)]).await;
    let ran = folder.run(&["a.html", "--output", "a.ttl"], "").await;
    assert_eq!(
        (ran.code, ran.output, ran.errors),
        (
            3,
            String::new(),
            format!(
                "a.html:6:1: error: the page says something about itself here \
                 (a `vocab` does so too), and its address on the web is not \
                 known; {ADD_BASE}"
            )
        )
    );
    assert!(!folder.names().await.contains(&"a.ttl".to_owned()));
    let address = "https://tours.example/city/list#top";
    let with_base = ["a.html", "--base", address, "--output", "a.ttl"];
    let ran = folder.run(&with_base, "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    let expected = TOURS_IN_TURTLE;
    assert_eq!(folder.read("a.ttl").await, expected);
    let through =
        ["--syntax", "html", "--to", "turtle", "--base", address, "-"];
    let ran = folder.run(&through, TOURS).await;
    assert_eq!((ran.code, ran.output.as_str()), (0, expected));
}

/// The base in the page wins, and can be relative to the address.
#[tokio::test]
async fn the_page_can_have_a_base_of_its_own() {
    let page = "<!DOCTYPE html>\n<title>x</title>\n\
                <p about=\"b\" property=\"http://example.com/#p\">x</p>\n";
    let with = |base: &str| {
        page.replace(
            "<title>",
            &format!("<base href=\"{base}\"><title>"),
        )
    };
    let folder = folder(&[
        ("a.html", page),
        ("absolute.html", &with("http://own.example/d/")),
        ("relative.html", &with("sub/")),
    ])
    .await;
    let ran = folder.run(&["a.html", "--output", "a.ttl"], "").await;
    assert_eq!((ran.code, ran.output.as_str()), (3, ""));
    assert_eq!(
        ran.errors,
        format!(
            "a.html:3:48: error: \"b\" is only a part of an address, and the \
             address of the page on the web is not known; {ADD_BASE}"
        )
    );
    let base = ["--base", "http://given.example/c/page"];
    for (name, base, subject) in [
        ("a.html", &base[..], "http://given.example/c/b"),
        ("absolute.html", &[], "http://own.example/d/b"),
        ("absolute.html", &base, "http://own.example/d/b"),
        (
            "relative.html",
            &base,
            "http://given.example/c/sub/b",
        ),
    ] {
        let mut arguments = vec![name, "--to", "rdf-xml", "--output", "-"];
        arguments.extend(base);
        let ran = folder.run(&arguments, "").await;
        assert_eq!(ran.code, 0, "{name}: {}", ran.errors);
        let subject = format!("rdf:about=\"{subject}\"");
        assert!(
            ran.output.contains(&subject),
            "{name}: {}",
            ran.output
        );
    }
}

#[tokio::test]
async fn a_base_is_for_one_page() {
    const RDF: &str =
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"/>";
    let folder =
        folder(&[("a.html", PAGE), ("a.ttl", IN_TURTLE), ("a.rdf", RDF)]).await;
    let base = "https://example.com/page";
    for (name, format) in [("a.ttl", "Turtle"), ("a.rdf", "RDF/XML")] {
        let ran = folder.run(&["--base", base, name], "").await;
        assert_eq!((ran.code, ran.output.as_str()), (2, ""));
        assert_eq!(
            ran.errors,
            format!(
                "{name}: error: --base is the address of a web page; relative \
                 IRIs in {format} stay as they are\n"
            )
        );
    }
    let several = ["--base", base, "a.html", "b.html"];
    let ran = folder.run(&several, "").await;
    assert_eq!(ran.code, 2);
    assert!(
        ran.errors.contains("--base is the address of one page"),
        "{}",
        ran.errors
    );
    let ran = folder.run(&["--base", "page.html", "a.html"], "").await;
    assert_eq!(ran.code, 2);
    assert!(
        ran.errors.contains("this is not an absolute IRI"),
        "{}",
        ran.errors
    );
}
