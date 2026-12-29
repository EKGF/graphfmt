use {
    super::{Opening, OwlFormat, Unclear},
    std::path::Path,
};

const XML: Result<OwlFormat, Unclear> = Ok(OwlFormat::RdfXml);
const FUNCTIONAL: Result<OwlFormat, Unclear> = Ok(OwlFormat::Functional);
const TURTLE: Result<OwlFormat, Unclear> = Ok(OwlFormat::Turtle);

#[test]
fn only_some_names_do_not_tell() {
    for (path, counts) in [
        ("a.owl", true),
        ("a.b/C.OWL", true),
        ("a.owx", true),
        ("a.rdf", false),
        ("a.ofn", false),
        ("owl", false),
        (".owl", false),
    ] {
        assert_eq!(
            Opening::counts_for(Path::new(path)),
            counts,
            "{path}"
        );
    }
}

#[test]
fn the_start_tells_the_format() {
    for (start, syntax) in [
        ("<?xml version=\"1.0\"?>", XML),
        ("<!DOCTYPE rdf:RDF [", XML),
        ("<!-- a shop -->\n<rdf:RDF", XML),
        ("<rdf:RDF xmlns:rdf=\"", XML),
        ("<rdf:RDF\n    xmlns=\"", XML),
        ("Prefix(:=<http://e.x/>)", FUNCTIONAL),
        ("Prefix ( ex:=<http://e.x/>)", FUNCTIONAL),
        ("Ontology(<http://e.x/>", FUNCTIONAL),
        ("Ontology #a\n(", FUNCTIONAL),
        ("@prefix ex: <http://e.x/> .", TURTLE),
        ("@base <http://e.x/> .", TURTLE),
        ("PREFIX ex: <http://e.x/>", TURTLE),
        ("Prefix : <http://e.x/>", TURTLE),
        ("base<http://e.x/>", TURTLE),
        ("VERSION \"1.2\"", TURTLE),
        ("<http://e.x/o> a <http://e.x/Shop> .", TURTLE),
        ("<> a <http://e.x/Shop> .", TURTLE),
        ("<<( <a> <b> <c> )>>", TURTLE),
        ("_:shop <http://e.x/p> 1 .", TURTLE),
        ("[] <http://e.x/p> 1 .", TURTLE),
        ("(1 2) <http://e.x/p> 1 .", TURTLE),
    ] {
        for before in ["", "\u{FEFF}", "\n \t\r\n"] {
            let text = format!("{before}{start}");
            let found = Opening::new(text.as_bytes()).format();
            assert_eq!(found, syntax, "{text:?}");
        }
        if syntax != XML {
            let text = format!("\u{FEFF}# <rdf:RDF >\r\n\n#\n {start}");
            let found = Opening::new(text.as_bytes()).format();
            assert_eq!(found, syntax, "{text:?}");
        }
    }
}

/// With and without a byte order mark, in both byte orders.
fn in_utf_16(text: &str) -> [Vec<u8>; 4] {
    let marked = format!("\u{FEFF}{text}");
    [
        text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
        marked.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        marked.encode_utf16().flat_map(u16::to_be_bytes).collect(),
    ]
}

#[test]
fn only_xml_can_be_in_utf_16() {
    let start =
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n<!-- \u{e9} -->\n";
    for (text, expected) in [
        (format!("{start}<r:RDF xmlns:r=\"{RDF}\">"), XML),
        (format!("<r:RDF xmlns:r=\"{RDF}\">"), XML),
        (
            format!("{start}<Ontology xmlns=\"{OWL}\">"),
            Ok(OwlFormat::OwlXml),
        ),
        (
            format!("<Ontology xmlns=\"{OWL}\">"),
            Ok(OwlFormat::OwlXml),
        ),
        (
            "# \u{e9}\nPrefix(:=<urn:e:>)".to_owned(),
            Err(Unclear::Utf16(OwlFormat::Functional)),
        ),
        (
            "@prefix : <urn:e:> .".to_owned(),
            Err(Unclear::Utf16(OwlFormat::Turtle)),
        ),
        (
            "Ontology: <urn:o>".to_owned(),
            Err(Unclear::Utf16(OwlFormat::Manchester)),
        ),
        ("{}".to_owned(), Err(Unclear::Unknown)),
    ] {
        for bytes in in_utf_16(&text) {
            assert_eq!(Opening::new(&bytes).format(), expected, "{text}");
        }
    }
    // The first element counts in the same number of bytes.
    let blanks = " ".repeat(Opening::LIMIT / 2);
    let text = format!("<!--{blanks}--><Ontology xmlns=\"{OWL}\">");
    for bytes in in_utf_16(&text) {
        assert_eq!(Opening::new(&bytes).format(), XML);
    }
}

