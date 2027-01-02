//! `graphfmt lsp`, spoken to as an editor does.
#![cfg(feature = "lsp")]

mod common;

use {
    common::{
        Folder,
        Ran,
        editor::{Editor, Units},
    },
    serde_json::{Value, json},
    std::{fmt::Write as _, path::Path, time::Duration},
};

const TURTLE: &str = include_str!("fixtures/form1/in/design.ttl");
const TURTLE_FORMATTED: &str = include_str!("fixtures/form1/out/design.ttl");
const JSON_LD: &str = r#"{"@id": "http://e.x/a#a",
"http://e.x/a#b": 1, "@index": "1"}"#;
const RELATIVE_JSON: &str = r#"{"@id": "a", "http://e.x/a#b": 1}"#;
const TURTLE_IN_XML: &str = include_str!("fixtures/convert/shop.rdf");
const RELATIVE_XML: &str = r#"<rdf:RDF xmlns:e="http://e.x/"
    xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="a" e:p="1"/></rdf:RDF>
"#;
const UNTITLED: &str = "untitled:Untitled-1";

fn uri(folder: &Folder, name: &str) -> String {
    let path = folder.path(name).to_str().unwrap().replace('\\', "/");
    format!("file:///{}", path.trim_start_matches('/'))
}

/// Statements that take a while to sort.
fn long_document(count: usize) -> String {
    let mut text = String::from("@prefix ex: <http://e.x/> .\n");
    for number in 0..count {
        writeln!(
            text,
            "ex:s{number} ex:b ex:o{number} ; ex:a \"x\" ."
        )
        .unwrap();
    }
    text
}

/// Whether the editor marks what the command says about an invalid document,
/// at the same place, and nothing in a document that the command can format.
/// If graphfmt only has no way to format it, the document is valid.
fn marks_agree(errors: &[Value], text: &str, ran: &Ran, units: Units) {
    match ran.code {
        0 => assert_eq!(errors, [Value::Null; 0], "{text}"),
        3 => {
            let [error] = errors else {
                panic!("{errors:?} are not {}", ran.errors);
            };
            let (line, column) = units.place(text, &error["range"]["start"]);
            let place = format!(":{line}:{column}: error: ");
            assert!(
                ran.errors.contains(&place),
                "{error}: {}",
                ran.errors
            );
        },
        _ => {},
    }
}

/// The document in the editor becomes what the command makes of the file, or
/// it stays as it is if the command refuses the file.
async fn agrees(
    editor: &mut Editor,
    folder: &Folder,
    (name, text): (&str, &str),
    flags: &[&str],
    units: Units,
) {
    let uri = uri(folder, name);
    editor.open(&uri, "xml", text).await;
    let errors = editor.errors(&uri, 1).await;
    let edits = editor.format(&uri).await;
    // Only now, so that the text can only come from the editor.
    folder.write(name, text).await;
    let ran = folder.run(&[flags, &[name]].concat(), "").await;
    marks_agree(&errors, text, &ran, units);
    let is_formatted = match edits {
        Ok(edits) => {
            assert_eq!(ran.code, 0, "{name}: {}", ran.errors);
            let formatted = folder.read(name).await;
            assert_eq!(units.apply(text, &edits), formatted, "{name}");
            let whole = json!([{ "text": formatted }]);
            editor.change(&uri, 2, whole).await;
            assert_eq!(editor.format(&uri).await, Ok(vec![]), "{name}");
            true
        },
        Err(error) => {
            assert!(ran.code >= 3, "{name}: {error}");
            assert_eq!(error["code"], -32803, "{name}: {error}");
            false
        },
    };
    let shown = editor.texts("window/showMessage");
    assert_eq!(
        shown.is_empty(),
        is_formatted,
        "{name}: {shown:?}"
    );
    editor.sent.clear();
    let document = json!({ "textDocument": { "uri": uri } });
    editor.tell("textDocument/didClose", document).await;
}

async fn all_agree(root: &str, settings: Value, flags: &[&str], units: Units) {
    let folder = Folder::new().await;
    let mut editor = Editor::start(&folder, settings, units).await;
    let expected = match units {
        Units::Utf8 => "utf-8",
        Units::Utf16 => "utf-16",
    };
    assert_eq!(
        editor.is["capabilities"]["positionEncoding"],
        expected
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(root);
    let mut entries = async_fs_io::DirectoryReader::open(&root).await.unwrap();
    let mut count = 0;
    while let Some(entry) = entries.next().await.unwrap() {
        let name = entry.name().to_str().unwrap();
        let text = common::read(&root.join(name)).await;
        let document = (name, text.as_str());
        agrees(&mut editor, &folder, document, flags, units).await;
        count += 1;
    }
    assert!(count > 4);
    editor.quit().await;
}

/// A dataset, lines, and errors in both.
#[tokio::test]
async fn datasets_and_lines_are_what_the_command_makes() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let mut editor = Editor::plain(&folder).await;
    for file in [
        (
            "a.trig",
            include_str!("fixtures/form1/in/graphs.trig"),
        ),
        (
            "a.nq",
            include_str!("fixtures/form1/in/orders.nq"),
        ),
        (
            "a.nt",
            "<urn:b> <urn:p> \"1\" .\n<urn:a>  <urn:p> _:b . # one\n",
        ),
        ("b.trig", "GRAPH <urn:g> { <urn:a> }"),
        (
            "b.nq",
            "<urn:a> <urn:b> <urn:c> <urn:d> <urn:e> .\n",
        ),
        (
            "b.nt",
            "<urn:a> <urn:b> <urn:c> .\n<urn:a> <urn:b> 1 .\n",
        ),
    ] {
        agrees(&mut editor, &folder, file, &[], Units::Utf16).await;
    }
    editor.quit().await;
}

#[tokio::test]
async fn it_agrees_with_the_command_in_form_1() {
    let root = "tests/fixtures/form1/in";
    all_agree(root, Value::Null, &[], Units::Utf16).await;
    all_agree(root, json!({}), &[], Units::Utf8).await;
}

#[tokio::test]
async fn it_agrees_with_the_command_for_notation3() {
    let root = "tests/fixtures/n3/in";
    all_agree(root, Value::Null, &[], Units::Utf16).await;
    let all = json!({ "comments": "remove", "overridePrefixes": true });
    let flags = ["--remove-comments", "--override-prefixes"];
    all_agree(root, all, &flags, Units::Utf8).await;
}

