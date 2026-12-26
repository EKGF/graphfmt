//! The command line for Notation3.

mod common;

use {
    common::{Folder, Ran, turtle::Canonical},
    graphfmt::{ExitCode, FormatError, Syntax},
};

const RULE: &str = "@prefix s: <http://example.com/shop#>.\n{ ?p s:price 1 \
                    }=>{ ?p a s:Bargain }.\n";
const FORMATTED: &str = "@prefix s: <http://example.com/shop#> .\n\n{ ?p \
                         s:price 1 } => { ?p a s:Bargain } .\n";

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
        folder.write(name, text).await;
    }
    folder
}

#[tokio::test]
async fn a_file_is_replaced_in_place() {
    let folder = repository(&[("a.n3", RULE)]).await;
    let check = folder.run(&["--check", "a.n3"], "").await;
    assert_eq!(check, ran(1, "a.n3\n", ""));
    assert_eq!(folder.read("a.n3").await, RULE);
    assert_eq!(folder.run(&["a.n3"], "").await, ran(0, "", ""));
    assert_eq!(folder.read("a.n3").await, FORMATTED);
    let check = folder.run(&["--check", "a.n3"], "").await;
    assert_eq!(check, ran(0, "", ""));
}

#[tokio::test]
async fn an_error_has_a_place_and_changes_nothing() {
    let text = "{ ?x a :A } => { ?x a } .\n";
    let folder = repository(&[("a.n3", text)]).await;
    let refused = folder.run(&["a.n3"], "").await;
    assert_eq!(
        refused,
        ran(3, "", "a.n3:1:23: error: expected a term\n")
    );
    assert_eq!(folder.read("a.n3").await, text);
}

#[tokio::test]
async fn it_is_not_converted() {
    let folder = repository(&[("a.n3", RULE), ("a.ttl", "")]).await;
    let message = "error: a file in Notation3 can have rules, which other \
                   formats cannot say, so graphfmt formats it but does not \
                   convert it\n";
    for (from, to) in [("a.n3", "b.ttl"), ("a.n3", "b.rdf"), ("a.ttl", "b.n3")]
    {
        let refused = folder.run(&[from, "--output", to], "").await;
        assert_eq!(refused, ran(2, "", &format!("{from}: {message}")));
    }
    assert_eq!(folder.names().await, [".git", "a.n3", "a.ttl"]);
    // Another file in the same format is no conversion.
    let copied = folder.run(&["a.n3", "--output", "b.n3"], "").await;
    assert_eq!(copied, ran(0, "", ""));
    assert_eq!(folder.read("b.n3").await, FORMATTED);
}

#[tokio::test]
async fn the_prefix_of_the_file_wins_unless_told_otherwise() {
    let names = "shop http://example.com/shop#\n";
    let folder = repository(&[(".namespaces", names), ("a.n3", RULE)]).await;
    assert_eq!(folder.run(&["a.n3"], "").await, ran(0, "", ""));
    assert_eq!(folder.read("a.n3").await, FORMATTED);
    let note =
        "a.n3: note: 's:' becomes 'shop:' for <http://example.com/shop#>\n";
    let changed = folder.run(&["--override-prefixes", "a.n3"], "").await;
    assert_eq!(changed, ran(0, "", note));
    assert_eq!(
        folder.read("a.n3").await,
        FORMATTED.replace("s:", "shop:")
    );
}

/// A prefix that a file declares twice, and two for one namespace.
#[tokio::test]
async fn overriding_works_wherever_the_declarations_are() {
    let names = "one http://e.x/1#\ntwo http://e.x/2#\n";
    let folder = repository(&[
        (".namespaces", names),
        (
            "a.n3",
            "@prefix p: <http://e.x/1#> .\np:a p:b p:c .\n\
             PREFIX p: <http://e.x/2#>\np:a p:b p:c .\n",
        ),
        (
            "b.n3",
            "# above\n@prefix p: <http://e.x/1#> . # first\n\
             # below\n@prefix q: <http://e.x/1#> . # second\n\
             p:a q:b :c .\n",
        ),
    ])
    .await;
    let files = ["--override-prefixes", "a.n3", "b.n3"];
    let changed = folder.run(&files, "").await;
    assert_eq!(changed.code, 0, "{}", changed.errors);
    assert_eq!(
        folder.read("a.n3").await,
        "@prefix one: <http://e.x/1#> .\n@prefix two: <http://e.x/2#> \
         .\n\none:a one:b one:c .\ntwo:a two:b two:c .\n"
    );
    assert_eq!(
        folder.read("b.n3").await,
        "# above\n# below\n# second\n@prefix one: <http://e.x/1#> . # \
         first\n\none:a one:b :c .\n"
    );
    let files = ["--check", "--override-prefixes", "a.n3", "b.n3"];
    assert_eq!(folder.run(&files, "").await, ran(0, "", ""));
}

