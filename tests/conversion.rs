//! From one syntax to the other.

mod common;

use {
    common::{
        Folder,
        random::Random,
        remarks::document,
        turtle::{Canonical, Graph},
    },
    graphfmt::{FormatError, Syntax},
};

const SHOP: &str = include_str!("fixtures/convert/shop.ttl");
const SHOP_IN_XML: &str = include_str!("fixtures/convert/shop.rdf");
const NOTES_IN_XML: &str = include_str!("fixtures/convert/desk.rdf");
const NOTES_IN_TURTLE: &str = include_str!("fixtures/convert/desk.ttl");

#[tokio::test]
async fn the_graph_and_the_comments_stay() {
    let formatter = Canonical::new();
    let mut lost_comments = 0;
    for seed in 1000..1150 {
        let mut random = Random::new(seed);
        let (source, count) = document(&mut random);
        let source = source.replace("# TODO", "# -- TODO");
        let both = [Syntax::Turtle, Syntax::RdfXml];
        let made = formatter.convert_with_notes(&source, both.into()).await;
        let (xml, notes, lost) = match made {
            Ok(made) => made,
            // XML has no names for some properties.
            Err(FormatError::RdfXml(_)) => continue,
            Err(error) => panic!("{error}"),
        };
        let missing = (1..=count)
            .filter(|number| !xml.contains(&format!("z{number}z")))
            .count();
        assert_eq!(lost.count(), missing as u64, "{source}\n{xml}");
        lost_comments += missing;
        let before = Graph::read(&source).await.with_notes(&notes).await;
        let after = Graph::read_as(&xml, Syntax::RdfXml).await;
        assert_eq!(
            before.fingerprint(),
            after.fingerprint(),
            "{source}"
        );
        let (again, more) = formatter.with_notes(&xml, Syntax::RdfXml).await;
        assert_eq!(more, [], "{source}");
        assert_eq!(again, xml, "{source}");

        let back = [Syntax::RdfXml, Syntax::Turtle];
        let made = formatter.convert_with_notes(&xml, back.into()).await;
        let (turtle, notes, lost) = made.unwrap();
        assert_eq!(
            (notes, lost.count()),
            (vec![], 0),
            "{xml}\n{turtle}"
        );
        let after = Graph::read(&turtle).await;
        assert_eq!(before.fingerprint(), after.fingerprint(), "{xml}");
        for number in 1..=count {
            let mark = format!("z{number}z");
            assert_eq!(
                xml.contains(&mark),
                turtle.contains(&mark),
                "{xml}"
            );
        }
        let (again, more) = formatter.with_notes(&turtle, Syntax::Turtle).await;
        assert_eq!(more, [], "{xml}");
        assert_eq!(again, turtle, "{xml}");
    }
    assert!(lost_comments > 20, "{lost_comments}");
}

#[tokio::test]
async fn an_output_has_the_syntax_of_its_name() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("shop.ttl", SHOP).await;
    let convert = ["shop.ttl", "--output", "shop.rdf"];
    let reports = "\
        shop.ttl:8: warning: this comment is left out, because XML allows no \
        `--` and no control characters in a comment\n\
        shop.ttl:1: note: this comment is now a skos:editorialNote of \
        <http://example.com/shop#>\n\
        shop.ttl:9: note: this comment is now a skos:editorialNote of \
        <http://example.com/shop#lamp>\n\
        shop.ttl:10: note: this comment is now a skos:editorialNote of \
        <http://example.com/shop#lamp>\n\
        shop.ttl: note: 2 comments stay comments\n";

    let ran = folder.run(&convert, "").await;
    assert_eq!(
        (ran.code, ran.output.as_str()),
        (0, ""),
        "{}",
        ran.errors
    );
    assert_eq!(folder.read("shop.rdf").await, SHOP_IN_XML);
    assert_eq!(ran.errors, reports);
    assert_eq!(folder.read("shop.ttl").await, SHOP);
}

#[tokio::test]
async fn xml_becomes_turtle() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("a.rdf", NOTES_IN_XML).await;
    let ran = folder.run(&["a.rdf", "-o", "a.ttl"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    assert_eq!(folder.read("a.ttl").await, NOTES_IN_TURTLE);
    let to_output = ["a.rdf", "--to", "turtle", "--output", "-"];
    let ran = folder.run(&to_output, "").await;
    assert_eq!(
        (ran.code, ran.output.as_str()),
        (0, NOTES_IN_TURTLE)
    );
    let through = ["--syntax", "rdf-xml", "--to", "turtle"];
    let ran = folder.run(&through, NOTES_IN_XML).await;
    assert_eq!(
        (ran.code, ran.output.as_str()),
        (0, NOTES_IN_TURTLE)
    );
    let from_input = ["--syntax", "rdf-xml", "-o", "b.ttl", "-"];
    let ran = folder.run(&from_input, NOTES_IN_XML).await;
    assert_eq!((ran.code, ran.output.as_str()), (0, ""));
    assert_eq!(folder.read("b.ttl").await, NOTES_IN_TURTLE);
}

#[tokio::test]
async fn check_compares_with_the_output() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("a.rdf", NOTES_IN_XML).await;
    let check = ["--check", "a.rdf", "-o", "a.ttl"];
    let ran = folder.run(&check, "").await;
    assert_eq!((ran.code, ran.output.as_str()), (1, "a.ttl\n"));
    assert_eq!(folder.names().await, [".git", "a.rdf"]);
    folder.write("a.ttl", NOTES_IN_TURTLE).await;
    let ran = folder.run(&check, "").await;
    assert_eq!((ran.code, ran.output.as_str()), (0, ""));
    folder.write("a.ttl", "# old\n").await;
    assert_eq!(folder.run(&check, "").await.code, 1);
    assert_eq!(folder.read("a.ttl").await, "# old\n");
    assert_eq!(folder.run(&check[1..], "").await.code, 0);
    assert_eq!(folder.read("a.ttl").await, NOTES_IN_TURTLE);
}