#[tokio::test]
async fn it_agrees_with_the_command_for_json_ld() {
    let root = "tests/fixtures/jsonld/in";
    all_agree(root, Value::Null, &[], Units::Utf16).await;
}

#[tokio::test]
async fn it_agrees_with_the_command_for_rdf_xml() {
    let root = "tests/fixtures/in";
    all_agree(root, Value::Null, &[], Units::Utf16).await;
    let fibo = json!({ "layout": "fibo" });
    all_agree(root, fibo, &["--fibo"], Units::Utf16).await;
}

/// Those that can be formatted, and others.
const ONTOLOGIES: [(&str, &str); 24] = [
    (
        "a.ofn",
        include_str!("fixtures/functional/in/shop.ofn"),
    ),
    (
        "b.ofn",
        include_str!("fixtures/functional/in/owl_api.ofn"),
    ),
    (
        "c.ofn",
        "# \u{1F600}\nOntology(<http://e.x/o>\n\
         SubClassOf(<http://e.x/\u{E9}> <http://e.x/A>) # \u{1F601}\n)",
    ),
    (
        "d.ofn",
        "Ontology(\nSubClassOf(<http://e.x/A> \u{1F600}))",
    ),
    (
        "e.ofn",
        "Ontology(\nDLSafeRule(Body() Head())\n)\n",
    ),
    ("f.ofn", ""),
    (
        "a.owx",
        include_str!("fixtures/owl_xml/in/shop.owx"),
    ),
    (
        "b.owx",
        "<!-- \u{1F600} -->\n<Ontology \
         xmlns='http://www.w3.org/2002/07/owl#'>\n\
         <Declaration><Class IRI='http://e.x/\u{E9}'/></Declaration> \
         <!-- \u{1F601} --></Ontology>",
    ),
    (
        "c.owx",
        "<Ontology xmlns='http://www.w3.org/2002/07/owl#'>\n\
         <!-- \u{1F600} --><Teapot/></Ontology>",
    ),
    (
        "d.owx",
        "<Ontology xmlns='http://www.w3.org/2002/07/owl#'>\n\
         <Declaration><Class IRI='#A'/></Declaration></Ontology>",
    ),
    (
        "e.owx",
        "<Ontology xmlns='http://www.w3.org/2002/07/owl#' \
         xml:base='http://e.x/o#'>\n\
         <Declaration><Class IRI='A'/></Declaration></Ontology>",
    ),
    (
        "f.owx",
        "<?page a?>\n<Ontology \
         xmlns='http://www.w3.org/2002/07/owl#'/>",
    ),
    (
        "a.omn",
        include_str!("fixtures/owl_manchester/in/shop.omn"),
    ),
    (
        "b.omn",
        "# \u{1F600}\nOntology: <http://e.x/o>\nClass: \
         <http://e.x/\u{E9}> # \u{1F601}\n    SubClassOf: \
         <http://e.x/A>\n",
    ),
    (
        "c.omn",
        "Ontology:\nClass: <http://e.x/A>\n    # \u{1F600}\n    \
         SubClassOf: \u{1F600}",
    ),
    (
        "d.omn",
        "Ontology:\nClass: <http://e.x/A>\n    SubClassOf: \
         <http://e.x/p> some <http://e.x/A>",
    ),
    ("e.omn", "Ontology:\nRule: <http://e.x/A>(?x) ->"),
    ("f.omn", ""),
    (
        "a.owj",
        include_str!("fixtures/owl_json/in/shop.owj"),
    ),
    (
        "b.owjl",
        "{\"owlJson\":\"1\"}\n\
         {\"Class\":\"<http://e.x/\u{1F600}>\"}\n\
         {\"Class\":\"<http://e.x/\u{E9}>\"}\n",
    ),
    (
        "c.owj",
        "{\"owlJson\": \"1\", \"axioms\": [\n\
         {\"\u{1F600}\": \"<http://e.x/A>\"}]}",
    ),
    (
        "d.owjl",
        "{\"owlJson\":\"1\"}\n{\"DLSafeRule\":[]}\n",
    ),
    (
        "e.owjl",
        "{\"owlJson\":\"1\",\"extensions\":[\"graph\"]}\n",
    ),
    ("f.owj", ""),
];

/// The prefixes, comments, errors and refusals.
#[tokio::test]
async fn it_agrees_with_the_command_for_ontologies() {
    let all = json!({ "comments": "remove", "overridePrefixes": true });
    let flags = ["--remove-comments", "--override-prefixes"];
    for (settings, flags, units) in [
        (Value::Null, &[][..], Units::Utf16),
        (all, &flags, Units::Utf8),
        (
            json!({ "comments": "keep" }),
            &["--keep-comments"],
            Units::Utf16,
        ),
    ] {
        let folder = Folder::new().await;
        folder.write(".git", "").await;
        let table = "store http://example.com/shop#\n";
        folder.write(".namespaces", table).await;
        let mut editor = Editor::start(&folder, settings, units).await;
        for file in ONTOLOGIES {
            agrees(&mut editor, &folder, file, flags, units).await;
        }
        editor.quit().await;
    }
}

/// The content of an `.owl` file tells its format, here as there.
#[tokio::test]
async fn it_agrees_with_the_command_about_owl_files() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let mut editor = Editor::plain(&folder).await;
    let functional = include_str!("fixtures/functional/in/owl_api.ofn");
    for (name, text) in [
        ("a.owl", TURTLE),
        ("b.owl", TURTLE_IN_XML),
        ("c.owl", functional),
        ("d.owl", "# a shop\n\n[] a <urn:Shop> ."),
        ("e.owl", "[] a <urn:Shop>"),
        ("f.owl", "Ontology("),
        ("g.owl", "Ontology: <http://e.x/o>"),
        ("h.owl", ""),
        (
            "i.owl",
            "<Ontology xmlns='http://www.w3.org/2002/07/owl#'/>",
        ),
        ("j.owx", TURTLE_IN_XML),
        ("k.owx", TURTLE),
        (
            "l.owl",
            include_str!("fixtures/owl_manchester/in/shop.omn"),
        ),
    ] {
        let file = (name, text);
        agrees(&mut editor, &folder, file, &[], Units::Utf16).await;
    }
    // A document that is open is offered every format but its own.
    let uri = uri(&folder, "a.owl");
    editor.open(&uri, "xml", TURTLE).await;
    let params = json!({ "uri": uri, "languageId": "xml" });
    let targets = editor.ask("graphfmt/targets", params).await.unwrap();
    let targets = targets.as_array().unwrap().iter();
    let names: Vec<_> = targets.map(|it| it["syntax"].as_str()).collect();
    assert!(names.contains(&Some("rdf-xml")), "{names:?}");
    assert!(!names.contains(&Some("turtle")), "{names:?}");
    editor.quit().await;
}