/// Whether `rdf:RDF` is the first element, in every encoding.
#[test]
fn only_rdf_xml_is_not_owl_xml() {
    for (text, expected) in [
        ("<rdf:RDF xmlns:rdf=\"urn:r\">", true),
        (
            "<?xml version=\"1.0\"?>\n<!-- a -->\n<RDF xmlns=\"urn:r\">",
            true,
        ),
        (
            "<!DOCTYPE rdf:RDF [<!ENTITY a \"b\">]>\n<rdf:RDF a=\"b\">",
            true,
        ),
        ("<Ontology ontologyIRI=\"urn:o\">", false),
        ("<Ontology xmlns:rdf=\"urn:r\"><rdf:RDF>", false),
        ("@prefix rdf: <urn:r> .", false),
        ("<rdf:RDF", false),
        ("", false),
    ] {
        assert_eq!(Opening::new(text.as_bytes()).is_rdf(), expected);
        for bytes in in_utf_16(text) {
            assert_eq!(Opening::new(&bytes).is_rdf(), expected, "{text}");
        }
    }
}

#[test]
fn the_first_word_tells_manchester_syntax() {
    for start in ["Prefix: ex: <urn:e:>", "# a\nOntology: <urn:o>"] {
        let found = Opening::new(start.as_bytes()).format();
        assert_eq!(found, Ok(OwlFormat::Manchester), "{start}");
    }
}

const OWL_XML: Result<OwlFormat, Unclear> = Ok(OwlFormat::OwlXml);
const OWL: &str = "http://www.w3.org/2002/07/owl#";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";

/// RDF/XML and OWL/XML can both start with an `Ontology` of OWL.
#[test]
fn the_first_element_tells_the_format_of_xml() {
    let owl = format!("xmlns=\"{OWL}\"");
    let both = format!("{owl} xmlns:rdf=\"{RDF}\"");
    let doctype = "<!DOCTYPE Ontology [\n  <!ENTITY a \"urn:a>\" >\n]>";
    for (text, expected) in [
        // An attribute in the namespace of RDF, whatever its prefix.
        (format!("<Ontology {both} rdf:about=\"\">"), XML),
        (format!("<Ontology rdf:ID=\"o\" {both}/>"), XML),
        (
            format!(
                "<o:Ontology xmlns:o='{OWL}' xmlns:r = '{RDF}' r:nodeID='o'>"
            ),
            XML,
        ),
        // A declaration alone says nothing, and nor does another namespace.
        (
            format!("<Ontology {both}><Prefix name=\"\"/>"),
            OWL_XML,
        ),
        (
            format!("<Ontology {owl} xmlns:rdf=\"urn:x\" rdf:about=\"\">"),
            OWL_XML,
        ),
        // An attribute of OWL/XML.
        (
            format!("<Ontology {both}\n    ontologyIRI=\"urn:o\"><a/>"),
            OWL_XML,
        ),
        (
            format!("<Ontology {both} versionIRI='urn:o>'>"),
            OWL_XML,
        ),
        // The first child.
        (format!("<Ontology {both}>\n<imports rdf:"), XML),
        (
            format!("<o:Ontology xmlns:o='{OWL}'><!-- <B/> --><rdf:type "),
            XML,
        ),
        (format!("<Ontology {both}><Import>"), OWL_XML),
        (
            format!("<o:Ontology xmlns:o='{OWL}'>\n<o:Declaration>"),
            OWL_XML,
        ),
        // Nothing tells.
        (format!("<Ontology {owl}/>"), OWL_XML),
        (format!("<Ontology {owl}></Ontology>"), OWL_XML),
        // What comes before it does not matter.
        (
            format!(
                "<?xml version=\"1.0\"?>\n<!-- <a> -->\n{doctype}\n<Ontology \
                 {owl}>"
            ),
            OWL_XML,
        ),
        (
            format!("<!DOCTYPE a><o:Ontology xmlns:o=\"{OWL}\">"),
            OWL_XML,
        ),
        // It is another element, or there is none.
        (format!("<Ontology xmlns:owl=\"{OWL}\">"), XML),
        (format!("<Class {owl}>"), XML),
        ("<Ontology xmlns=\"http://e.x/\">".to_owned(), XML),
        (format!("<?xml?>{doctype}"), XML),
        (format!("<Ontology {owl}"), XML),
    ] {
        let found = Opening::new(text.as_bytes()).format();
        assert_eq!(found, expected, "{text}");
    }
}

#[test]
fn what_fits_nothing_has_no_format() {
    for text in [
        "",
        "# nothing here",
        "Prefix",
        "prefix(ex:=<http://e.x/>)",
        "SubClassOf(ex:A ex:B)",
        "{\"@id\": \"http://e.x/\"}",
        "format-version: 1.2",
        "< rdf:RDF>",
        "<http://e.x/",
        "ex:shop a ex:Shop .",
    ] {
        let found = Opening::new(text.as_bytes()).format();
        assert_eq!(found, Err(Unclear::Unknown), "{text:?}");
    }
}

/// A start that is read from a file is the same as that of a whole text.
#[tokio::test]
async fn the_limit_is_the_same_for_a_file_and_a_text() {
    for (blanks, syntax) in [
        (Opening::LIMIT - 1, Err(Unclear::Unknown)),
        (Opening::LIMIT - 9, FUNCTIONAL),
    ] {
        let text = " ".repeat(blanks) + "Ontology(<http://e.x/>)";
        let start = Opening::read(&mut text.as_bytes()).await.unwrap();
        assert_eq!(start.len(), Opening::LIMIT);
        assert_eq!(Opening::new(&start).format(), syntax);
        assert_eq!(Opening::new(text.as_bytes()).format(), syntax);
    }
}