#[tokio::test]
async fn a_failure_leaves_no_output() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("bad.ttl", "<urn:a> <urn:b> ,").await;
    folder.write("name.ttl", "<urn:a> <urn:b:1> 2 .").await;
    folder.write("a.ttl", "<urn:a> <urn:b> 2 .").await;
    folder.write("notes.txt", "").await;
    let names = folder.names().await;
    for (arguments, code, error) in [
        (&["bad.ttl", "-o", "x.rdf"][..], 3, "bad.ttl:1:"),
        (
            &["name.ttl", "-o", "x.rdf"],
            4,
            "name.ttl: error: ",
        ),
        (
            &["none.ttl", "-o", "x.rdf"],
            5,
            "none.ttl: error: ",
        ),
        (
            &["a.ttl", "-o", "none/x.rdf"],
            5,
            "none/x.rdf: error: ",
        ),
        (&["a.ttl", "-o", "x.txt"], 2, "x.txt: error: "),
        (
            &["a.ttl", "--to", "rdf-xml"],
            2,
            "graphfmt: error: ",
        ),
        (
            &["a.ttl", "bad.ttl", "-o", "x.rdf"],
            2,
            "graphfmt: error: ",
        ),
        (
            &["--check", "a.ttl", "-o", "-"],
            2,
            "graphfmt: error: ",
        ),
        (&["-o", "x.rdf"], 2, "graphfmt: error: "),
        (&["--fibo", "a.ttl", "-o", "x.rdf"], 2, "error: "),
    ] {
        let ran = folder.run(arguments, "").await;
        assert_eq!(ran.code, code, "{arguments:?}: {}", ran.errors);
        assert!(ran.errors.starts_with(error), "{}", ran.errors);
        assert_eq!(folder.names().await, names, "{arguments:?}");
    }
}

/// The `.namespaces` file for the output counts, and it can say that the
/// output is not to be touched.
#[tokio::test]
async fn the_place_of_the_output_counts() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder
        .write("a.ttl", "<urn:a> <http://a.example/p> 1 .")
        .await;
    let namespaces = "mine http://a.example/\n!b.ttl\n";
    async_fs_io::create_dir(folder.path("out")).await.unwrap();
    folder.write("out/.namespaces", namespaces).await;
    let ran = folder.run(&["a.ttl", "-o", "out/a.ttl"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    assert!(folder.read("out/a.ttl").await.contains("mine:p 1"));
    let ran = folder.run(&["a.ttl", "-o", "out/b.ttl"], "").await;
    assert_eq!(ran.code, 0);
    assert!(
        ran.errors.contains("note: excluded by"),
        "{}",
        ran.errors
    );
    assert!(!folder.path("out/b.ttl").exists());
}

/// Whatever the file is called, it is the only one with the comment.
#[tokio::test]
async fn comments_are_not_lost_by_replacing_their_file() {
    const TEXT: &str = "# a--b\n<urn:a> <http://e.x/b> 1 .\n";
    const REASON: &str =
        "because XML allows no `--` and no control characters in a comment";
    const NO_PREFIX: &str =
        "a.ttl: warning: no prefix is declared for <http://e.x/>; it gets \
         'e:'\n";
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("a.ttl", TEXT).await;
    async_fs_io::create_dir(folder.path("b")).await.unwrap();
    let absolute = folder.path("a.ttl");
    let absolute = absolute.to_str().unwrap();
    // Making a link needs special rights on Windows.
    let links = if cfg!(unix) {
        let linked = std::process::Command::new("ln")
            .args(["-s", "a.ttl"])
            .arg(folder.path("link.ttl"))
            .status();
        assert!(linked.unwrap().success());
        &["link.ttl"][..]
    } else {
        &[]
    };
    // bounded: a few names.
    let mut names = vec!["a.ttl", "./a.ttl", "b/../a.ttl", absolute];
    names.extend(links);
    for source in &names {
        for output in &names {
            let arguments = [source, "--to", "rdf-xml", "--output", output];
            let refused = folder.run(&arguments, "").await;
            let expected = format!(
                "{source}:1:1: error: this comment would be lost, {REASON}, \
                 and this file would be replaced; write to another file, or \
                 leave comments out with --remove-comments\n"
            );
            assert_eq!((refused.code, refused.errors), (4, expected));
            assert_eq!(folder.read("a.ttl").await, TEXT);
        }
    }
    // Here the comment stays in its file.
    let warning =
        format!("a.ttl:1: warning: this comment is left out, {REASON}\n");
    for (output, more, code) in [
        ("a.ttl", ["--check"].as_slice(), 1),
        ("-", &[], 0),
        ("new.rdf", &[], 0),
    ] {
        let mut arguments = vec!["a.ttl", "--to", "rdf-xml", "-o", output];
        arguments.extend(more);
        let ran = folder.run(&arguments, "").await;
        assert_eq!(ran.code, code, "{output}: {ran:?}");
        assert!(ran.errors.contains(&warning), "{output}: {ran:?}");
        assert!(!ran.errors.contains("error"), "{output}: {ran:?}");
        assert_eq!(folder.read("a.ttl").await, TEXT);
    }
    let remove = [
        "a.ttl",
        "--to",
        "rdf-xml",
        "-o",
        "a.ttl",
        "--remove-comments",
    ];
    let ran = folder.run(&remove, "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, NO_PREFIX));
    assert!(folder.read("a.ttl").await.starts_with("<?xml"));
}