#[tokio::test]
async fn it_agrees_with_the_command_about_what_is_refused() {
    let root = "tests/fixtures/refused";
    all_agree(root, Value::Null, &[], Units::Utf16).await;
    let fibo = json!({ "layout": "fibo" });
    all_agree(root, fibo, &["--fibo"], Units::Utf16).await;
}

#[tokio::test]
async fn it_agrees_with_the_command_about_what_is_invalid() {
    let root = "tests/fixtures/invalid";
    all_agree(root, Value::Null, &[], Units::Utf16).await;
    all_agree(root, Value::Null, &[], Units::Utf8).await;
}

#[tokio::test]
async fn it_agrees_with_the_command_for_all_settings() {
    let root = "tests/fixtures/form1/in";
    for (settings, flag) in [
        (json!({ "comments": "keep" }), "--keep-comments"),
        (
            json!({ "comments": "remove" }),
            "--remove-comments",
        ),
        (
            json!({ "overridePrefixes": true }),
            "--override-prefixes",
        ),
    ] {
        all_agree(root, settings, &[flag], Units::Utf16).await;
    }
}

#[tokio::test]
async fn it_agrees_with_the_command_about_characters_and_line_ends() {
    let lines = "@prefix ex: <http://e.x/> .\n# \u{1F600} remark \
                 \u{1F601}\nex:b ex:p \"\u{1F600}\u{E9}\" ,   \
                 \"\"\"\u{1F600}\n\u{1F601}\"\"\" .\nex:a   ex:p \
                 \"\u{1F600}\"   .   # \u{1F601}\n";
    let xml = include_str!("fixtures/in/lists.rdf");
    for units in [Units::Utf8, Units::Utf16] {
        let folder = Folder::new().await;
        let mut editor = Editor::start(&folder, Value::Null, units).await;
        for (extension, text) in [("ttl", lines), ("rdf", xml)] {
            for (number, text) in [
                text.to_owned(),
                text.trim_end().to_owned(),
                text.replace('\n', "\r\n"),
                text.trim_end().replace('\n', "\r\n"),
                format!("\u{FEFF}{text}"),
                format!("\u{FEFF}{}", text.replace('\n', "\r\n")),
            ]
            .iter()
            .enumerate()
            {
                let name = format!("{number}.{extension}");
                let document = (name.as_str(), text.as_str());
                agrees(&mut editor, &folder, document, &[], units).await;
            }
        }
        editor.quit().await;
    }
}

#[tokio::test]
async fn edits_are_small() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let text = TURTLE_FORMATTED.replacen(" ;\n", "   ;\n", 1);
    editor.open(UNTITLED, "turtle", &text).await;
    let edits = editor.format(UNTITLED).await.unwrap();
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert_eq!(edits[0]["newText"], "");
    let range = &edits[0]["range"];
    assert_eq!(range["start"]["line"], range["end"]["line"]);
    assert_eq!(
        Units::Utf16.apply(&text, &edits),
        TURTLE_FORMATTED
    );
    editor.quit().await;
}

#[tokio::test]
async fn a_formatted_document_has_no_edits_but_one_with_other_line_ends_has() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    editor.open(UNTITLED, "turtle", TURTLE_FORMATTED).await;
    // Not `null`, which says that the document is left alone.
    assert_eq!(editor.edits(UNTITLED).await, Ok(Some(vec![])));
    let text = TURTLE_FORMATTED.replace('\n', "\r\n");
    editor.change(UNTITLED, 2, json!([{ "text": text }])).await;
    let edits = editor.format(UNTITLED).await.unwrap();
    assert_eq!(
        Units::Utf16.apply(&text, &edits),
        TURTLE_FORMATTED
    );
    editor.quit().await;
}

#[tokio::test]
async fn changes_are_followed_in_order() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let mut text = String::from("<urn:a> <urn:b> \"\u{1F600}\"  .\n");
    editor.open(UNTITLED, "turtle", &text).await;
    for (version, (start, end, new)) in (2..).zip([
        ((0, 19), (0, 19), "x"),
        ((1, 0), (1, 0), "<urn:a> <urn:c> 1 .\n"),
    ]) {
        let position =
            |(line, at): (u32, u32)| json!({ "line": line, "character": at });
        let range = json!({ "start": position(start), "end": position(end) });
        let edit = json!({ "range": range, "newText": new });
        text = Units::Utf16.apply(&text, &[edit]);
        let change = json!([{ "range": range, "text": new }]);
        editor.change(UNTITLED, version, change).await;
    }
    let edits = editor.format(UNTITLED).await.unwrap();
    let expected = folder.run(&["--syntax", "turtle"], &text).await;
    assert_eq!(Units::Utf16.apply(&text, &edits), expected.output);
    assert!(expected.output.contains("\u{1F600}x"));
    editor.quit().await;
}

#[tokio::test]
async fn errors_are_shown_and_cleared() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let name = uri(&folder, "a.ttl");
    let text = "<urn:a> <urn:b> 1 .\n<urn:\u{1F600}> <urn:b> ?x .\n";
    editor.open(&name, "turtle", text).await;
    let errors = editor.errors(&name, 1).await;
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0]["severity"], 1);
    assert_eq!(errors[0]["source"], "graphfmt");
    let start = json!({ "line": 1, "character": 17 });
    let end = json!({ "line": 1, "character": 19 });
    assert_eq!(
        errors[0]["range"],
        json!({ "start": start, "end": end })
    );

    // The text stays, and a person hears why.
    let error = editor.format(&name).await.unwrap_err();
    assert_eq!(error["code"], -32803);
    let message = error["message"].as_str().unwrap();
    assert!(
        message.starts_with("line 2, column 17: "),
        "{message}"
    );
    let shown = editor.texts("window/showMessage");
    assert_eq!(shown.len(), 1);
    assert!(
        shown[0].contains("a.ttl: line 2, column 17: "),
        "{shown:?}"
    );

    let fixed = json!([{ "text": "<urn:a> <urn:b> 1 .\n" }]);
    editor.change(&name, 2, fixed).await;
    assert_eq!(editor.errors(&name, 2).await, Vec::<Value>::new());
    editor.format(&name).await.unwrap();
    editor.quit().await;
}

