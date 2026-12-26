//! The command line for Turtle: `.namespaces` and exit codes.

mod common;

use common::{Folder, Ran};

const INPUT: &str = include_str!("fixtures/form1/in/design.ttl");
const FORMATTED: &str = include_str!("fixtures/form1/out/design.ttl");

fn ran(code: i32, output: &str, errors: &str) -> Ran {
    Ran {
        code,
        output: output.to_owned(),
        errors: errors.to_owned(),
    }
}

/// A folder that is the root of a repository.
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

#[tokio::test]
async fn a_file_is_replaced_in_place() {
    let folder = repository(&[("a.ttl", INPUT), ("b.txt", INPUT)]).await;
    let check = folder.run(&["--check", "a.ttl"], "").await;
    assert_eq!(check, ran(1, "a.ttl\n", ""));
    assert_eq!(folder.read("a.ttl").await, INPUT);
    assert_eq!(folder.run(&["a.ttl"], "").await, ran(0, "", ""));
    assert_eq!(folder.read("a.ttl").await, FORMATTED);
    assert_eq!(
        folder.run(&["--check", "a.ttl"], "").await.code,
        0
    );
    let named = folder.run(&["--syntax", "turtle", "b.txt"], "").await;
    assert_eq!(named, ran(0, "", ""));
    assert_eq!(folder.read("b.txt").await, FORMATTED);
}

#[tokio::test]
async fn standard_input_goes_to_standard_output() {
    let folder = repository(&[]).await;
    let turtle = ["--syntax", "turtle"];
    assert_eq!(
        folder.run(&turtle, INPUT).await,
        ran(0, FORMATTED, "")
    );
    let check = ["--syntax", "turtle", "--check"];
    assert_eq!(
        folder.run(&check, INPUT).await,
        ran(1, "<stdin>\n", "")
    );
    assert_eq!(
        folder.run(&check, FORMATTED).await,
        ran(0, "", "")
    );
}

#[tokio::test]
async fn the_nearest_namespaces_file_wins() {
    const DOCUMENT: &str = "<http://a.example/s> <http://b.example/p> \
                            <http://c.example/o> , <http://d.example/o> .\n";
    let folder = repository(&[
        (
            ".namespaces",
            "far http://a.example/\nb http://b.example/\n",
        ),
        (
            "sub/.namespaces",
            "# ours\nnear http://a.example/\nc http://c.example/\n",
        ),
        ("sub/deep/a.ttl", DOCUMENT),
    ])
    .await;
    let formatted = folder.run(&["sub/deep/a.ttl"], "").await;
    assert_eq!(formatted, ran(0, "", ""));
    assert_eq!(
        folder.read("sub/deep/a.ttl").await,
        "PREFIX b: <http://b.example/>\nPREFIX c: <http://c.example/>\n\
         PREFIX near: <http://a.example/>\n\nnear:s\n    b:p c:o , \
         <http://d.example/o> ;\n.\n"
    );
}

/// The folder with `.git` is the last one that counts.
#[tokio::test]
async fn files_above_the_repository_do_not_count() {
    let folder = Folder::new().await;
    folder
        .write(".namespaces", "this is not a prefix table\n")
        .await;
    let inner = folder.path("repository/.git");
    async_fs_io::ensure_dir(inner).await.unwrap();
    folder.write("repository/a.ttl", INPUT).await;
    let formatted = folder.run(&["repository/a.ttl"], "").await;
    assert_eq!(formatted, ran(0, "", ""));
}

#[tokio::test]
async fn an_excluded_file_is_not_touched_or_checked() {
    let folder = repository(&[
        (
            ".namespaces",
            "!vendor/**\n!*.gen.ttl\n!vendor.rdf\n",
        ),
        ("vendor/deep/a.ttl", "this is not Turtle"),
        ("a.gen.ttl", INPUT),
        ("vendor.rdf", "this is not XML"),
        ("sub/vendor/a.ttl", INPUT),
    ])
    .await;
    for arguments in [
        &["--check", "vendor/deep/a.ttl", "a.gen.ttl"][..],
        &["vendor/deep/a.ttl", "a.gen.ttl"],
        &["--fibo", "vendor.rdf"],
    ] {
        let skipped = folder.run(arguments, "").await;
        assert_eq!((skipped.code, skipped.output.as_str()), (0, ""));
        assert!(skipped.errors.contains(": note: excluded by "));
    }
    assert_eq!(folder.read("a.gen.ttl").await, INPUT);
    // A pattern with a slash belongs to the folder of its file.
    let other = folder.run(&["--check", "sub/vendor/a.ttl"], "").await;
    assert_eq!(other.code, 1);
}

#[tokio::test]
async fn a_generated_prefix_is_reported_once() {
    let folder =
        repository(&[("a.ttl", "<http://x.example/ns#a> a <urn:t> .")]).await;
    let first = folder.run(&["a.ttl"], "").await;
    assert_eq!(first.code, 0);
    assert_eq!(
        first.errors,
        "a.ttl: warning: no prefix is declared for <http://x.example/ns#>; it \
         gets 'x:'\n"
    );
    let second = folder.run(&["--check", "a.ttl"], "").await;
    assert_eq!(second, ran(0, "", ""));
}