/// `:a` without a declaration, and names without a colon, have no prefix that
/// could change.
#[tokio::test]
async fn overriding_leaves_names_without_a_declaration_alone() {
    let folder = repository(&[(".namespaces", "x http://e.x/2#\n")]).await;
    folder
        .write(
            "a.n3",
            "@prefix p: <http://e.x/1#> .\np:a :b :c .\n",
        )
        .await;
    folder
        .write(
            "b.n3",
            "@prefix : <http://e.x/2#> .\n@keywords a .\nx y :z .\n",
        )
        .await;
    for name in ["a.n3", "b.n3"] {
        let before = folder.read(name).await;
        let changed = folder.run(&["--override-prefixes", name], "").await;
        assert_eq!(changed.code, 0, "{}", changed.errors);
        let after = folder.read(name).await;
        let expected = common::facts::Facts::read(&before).await;
        assert_eq!(common::facts::Facts::read(&after).await, expected);
    }
}

#[tokio::test]
async fn comments_stay_comments_or_go() {
    let text =
        "@prefix : <urn:e:> .\n\n# about a\n:a :b :c . # yes\n\n\n# end\n";
    let folder = repository(&[("a.n3", text)]).await;
    let kept = "@prefix : <urn:e:> .\n\n# about a\n:a :b :c . # yes\n\n# end\n";
    assert_eq!(folder.run(&["a.n3"], "").await, ran(0, "", ""));
    assert_eq!(folder.read("a.n3").await, kept);
    let removed = folder.run(&["--remove-comments", "a.n3"], "").await;
    assert_eq!(removed, ran(0, "", ""));
    assert_eq!(
        folder.read("a.n3").await,
        "@prefix : <urn:e:> .\n\n:a :b :c .\n"
    );
}

/// The survey reads files that are graphs.
#[tokio::test]
async fn the_namespaces_command_leaves_it_alone() {
    let folder = repository(&[("a.n3", "this is not N3")]).await;
    let ran = folder.run(&["namespaces"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
}

/// Relative IRIs stay, so an address would do nothing.
#[tokio::test]
async fn an_address_is_refused() {
    let text = "<a> <#b> <../c> .\n";
    let folder = repository(&[("a.n3", text)]).await;
    let base = ["--base", "https://example.com/file"];
    let message = "error: Notation3 files take no address, because graphfmt \
                   leaves the IRIs in them as they are\n";
    let refused = folder.run(&[&base[..], &["a.n3"]].concat(), "").await;
    assert_eq!(refused, ran(2, "", &format!("a.n3: {message}")));
    assert_eq!(folder.read("a.n3").await, text);
    let input = [&base[..], &["--syntax", "n3"]].concat();
    let refused = folder.run(&input, text).await;
    assert_eq!(
        refused,
        ran(2, "", &format!("<stdin>: {message}"))
    );
    let kept = folder.run(&["--check", "a.n3"], "").await;
    assert_eq!(kept, ran(0, "", ""));
}

#[tokio::test]
async fn the_library_refuses_the_same() {
    let formatter = Canonical::new();
    let base = || Some("https://example.com/file".parse().unwrap());
    let (n3, turtle) = (Syntax::N3, Syntax::Turtle);
    let error = formatter.refusal((n3, n3), base()).await.unwrap();
    assert!(
        matches!(error, FormatError::UnusedBase(Syntax::N3)),
        "{error}"
    );
    assert_eq!(error.exit_code(), ExitCode::Usage);
    for syntaxes in [(n3, n3), (n3, turtle), (turtle, n3)] {
        let error = formatter.refusal(syntaxes, None).await.unwrap();
        assert!(
            matches!(error, FormatError::NoGraph(Syntax::N3)),
            "{error}"
        );
        assert_eq!(error.exit_code(), ExitCode::Usage);
    }
    assert!(formatter.refusal((turtle, turtle), base()).await.is_none());
}