/// The first comment that can look different is marked, whatever the format.
#[tokio::test]
async fn a_comment_that_changes_the_direction_is_marked() {
    let folder = Folder::new().await;
    let subject = "<http://e.x/\u{1F600}> <http://e.x/p>";
    let one = "this comment has a character that changes the direction of the \
               text (U+202E), so it can look different from what it says";
    let two = "2 comments have a character that changes the direction of the \
               text, so they can look different from what they say; this is \
               the first one (U+202E)";
    for units in [Units::Utf8, Units::Utf16] {
        let length = |text: &str| {
            match units {
                Units::Utf8 => text.len(),
                Units::Utf16 => text.encode_utf16().count(),
            }
        };
        let start = length(&format!("{subject} \"1\" . "));
        let end = start + length("# \u{202E}owt");
        let mut editor = Editor::start(&folder, Value::Null, units).await;
        for mark in ["", "\u{FEFF}"] {
            for name in ["a.ttl", "a.trig", "a.n3", "a.nt", "a.nq"] {
                let name = uri(&folder, name);
                let text = format!(
                    "{mark}# one\n{subject} \"1\" . # \u{202E}owt \r\n# \
                     \u{2066}three\n"
                );
                editor.open(&name, "turtle", &text).await;
                let marks = editor.errors(&name, 1).await;
                assert_eq!(marks.len(), 1, "{name}: {marks:?}");
                assert_eq!(marks[0]["severity"], 2);
                assert_eq!(marks[0]["source"], "graphfmt");
                assert_eq!(marks[0]["message"], two);
                let position = |at| json!({ "line": 1, "character": at });
                assert_eq!(
                    marks[0]["range"],
                    json!({ "start": position(start), "end": position(end) }),
                    "{name}"
                );

                // The error behind it is marked too.
                let text = format!("# \u{202E}eno\n{subject} .\n");
                let change = json!([{ "text": text }]);
                editor.change(&name, 2, change).await;
                let marks = editor.errors(&name, 2).await;
                let severities: Vec<_> =
                    marks.iter().map(|it| &it["severity"]).collect();
                assert_eq!(severities, [1, 2], "{name}: {marks:?}");
                assert_eq!(marks[1]["message"], one);

                let change = json!([{ "text": "# one\u{200F}\n" }]);
                editor.change(&name, 3, change).await;
                let marks = editor.errors(&name, 3).await;
                assert_eq!(marks, Vec::<Value>::new(), "{name}");
                editor.sent.clear();
                let document = json!({ "textDocument": { "uri": name } });
                editor.tell("textDocument/didClose", document).await;
            }
        }
        let name = uri(&folder, "a.ofn");
        let text = "Ontology(<urn:o>\n# \u{202E}eno\nImport(<urn:i>)\n)\n";
        editor.open(&name, "", text).await;
        let marks = editor.errors(&name, 1).await;
        assert_eq!(marks.len(), 1, "{marks:?}");
        assert_eq!(marks[0]["message"], one);
        assert_eq!(marks[0]["range"]["start"]["line"], 1);
        let change = json!([{ "text": text.replace(")\n)", ")\n?") }]);
        editor.change(&name, 2, change).await;
        let marks = editor.errors(&name, 2).await;
        assert_eq!(marks.len(), 2, "{marks:?}");
        assert_eq!(marks[1]["range"]["start"]["line"], 1);

        let name = uri(&folder, "a.rdf");
        let text = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-\
                    syntax-ns#\">\r\n<!-- one\r\n  t\u{202E}owt -->\r\n\
                    </rdf:RDF>\r\n";
        editor.open(&name, "xml", text).await;
        let marks = editor.errors(&name, 1).await;
        assert_eq!(marks.len(), 1, "{marks:?}");
        assert_eq!(marks[0]["message"], one);
        let start = json!({ "line": 2, "character": 2 });
        assert_eq!(marks[0]["range"]["start"], start);
        editor.quit().await;
    }
}

/// A comment that goes away has no mark, and new settings count at once.
#[tokio::test]
async fn a_comment_that_is_removed_is_not_marked() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let xml = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-\
               ns#\">\n<!-- \u{202E}eno -->\n</rdf:RDF>\n";
    let line = "# \u{202E}eno\n";
    let ontology = "# \u{202E}eno\nOntology()\n";
    let documents = [
        ("a.ttl", line),
        ("a.nq", line),
        ("a.n3", line),
        ("a.ofn", ontology),
        ("a.rdf", xml),
    ]
    .map(|(name, text)| (uri(&folder, name), text));
    for (name, text) in &documents {
        editor.open(name, "", text).await;
        assert_eq!(editor.errors(name, 1).await.len(), 1, "{name}");
    }
    for (settings, marks) in [
        (json!({ "comments": "remove" }), [0; 5]),
        (json!({ "comments": "keep" }), [1; 5]),
        // Only the RDF/XML could be formatted, and without its comments.
        (json!({ "layout": "fibo" }), [0; 5]),
        (json!({}), [1; 5]),
        // Nothing is formatted.
        (json!({ "comments": 1 }), [0; 5]),
    ] {
        editor.sent.clear();
        let all = json!({ "settings": { "graphfmt": settings } });
        editor.tell("workspace/didChangeConfiguration", all).await;
        for ((name, _), count) in documents.iter().zip(marks) {
            let found = editor.errors(name, 1).await;
            assert_eq!(
                found.len(),
                count,
                "{name}, {settings}: {found:?}"
            );
        }
    }
    editor.quit().await;
}

/// An editor has no `--base`, so the message tells what to do in the file.
#[tokio::test]
async fn a_relative_iri_needs_a_base_in_the_file() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    for (name, language, text, example) in [
        (
            "a.ttl",
            "turtle",
            "<a> <urn:b> 1 .",
            "BASE <https://example.com/file>",
        ),
        (
            "a.rdf",
            "xml",
            RELATIVE_XML,
            "xml:base=\"https://example.com/file\" in the first element",
        ),
    ] {
        let name = uri(&folder, name);
        editor.open(&name, language, text).await;
        let message = format!(
            "relative IRI <a> without a base; add the address of the file as \
             a base, such as {example}"
        );
        let errors = editor.errors(&name, 1).await;
        assert_eq!(errors[0]["message"], message);
        let error = editor.format(&name).await.unwrap_err();
        let whole = error["message"].as_str().unwrap();
        assert!(whole.ends_with(&message), "{whole}");
    }
    editor.quit().await;
}