/// The IRI of an ontology is that of a document, also if its type is the last
/// thing that is said about it.
#[tokio::test]
async fn an_ontology_asks_for_no_prefix() {
    let owl = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n";
    let text = "<http://example.com/v/shop> \
                owl:imports <http://example.com/i/core> ; \
                owl:priorVersion <http://example.com/p/1> ; \
                owl:versionIRI <http://example.com/r/2> .\n\
                <http://example.com/v/shop> a owl:Ontology .\n";
    let source = [owl, text].concat();
    let expected = "PREFIX owl: <http://www.w3.org/2002/07/owl#>\n\n\
                    <http://example.com/v/shop> a owl:Ontology ;\n    \
                    owl:imports <http://example.com/i/core> ;\n    \
                    owl:priorVersion <http://example.com/p/1> ;\n    \
                    owl:versionIRI <http://example.com/r/2> ;\n.\n";
    let arguments = ["--syntax", "turtle", "-"];
    let folder = repository(&[]).await;
    let result = folder.run(&arguments, &source).await;
    assert_eq!(result, ran(0, expected, ""));

    // A prefix that is declared is used.
    let declared = ["@prefix v: <http://example.com/v/> .\n", &source];
    let result = folder.run(&arguments, &declared.concat()).await;
    assert!(
        result.output.contains("\nv:shop a owl:Ontology"),
        "{result:?}"
    );

    // Any other term in the namespace needs one, and then all have it.
    let term = "<http://example.com/v/Cup> a owl:Class .\n";
    for source in [[&source, term].concat(), [owl, term, text].concat()] {
        let result = folder.run(&arguments, &source).await;
        assert!(result.output.contains("\nv:Cup a owl:Class"));
        assert!(result.output.contains("\nv:shop a owl:Ontology"));
        assert_eq!(result.errors.lines().count(), 1, "{result:?}");
    }
}

#[tokio::test]
async fn almost_equal_namespaces_fail_the_check() {
    const DOCUMENT: &str =
        "PREFIX skos: <https://www.w3.org/2004/02/skos/core#>\n\n<urn:a> a \
         skos:Concept ;\n.\n";
    let folder = repository(&[("a.ttl", DOCUMENT)]).await;
    let check = folder.run(&["--check", "a.ttl"], "").await;
    assert_eq!((check.code, check.output.as_str()), (1, ""));
    assert!(
        check.errors.contains(
            "is almost <http://www.w3.org/2004/02/skos/core#>, known as \
             'skos:' (the built-in table); they differ in: http or https"
        ),
        "{}",
        check.errors
    );
    assert_eq!(folder.run(&["a.ttl"], "").await.code, 0);
    assert_eq!(folder.read("a.ttl").await, DOCUMENT);
}

/// The deepest nesting that the ordering limits allow does not exhaust the
/// stack.
#[tokio::test]
async fn deep_nesting_can_be_written() {
    let deep = format!(
        "<urn:a> <urn:b> {}1 {} .",
        "[ <urn:b> 1 ; <urn:c> ".repeat(500),
        "]".repeat(500)
    );
    let folder = repository(&[("a.ttl", &deep)]).await;
    assert_eq!(folder.run(&["a.ttl"], "").await, ran(0, "", ""));
    assert_eq!(
        folder.run(&["--check", "a.ttl"], "").await.code,
        0
    );
}

#[tokio::test]
async fn failures_have_their_codes_and_leave_the_file() {
    let deep = format!(
        "<urn:a> <urn:b> {}1 {} .",
        "[ <urn:b> ".repeat(2000),
        "]".repeat(2000)
    );
    for (files, code, message) in [
        (
            [("a.ttl", "<urn:a> <urn:b>\n  ( é ."), (".namespaces", "")],
            3,
            "a.ttl:2:5: error: ",
        ),
        (
            [("a.ttl", "<a> <urn:b> 1 ."), (".namespaces", "")],
            3,
            "relative IRI <a> without a base",
        ),
        (
            [("a.ttl", INPUT), (".namespaces", "\nshop\n")],
            3,
            ".namespaces:2: the prefix has no namespace",
        ),
        (
            [
                ("a.ttl", INPUT),
                (".namespaces", "a http://x/\na http://y/\n"),
            ],
            3,
            ".namespaces:2: prefix 'a:' is <http://y/> here but <http://x/> \
             on line 1",
        ),
        ([("a.ttl", &deep), (".namespaces", "")], 6, "deep"),
    ] {
        let folder = repository(&files).await;
        let failed = folder.run(&["a.ttl"], "").await;
        assert_eq!((failed.code, failed.output.as_str()), (code, ""));
        assert!(
            failed.errors.contains(message),
            "{}",
            failed.errors
        );
        assert_eq!(folder.read("a.ttl").await, files[0].1);
        assert_eq!(folder.names().await.len(), 3);
    }
    let missing = repository(&[]).await.run(&["a.ttl"], "").await;
    assert_eq!(missing.code, 5);
}