#[tokio::test]
async fn it_agrees_with_the_command_about_what_the_owl_api_signed() {
    let text = "<Ontology xmlns='http://www.w3.org/2002/07/owl#' \
                xml:base='http://e.x/o#'>\n<Declaration><Class \
                IRI='A'/></Declaration></Ontology>\n<!-- Generated by the \
                OWL API (version 5.5.1) https://github.com/owlcs/owlapi/ \
                -->\n";
    for (settings, flags) in [
        (json!({}), &[][..]),
        (json!({ "relativeIris": "w3c" }), &[
            "--relative-iris",
            "w3c",
        ]),
    ] {
        let folder = Folder::new().await;
        let units = Units::Utf16;
        let mut editor = Editor::start(&folder, settings, units).await;
        agrees(
            &mut editor,
            &folder,
            ("a.owx", text),
            flags,
            units,
        )
        .await;
        assert!(folder.read("a.owx").await.contains("e.x/"));
        editor.quit().await;
    }
}

/// The way out is a setting, not an option of the command.
#[tokio::test]
async fn a_signed_document_without_a_clear_answer_tells_the_setting() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let name = uri(&folder, "a.owx");
    let text = "<Ontology xmlns='http://www.w3.org/2002/07/owl#' \
                xml:base='http://e.x/o#'>\n<Declaration><Class \
                IRI='#A'/></Declaration></Ontology>\n<!-- Generated by the \
                OWL API (version 5.5.1) https://github.com/owlcs/owlapi/ \
                -->\n";
    editor.open(&name, "xml", text).await;
    let advice =
        "; to read it by the standard, set graphfmt.relativeIris to w3c";
    let errors = editor.errors(&name, 1).await;
    let message = errors[0]["message"].as_str().unwrap();
    assert!(message.ends_with(advice), "{message}");
    let error = editor.format(&name).await.unwrap_err();
    let message = error["message"].as_str().unwrap();
    assert!(message.ends_with(advice), "{message}");
    editor.quit().await;
}

/// The setting does what the option of the command does.
#[tokio::test]
async fn a_setting_tells_what_relative_iris_mean() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let name = uri(&folder, "a.owx");
    let text = "<Ontology xmlns='http://www.w3.org/2002/07/owl#' \
                xml:base='http://e.x/o#'>\n<Declaration><Class \
                IRI='A'/></Declaration></Ontology>\n";
    editor.open(&name, "xml", text).await;
    let advice = "; choose with the setting graphfmt.relativeIris";
    let errors = editor.errors(&name, 1).await;
    let message = errors[0]["message"].as_str().unwrap();
    assert!(message.ends_with(advice), "{message}");
    let error = editor.format(&name).await.unwrap_err();
    let message = error["message"].as_str().unwrap();
    assert!(message.ends_with(advice), "{message}");

    for (reading, namespace) in
        [("owl-api", "http://e.x/o#"), ("w3c", "http://e.x/")]
    {
        let settings = json!({ "relativeIris": reading });
        let settings = json!({ "settings": { "graphfmt": settings } });
        editor
            .tell("workspace/didChangeConfiguration", settings)
            .await;
        let edits = editor.format(&name).await.unwrap();
        let formatted = Units::Utf16.apply(text, &edits);
        let declared = format!("IRI=\"{namespace}\"/>");
        assert!(formatted.contains(&declared), "{formatted}");
    }
    editor.quit().await;
}

#[tokio::test]
async fn a_byte_order_mark_counts_in_the_place_of_an_error() {
    let text = "\u{FEFF}<urn:a> <urn:b> ?x .\n";
    for (units, start) in [(Units::Utf8, 19), (Units::Utf16, 17)] {
        let folder = Folder::new().await;
        let mut editor = Editor::start(&folder, Value::Null, units).await;
        editor.open(UNTITLED, "turtle", text).await;
        let errors = editor.errors(UNTITLED, 1).await;
        let position = |at| json!({ "line": 0, "character": at });
        let range =
            json!({ "start": position(start), "end": position(start + 2) });
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0]["range"], range);

        let marked = format!("\u{FEFF}{TURTLE_FORMATTED}");
        let fixed = json!([{ "text": marked }]);
        editor.change(UNTITLED, 2, fixed).await;
        assert_eq!(
            editor.errors(UNTITLED, 2).await,
            Vec::<Value>::new()
        );
        let edits = editor.format(UNTITLED).await.unwrap();
        assert_eq!(edits.len(), 1, "{edits:?}");
        assert_eq!(units.apply(&marked, &edits), TURTLE_FORMATTED);
        editor.quit().await;
    }
}

#[tokio::test]
async fn only_the_last_of_quick_changes_is_read_for_errors() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    editor.open(UNTITLED, "turtle", "").await;
    assert_eq!(
        editor.errors(UNTITLED, 1).await,
        Vec::<Value>::new()
    );
    for version in 2..=20 {
        let change = json!([{ "text": "<urn:a> " }]);
        editor.change(UNTITLED, version, change).await;
    }
    assert_eq!(editor.errors(UNTITLED, 20).await.len(), 1);
    assert!(editor.sent.len() < 5, "{:?}", editor.sent);
    editor.quit().await;
}

#[tokio::test]
async fn what_would_be_lost_is_refused() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let name = uri(&folder, "a.rdf");
    let text = "<?xml version=\"1.0\"?>\n<?style x?>\n<rdf:RDF \
                xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"/>\n";
    editor.open(&name, "xml", text).await;
    let error = editor.format(&name).await.unwrap_err();
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("processing instruction"),
        "{message}"
    );
    assert!(
        message.contains("'comments': 'remove'"),
        "{message}"
    );
    assert_eq!(editor.texts("window/showMessage").len(), 1);
    editor.quit().await;
}

/// RDF/XML has no meaning for these: one is an error, the other a warning.
#[tokio::test]
async fn what_rdf_xml_drops_is_told() {
    let property = |attributes: &str| {
        format!(
            "<rdf:RDF \
             xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
             xmlns:its=\"http://www.w3.org/2005/11/its\" \
             xmlns:e=\"http://e.x/\">\n<rdf:Description \
             rdf:about=\"http://e.x/a\"><e:p \
             {attributes}>x</e:p></rdf:Description>\n</rdf:RDF>\n"
        )
    };
    let refused =
        property("xml:lang=\"ar\" its:version=\"2.0\" its:dir=\"rtl\"");
    let warned = property("xml:id=\"i\"");
    let fibo = json!({ "layout": "fibo" });
    for (settings, flags) in [(Value::Null, &[][..]), (fibo, &["--fibo"])] {
        let folder = Folder::new().await;
        folder.write(".git", "").await;
        let mut editor = Editor::start(&folder, settings, Units::Utf16).await;
        for text in [&refused, &warned] {
            let file = ("a.rdf", text.as_str());
            agrees(&mut editor, &folder, file, flags, Units::Utf16).await;
        }
        let name = uri(&folder, "b.rdf");
        editor.open(&name, "xml", &refused).await;
        let error = editor.format(&name).await.unwrap_err();
        let message = error["message"].as_str().unwrap();
        assert!(
            message.contains("add rdf:version=\"1.2\" to rdf:RDF"),
            "{message}"
        );
        let name = uri(&folder, "c.rdf");
        editor.open(&name, "xml", &warned).await;
        editor.sent.clear();
        editor.format(&name).await.unwrap();
        let logged = editor.texts("window/logMessage");
        assert!(
            logged.iter().any(|it| it.contains("`xml:id` is left out")),
            "{logged:?}"
        );
        editor.quit().await;
    }
}

#[tokio::test]
async fn what_the_command_prints_is_in_the_log() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let text = "<http://e.x/a#a> <http://e.x/a#c> 1 .\n\
                # Do not sell this.\n<http://e.x/a#b> <http://e.x/a#c> 1 .\n\
                # \u{202E}dne ehT\n";
    let name = uri(&folder, "a.ttl");
    editor.open(&name, "turtle", text).await;
    let edits = editor.format(&name).await.unwrap();
    assert_ne!(edits, Vec::<Value>::new());
    let logged = editor.texts("window/logMessage");
    let path = folder.write("a.ttl", text).await;
    let ran = folder.run(&[path.to_str().unwrap()], "").await;
    assert_eq!(logged.join("\n") + "\n", ran.errors);
    assert!(logged.len() >= 3, "{logged:?}");
    assert!(ran.errors.contains("(U+202E)"), "{}", ran.errors);
    assert_eq!(
        editor.texts("window/showMessage"),
        Vec::<String>::new()
    );
    editor.quit().await;
}

#[tokio::test]
async fn the_project_files_count_as_they_are_now() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let mut editor = Editor::plain(&folder).await;
    let text = "<http://e.x/a#b> <http://e.x/a#c> 1 .\n";
    let name = uri(&folder, "a.ttl");
    editor.open(&name, "turtle", text).await;
    for label in ["one", "two"] {
        let line = format!("{label} http://e.x/a#\n");
        folder.write(".namespaces", &line).await;
        let edits = editor.format(&name).await.unwrap();
        let formatted = Units::Utf16.apply(text, &edits);
        assert!(
            formatted.contains(&format!("{label}:b")),
            "{formatted}"
        );
    }
    // A document without a file has no project.
    editor.open(UNTITLED, "turtle", text).await;
    let edits = editor.format(UNTITLED).await.unwrap();
    assert!(!Units::Utf16.apply(text, &edits).contains("two:"));

    folder.write(".namespaces", "!a.*\n").await;
    editor.sent.clear();
    assert_eq!(editor.edits(&name).await, Ok(None));
    let logged = editor.texts("window/logMessage");
    assert!(logged[0].contains("excluded by"), "{logged:?}");

    folder.write(".namespaces", "not valid at all\n").await;
    let error = editor.format(&name).await.unwrap_err();
    assert!(error["message"].as_str().unwrap().contains(".namespaces:1"));
    editor.quit().await;
}

#[tokio::test]
async fn other_documents_are_left_alone() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let pom = uri(&folder, "pom.xml");
    editor.open(&pom, "xml", "<project>").await;
    editor.open(UNTITLED, "plaintext", "x").await;
    for name in [&pom, UNTITLED] {
        assert_eq!(editor.edits(name).await, Ok(None));
    }
    let error = editor.format("file:///not/open.ttl").await.unwrap_err();
    assert_eq!(error["code"], -32602);
    assert!(editor.sent.is_empty(), "{:?}", editor.sent);
    editor.quit().await;
}

#[tokio::test]
async fn settings_change_what_the_next_format_does() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let text =
        "<urn:a> <urn:b> 1 .\n# Do not sell this.\n<urn:c> <urn:b> 1 .\n";
    editor.open(UNTITLED, "turtle", text).await;
    let set = |settings| json!({ "settings": { "graphfmt": settings } });
    for (comments, is_note, is_comment) in [
        ("notes", true, false),
        ("keep", false, true),
        ("remove", false, false),
    ] {
        let settings = json!({
            "layout": "canonical",
            "comments": comments,
            "overridePrefixes": false,
        });
        editor
            .tell("workspace/didChangeConfiguration", set(settings))
            .await;
        let edits = editor.format(UNTITLED).await.unwrap();
        let formatted = Units::Utf16.apply(text, &edits);
        assert_eq!(formatted.contains("editorialNote"), is_note);
        assert_eq!(
            formatted.contains("# Do not sell this."),
            is_comment
        );
    }

    editor.sent.clear();
    let settings = json!({ "layout": "fibo", "comments": "keep" });
    let method = "workspace/didChangeConfiguration";
    editor.tell(method, set(settings)).await;
    let error = editor.format(UNTITLED).await.unwrap_err();
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("'comments'"), "{message}");
    // Once for the settings, and once for the document.
    assert_eq!(editor.texts("window/showMessage").len(), 2);

    editor.tell(method, set(json!({ "layout": "fibo" }))).await;
    let error = editor.format(UNTITLED).await.unwrap_err();
    assert!(error["message"].as_str().unwrap().contains("RDF/XML"));

    // Those of others change nothing, and defaults come back.
    editor.tell(method, json!({ "settings": {} })).await;
    editor.format(UNTITLED).await.unwrap_err();
    editor.tell(method, set(json!({}))).await;
    editor.format(UNTITLED).await.unwrap();
    editor.quit().await;
}

#[tokio::test]
async fn a_change_and_a_cancellation_stop_a_format() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    editor
        .open(UNTITLED, "turtle", &long_document(60_000))
        .await;
    let params = Editor::format_params(UNTITLED);
    let method = "textDocument/formatting";

    let id = editor.request(method, params.clone()).await;
    let waits = editor.request(method, params.clone()).await;
    editor.tell("$/cancelRequest", json!({ "id": id })).await;
    let error = editor.answer(id).await.unwrap_err();
    assert_eq!(error["code"], -32800);

    let start = json!({ "line": 0, "character": 0 });
    let range = json!({ "start": start, "end": start });
    let change = json!([{ "range": range, "text": "# x\n" }]);
    editor.change(UNTITLED, 2, change).await;
    let error = editor.answer(waits).await.unwrap_err();
    assert_eq!(error["code"], -32801);

    // Nobody has to look at that, and the server goes on.
    assert_eq!(
        editor.texts("window/showMessage"),
        Vec::<String>::new()
    );
    editor
        .change(UNTITLED, 3, json!([{ "text": TURTLE }]))
        .await;
    let edits = editor.format(UNTITLED).await.unwrap();
    assert_eq!(
        Units::Utf16.apply(TURTLE, &edits),
        TURTLE_FORMATTED
    );
    editor.quit().await;
}

#[tokio::test]
async fn more_requests_than_can_wait_are_refused() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    editor
        .open(UNTITLED, "turtle", &long_document(20_000))
        .await;
    let mut ids = Vec::new();
    for _ in 0..70 {
        let params = Editor::format_params(UNTITLED);
        ids.push(editor.request("textDocument/formatting", params).await);
    }
    let busy = "too many requests are waiting";
    let error = editor.answer(ids[69]).await.unwrap_err();
    assert_eq!(error["message"], busy);
    let document = json!({ "textDocument": { "uri": UNTITLED } });
    editor.tell("textDocument/didClose", document).await;
    // Every request has an answer, also those that waited in vain. The last
    // ones come after the close, and none may come after `shutdown`.
    let mut refused = 1;
    let mut outdated = 0;
    for id in &ids[..69] {
        match editor.answer(*id).await {
            // It was done before the close.
            Ok(edits) => assert!(edits.is_array(), "{edits}"),
            Err(error) if error["message"] == busy => refused += 1,
            Err(error) => {
                assert_eq!(error["code"], -32801, "{error}");
                outdated += 1;
            },
        }
    }
    assert!(refused <= 70 - 64, "{refused} are refused");
    assert!(outdated > 0, "nothing was waiting");
    editor.quit().await;
}

#[tokio::test]
async fn a_text_that_is_too_long_is_not_kept() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let long = "#\n".repeat(33 * 1024 * 1024);
    editor.open(UNTITLED, "turtle", &long).await;
    let error = editor.format(UNTITLED).await.unwrap_err();
    assert!(error["message"].as_str().unwrap().contains("64 MiB"));
    assert_eq!(editor.texts("window/showMessage").len(), 1);
    editor
        .change(UNTITLED, 2, json!([{ "text": TURTLE }]))
        .await;
    editor.format(UNTITLED).await.unwrap();
    editor.quit().await;
}

/// The limit is that of the command, and the message says the same.
#[tokio::test]
async fn namespaces_that_are_too_long_are_refused() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let long = "n".repeat(64 * 1024);
    let mut text = String::new();
    for number in 0..260 {
        writeln!(
            text,
            "@prefix p{number}: <http://e.x/{number}/{long}/> ."
        )
        .unwrap();
    }
    for (name, language) in [("a.ttl", "turtle"), ("a.trig", "trig")] {
        let uri = uri(&folder, name);
        editor.open(&uri, language, &text).await;
        let error = editor.format(&uri).await.unwrap_err();
        assert_eq!(error["code"], -32803);
        let message = error["message"].as_str().unwrap();
        assert!(
            message.starts_with("line 256, column "),
            "{message}"
        );
        let reason = "namespaces exceed 16777216 bytes together";
        assert!(message.contains(reason), "{message}");
    }
    editor.quit().await;
}

/// The server gives the reader a text in small parts. A name that is in many
/// of them takes no longer than other text.
#[tokio::test]
async fn a_long_namespace_is_formatted() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let long = "n".repeat(8 * 1024 * 1024);
    let text = format!("@prefix p: <urn:{long}/> .\np:s <urn:b>   1 .\n");
    for (name, language) in [("a.ttl", "turtle"), ("a.trig", "trig")] {
        let uri = uri(&folder, name);
        editor.open(&uri, language, &text).await;
        let edits = editor.format(&uri).await.unwrap();
        assert_ne!(edits.len(), 0, "{name}");
    }
    editor.quit().await;
}

#[tokio::test]
async fn no_errors_are_sent_after_shutdown() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    editor.open(UNTITLED, "turtle", TURTLE_FORMATTED).await;
    assert_eq!(
        editor.errors(UNTITLED, 1).await,
        Vec::<Value>::new()
    );
    // The server reads a changed document after a pause.
    let changes = json!([{ "text": "<urn:a> .\n" }]);
    editor.change(UNTITLED, 2, changes).await;
    editor.ask("shutdown", Value::Null).await.unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let document = json!({ "textDocument": { "uri": UNTITLED } });
    editor.tell("textDocument/didClose", document).await;
    editor.leave().await;
}

#[tokio::test]
async fn the_exit_code_tells_how_the_editor_left() {
    let folder = Folder::new().await;
    // With `exit` the input stays open.
    let mut editor = Editor::plain(&folder).await;
    editor.tell("exit", Value::Null).await;
    assert_eq!(editor.ended().await, (1, String::new()));

    let mut editor = Editor::plain(&folder).await;
    editor.hang_up();
    assert_eq!(editor.ended().await, (1, String::new()));

    let mut editor = Editor::plain(&folder).await;
    editor.ask("shutdown", Value::Null).await.unwrap();
    let error = editor.format(UNTITLED).await.unwrap_err();
    assert_eq!(error["code"], -32600);
    editor.hang_up();
    assert_eq!(editor.ended().await, (0, String::new()));

    // Not the protocol at all.
    let ran = folder.run(&["lsp"], "hello\r\n").await;
    assert_eq!((ran.code, ran.output.as_str()), (5, ""));
    assert!(ran.errors.starts_with("graphfmt lsp: error: "));
}

fn conversion(uri: &str, text: &str, syntax: &str) -> Value {
    json!({ "uri": uri, "languageId": "", "text": text, "syntax": syntax })
}

#[tokio::test]
async fn the_server_tells_the_targets_of_a_document() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let extras = &editor.is["capabilities"]["experimental"];
    assert_eq!(extras["graphfmtConvert"], true);
    let turtle = json!({
        "syntax": "turtle", "name": "Turtle", "languages": ["turtle"],
    });
    let rdf_xml = json!({
        "syntax": "rdf-xml", "name": "RDF/XML", "languages": ["xml"],
    });
    let json_ld = json!({
        "syntax": "json-ld", "name": "JSON-LD",
        "languages": ["jsonld", "json"],
    });
    for (name, language, from) in [
        ("file:///a.ttl", "turtle", Some(&turtle)),
        ("file:///a.jsonld", "jsonld", Some(&json_ld)),
        ("file:///a.xml", "xml", Some(&rdf_xml)),
        ("file:///a.html", "html", None),
        (UNTITLED, "html", None),
    ] {
        let params = json!({ "uri": name, "languageId": language });
        let targets = editor.ask("graphfmt/targets", params).await.unwrap();
        let targets = targets.as_array().unwrap();
        for target in [&turtle, &rdf_xml, &json_ld] {
            let is_offered = targets.contains(target);
            assert_eq!(is_offered, Some(target) != from, "{name}");
        }
    }
    let params = json!({ "uri": UNTITLED, "languageId": "plaintext" });
    let error = editor.ask("graphfmt/targets", params).await.unwrap_err();
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("does not know the format"),
        "{message}"
    );
    editor.quit().await;
}

#[tokio::test]
async fn a_conversion_agrees_with_the_command() {
    let folder = Folder::new().await;
    // With the layout of FIBO, too, a conversion has the canonical layout.
    let settings = json!({ "layout": "fibo" });
    let mut editor = Editor::start(&folder, settings, Units::Utf16).await;
    let namespaces = "mine http://e.x/a#\n";
    folder.write(".namespaces", namespaces).await;
    let unnamed = "<http://e.x/a#a> <http://e.x/b#c> 1 .\n";
    let page = "<html><body><p about='http://e.x/a#a' \
                property='http://e.x/a#b'>x</p></body></html>";
    let mut has_remarks = false;
    for (name, text, syntax, output) in [
        ("a.ttl", TURTLE, "rdf-xml", "a-new.rdf"),
        ("b.ttl", unnamed, "rdf-xml", "b-new.rdf"),
        ("c.xml", TURTLE_IN_XML, "turtle", "c-new.ttl"),
        ("d.html", page, "turtle", "d-new.ttl"),
        ("e.jsonld", JSON_LD, "turtle", "e-new.ttl"),
        ("f.owl", TURTLE, "rdf-xml", "f-new.rdf"),
        ("g.ttl", unnamed, "json-ld", "g-new.jsonld"),
    ] {
        let params = conversion(&uri(&folder, name), text, syntax);
        let made = editor.ask("graphfmt/convert", params).await.unwrap();
        // Only now, so that the text can only come from the editor.
        let path = folder.write(name, text).await;
        let arguments = [path.to_str().unwrap(), "--output", output];
        let ran = folder.run(&arguments, "").await;
        assert_eq!(ran.code, 0, "{name}: {}", ran.errors);
        assert_eq!(made["text"], folder.read(output).await, "{name}");
        let mut remarks = String::new();
        for remark in made["remarks"].as_array().unwrap() {
            writeln!(remarks, "{}", remark["message"].as_str().unwrap())
                .unwrap();
        }
        assert_eq!(remarks, ran.errors, "{name}");
        has_remarks |= !remarks.is_empty();
    }
    assert!(has_remarks);
    assert!(editor.sent.is_empty(), "{:?}", editor.sent);
    editor.quit().await;
}

#[tokio::test]
async fn a_conversion_that_fails_says_why() {
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    let vocabulary = "<div vocab='https://schema.org/' typeof='Offer'></div>";
    for (name, text, syntax, code, part) in [
        // XML has no name for this property.
        (
            "a.ttl",
            "<urn:a> <http://e.x/1> 1 .",
            "rdf-xml",
            -32803,
            "http://e.x/1",
        ),
        (
            "a.ttl",
            "<urn:a>\n  x",
            "rdf-xml",
            -32803,
            "line 2",
        ),
        ("a.ttl", "", "html", -32602, "'html'"),
        ("a.ttl", "", "yaml", -32602, "'yaml'"),
        ("a.html", vocabulary, "turtle", -32803, "address"),
        (
            "b.ttl",
            "<a> <urn:b> 1 .",
            "rdf-xml",
            -32803,
            "address",
        ),
        ("b.rdf", RELATIVE_XML, "turtle", -32803, "address"),
        (
            "a.jsonld",
            RELATIVE_JSON,
            "turtle",
            -32803,
            "address",
        ),
        (
            "a.jsonld",
            "{\"@id\": \"urn:a\", \"b\": 1}",
            "turtle",
            -32803,
            "\"b\"",
        ),
        ("a.jsonld", "{}", "json-ld", -32803, "shape"),
    ] {
        let params = conversion(&uri(&folder, name), text, syntax);
        let error = editor.ask("graphfmt/convert", params).await.unwrap_err();
        assert_eq!(error["code"], code, "{error}");
        let message = error["message"].as_str().unwrap();
        assert!(message.contains(part), "{message}");
        let needs_base = error["data"]["needsBase"] == true;
        assert_eq!(needs_base, part == "address", "{error}");
        if needs_base {
            let mut params = conversion(&uri(&folder, name), text, syntax);
            params["base"] = json!("https://shop.example/lamps");
            editor.ask("graphfmt/convert", params).await.unwrap();
        }
    }
    let mut params = conversion("file:///a.html", vocabulary, "turtle");
    params["base"] = json!("shop.html");
    let asked = editor.ask("graphfmt/convert", params.clone()).await;
    assert_eq!(asked.unwrap_err()["code"], -32602);
    params["base"] = json!("https://shop.example/lamps");
    let made = editor.ask("graphfmt/convert", params).await.unwrap();
    let text = made["text"].as_str().unwrap();
    assert!(
        text.contains("PREFIX shop: <https://shop.example/>"),
        "{text}"
    );
    // Whoever asks shows it; the server does not, too.
    assert!(editor.sent.is_empty(), "{:?}", editor.sent);
    editor.quit().await;
}
