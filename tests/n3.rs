//! The layout of Notation3.

mod common;

use {
    common::{Folder, Ran, facts::Facts},
    rdf_canonical_form::InvisibleCharacters,
    std::path::Path,
};

const N3: &[&str] = &["--syntax", "n3"];

/// Format standard input.
async fn format(text: &str) -> Ran {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.run(N3, text).await
}

/// Format `text`, which gives no messages, and check that a second run changes
/// nothing and that the document says the same.
async fn formatted(text: &str) -> String {
    let ran = format(text).await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""), "{text}");
    let again = format(&ran.output).await;
    assert_eq!(again, ran, "a second run changes it");
    let (before, after) = (
        Facts::read(text).await,
        Facts::read(&ran.output).await,
    );
    assert_eq!(before, after, "{text}");
    ran.output
}

#[tokio::test]
async fn the_fixtures_have_their_layout() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/n3");
    let folder = root.join("in");
    let mut entries =
        async_fs_io::DirectoryReader::open(&folder).await.unwrap();
    let mut count = 0;
    while let Some(entry) = entries.next().await.unwrap() {
        let name = entry.name();
        let input = common::read(&folder.join(name)).await;
        let expected = common::read(&root.join("out").join(name)).await;
        assert_eq!(formatted(&input).await, expected, "{name:?}");
        count += 1;
    }
    assert!(count >= 14, "{count}");
}

#[tokio::test]
async fn both_sides_of_a_rule_look_the_same() {
    let rule = "{ ?a <urn:p> ?b . ?b <urn:p> ?c } => { ?a <urn:p> ?c } .";
    assert_eq!(
        formatted(rule).await,
        "{\n    ?a <urn:p> ?b .\n    ?b <urn:p> ?c .\n} => {\n    ?a <urn:p> \
         ?c .\n} .\n"
    );
}

#[tokio::test]
async fn a_comment_stays_between_the_same_two_terms() {
    for (text, expected) in [
        (
            "{ <a> <b> <c> } # one\n=> { <d> <e> <f> } .",
            "{\n    <a> <b> <c> .\n} # one\n=> {\n    <d> <e> <f> .\n} .\n",
        ),
        (
            "{ <a> <b> <c>\n} \n # one\n # two\n => { <d> <e> <f> } .",
            "{\n    <a> <b> <c> .\n}\n# one\n# two\n=> {\n    <d> <e> <f> \
             .\n} .\n",
        ),
        (
            "{ <a> <b> <c> # in\n } =>\n # one\n { <d> <e> <f> } .",
            "{\n    <a> <b> <c> . # in\n} =>\n# one\n{\n    <d> <e> <f> .\n} \
             .\n",
        ),
        // The new separator goes before the comment.
        (
            "<a> <b> <c> # one\n; <d> <e> # two\n .",
            "<a>\n    <b> <c> ; # one\n    <d> <e> ; # two\n.\n",
        ),
        (
            "<a> <b> <c> ; # one\n # two\n .",
            "<a> <b> <c> ; # one\n    # two\n.\n",
        ),
    ] {
        assert_eq!(formatted(text).await, expected);
    }
    let path = "<a> # one\n ! # two\n <c> <d> <e> .";
    assert_eq!(
        formatted(path).await,
        "<a> # one\n    ! # two\n    <c> <d> <e> .\n"
    );
}

/// 120 columns fit, with the period.
#[tokio::test]
async fn a_line_has_at_most_120_columns() {
    let rule = |length: usize| {
        format!(
            "{{ ?x <urn:p> 1 }} => {{ ?x <urn:q> \"{:é<length$}\" }} .",
            ""
        )
    };
    let fixed = rule(0).chars().count();
    let fits = rule(120 - fixed);
    assert_eq!(fits.chars().count(), 120);
    assert_eq!(formatted(&fits).await, format!("{fits}\n"));
    let long = formatted(&rule(121 - fixed)).await;
    assert_eq!(long.lines().count(), 5, "{long}");
}

#[tokio::test]
async fn line_ends_of_windows_stay_in_strings_only() {
    let text =
        "<a> <b> \"\"\"one\r\ntwo\"\"\" . # c\r\n\r\n\r\n<d> <e> 1 .\r\n";
    assert_eq!(
        formatted(text).await,
        "<a> <b> \"\"\"one\r\ntwo\"\"\" . # c\n\n<d> <e> 1 .\n"
    );
}

#[tokio::test]
async fn a_byte_order_mark_goes() {
    let ran = format("\u{feff}<a> <b> <c> .\n").await;
    assert_eq!(ran.output, "<a> <b> <c> .\n");
}

/// Declarations move only if every name still means the same.
#[tokio::test]
async fn declarations_stay_if_moving_them_changes_the_meaning() {
    for text in [
        // Declared twice.
        "@prefix b: <urn:1:> .\n@prefix b: <urn:2:> .\nb:a b:b b:c .\n",
        // The empty prefix means something else before its declaration.
        ":a :b :c .\n@prefix : <urn:1:> .\n:a :b :c .\n",
        // A base in between.
        "@prefix b: <#> .\n@base <http://e.x/> .\n@prefix a: <#> .\nb:a a:b \
         b:c .\n",
        "<a> <b> <c> .\n@base <http://e.x/> .\n<a> <b> <c> .\n",
        // In a formula.
        "<a> <b> {\n    @prefix b: <urn:1:> .\n    b:a b:b b:c .\n} \
         .\n@prefix a: <urn:2:> .\n",
    ] {
        assert_eq!(formatted(text).await, text);
    }
}

/// Memory does not depend on how deep or how long a statement is.
#[tokio::test]
async fn deep_and_long_statements_are_formatted() {
    let deep = format!(
        "<a> <b> {}{} .",
        "( ".repeat(500),
        ") ".repeat(500)
    );
    formatted(&deep).await;
    let long = format!(
        "<a> <b> {{ {} }} , 1 ; <c> 2 .",
        "<d> <e> ( 1 2 ) . ".repeat(20_000)
    );
    formatted(&long).await;
    let values = format!("<a> <b> 0{} .", " , 1".repeat(50_000));
    formatted(&values).await;
    let comments = format!("<a> <b> 1 {}.", "# more\n".repeat(20_000));
    formatted(&comments).await;
}

#[tokio::test]
async fn a_document_that_nests_too_deep_is_refused() {
    let deep = "( ".repeat(10_000);
    let ran = format(&format!("<a> <b> {deep}")).await;
    assert_eq!((ran.code, ran.output.as_str()), (6, ""));
}

#[tokio::test]
async fn a_triple_in_brackets_stays_on_a_line() {
    let name = "n".repeat(40);
    let long = format!("<urn:{name}> <urn:{name}> <urn:{name}>");
    for (open, close) in [("<<(", ")>>"), ("<<", ">>")] {
        let short = format!("<a> <b> {open} <c> <d> <e> {close} .\n");
        assert_eq!(formatted(&short).await, short);
        assert_eq!(
            formatted(&format!("<a> <b> {open}{long}{close} .")).await,
            format!("<a>\n    <b> {open} {long} {close} ;\n.\n")
        );
    }
}

#[tokio::test]
async fn a_version_only_moves_if_nothing_comes_before_it() {
    let prefix = "@prefix ex: <http://example.org/> .\n";
    let one = "@version \"1.2\" .\n";
    let fact = "ex:a ex:b ex:c .\n";
    for (text, expected) in [
        (
            format!("{prefix}VERSION \"1.2\" {fact}"),
            format!("{one}{prefix}\n{fact}"),
        ),
        // Only what comes behind it has this version.
        (
            format!("{prefix}{fact}VERSION \"1.2\" {fact}"),
            format!("{prefix}\n{fact}{one}{fact}"),
        ),
        // The second one holds for the statement.
        (
            format!("{one}@version \"1.1\" .\n{prefix}{fact}"),
            format!("{one}{prefix}\n@version \"1.1\" .\n{fact}"),
        ),
        // Here the prefixes do not move, and so neither does the version.
        (
            format!("{prefix}VERSION \"1.2\"\n{fact}{prefix}{fact}"),
            format!("{prefix}{one}{fact}{prefix}{fact}"),
        ),
    ] {
        assert_eq!(formatted(&text).await, expected, "{text}");
    }
}

#[tokio::test]
async fn names_in_triples_get_the_prefixes_of_the_project() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder
        .write(".namespaces", "ex http://example.org/\n")
        .await;
    let text = "@prefix e: <http://example.org/> .\n<< e:a e:b e:c ~ e:d >> \
                e:p <<( e:a e:b \"c\"^^e:t )>> ~ e:r {| e:q e:z |} .\n";
    let ran = folder
        .run(&["--syntax", "n3", "--override-prefixes"], text)
        .await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    assert_eq!(
        ran.output,
        text.replace(" e:", " ex:")
            .replace("^^e:", "^^ex:")
            .replace("\n<<", "\n\n<<")
    );
}

#[tokio::test]
async fn a_relative_namespace_depends_on_the_base_before_it() {
    // The second declaration stands for something else than the first one.
    let text = "@prefix a: <x#> .\n@base <data/> .\n@prefix b: <x#> .\na:one \
                b:two <three> .\n";
    assert_eq!(formatted(text).await, text);
}

/// Every character that is written as a code, but for those that stay as the
/// author wrote them: tab, line feed and carriage return.
fn invisible() -> impl Iterator<Item = char> {
    ('\0'..=char::MAX).filter(|character| {
        InvisibleCharacters::contains(*character) &&
            !matches!(character, '\t' | '\n' | '\r')
    })
}

#[tokio::test]
async fn invisible_characters_in_strings_become_codes() {
    let mut text = String::new();
    let mut expected = String::new();
    for character in invisible() {
        let code = match character {
            '\u{8}' => "\\b".to_owned(),
            '\u{C}' => "\\f".to_owned(),
            _ => format!("\\u{:04X}", u32::from(character)),
        };
        for quotes in ["\"", "'", "\"\"\"", "'''"] {
            let line = |it: &str| {
                format!("<a> <b> {quotes}{it}x {it}{it}é{it}{quotes} .\n")
            };
            text.push_str(&line(&character.to_string()));
            expected.push_str(&line(&code));
        }
    }
    assert_eq!(formatted(&text).await, expected);
}

/// An IRI cannot have controls or marks around annotations.
#[tokio::test]
async fn invisible_characters_in_iris_become_codes() {
    let mut text = String::new();
    let mut expected = String::new();
    let mut count = 0;
    for character in invisible() {
        let line = |it: &str| {
            format!("<urn:{it}a{it}> <b> \"c\"^^<urn:{it}{it}t> .\n")
        };
        let raw = line(&character.to_string());
        if Facts::try_read(&raw).await.is_none() {
            assert_ne!(format(&raw).await.code, 0, "{raw:?}");
            continue;
        }
        text.push_str(&raw);
        expected.push_str(&line(&format!("\\u{:04X}", u32::from(character))));
        count += 1;
    }
    // U+200B, U+2028 to U+202E, U+2060, U+2066 to U+2069 and U+FEFF.
    assert_eq!(count, 14);
    assert_eq!(formatted(&text).await, expected);
}

#[tokio::test]
async fn a_declaration_has_codes_too() {
    let raw = "@prefix p: <urn:\u{200B}#> .\n@base <http://e.x/\u{2060}/> \
               .\np:a <b> <c> .\n";
    let expected = "@base <http://e.x/\\u2060/> .\n@prefix p: <urn:\\u200B#> \
                    .\n\np:a <b> <c> .\n";
    assert_eq!(formatted(raw).await, expected);
    // These stay where they are.
    let raw = "p:a <b> <c> .\n@prefix p: <urn:\u{200B}#> .\n";
    let declared = format!("@prefix p: <urn:1> .\n{raw}");
    assert_eq!(
        formatted(&declared).await,
        declared.replace('\u{200B}', "\\u200B")
    );
}

#[tokio::test]
async fn what_text_needs_and_what_has_a_code_stays() {
    for kept in [
        // Soft hyphen, joiners and direction marks.
        "\u{AD}",
        "\u{200C}",
        "\u{200D}",
        "\u{61C}",
        "\u{200E}",
        "\u{200F}",
        // Codes in any form.
        "\\u200B",
        "\\u200b",
        "\\U0000200B",
        "\\u0041",
    ] {
        let text = format!("<urn:x{kept}y> <b> \"x{kept}y\" .\n");
        assert_eq!(formatted(&text).await, text);
    }
    for kept in ["\t", "\\t", "\\n", "\\\\u200B", "\\\""] {
        let text = format!("<a> <b> \"x{kept}y\" .\n");
        assert_eq!(formatted(&text).await, text);
    }
    for text in [
        "<a> <b> \"\"\"x\r\ny\tz\n\"\"\" .\n",
        "# one\u{200B}\n<a> <b> 1 . # two\u{2060}\n",
    ] {
        assert_eq!(formatted(text).await, text);
    }
    // This one gives a warning.
    let text = "<a> <b> 1 . # one\u{202E}\n";
    assert_eq!(format(text).await.output, text);
}

/// A name has no codes. These are the characters of the list that each kind
/// can have.
#[tokio::test]
async fn invisible_characters_in_names_stay() {
    let marks = "\u{FEFF}\u{FFF9}\u{FFFA}\u{FFFB}";
    for (start, end, expected) in [
        // This name stands for an IRI, which cannot have the other three.
        (
            "@prefix p: <urn:p#> .\n\np:a",
            "b <b> 1 .\n",
            "\u{FEFF}",
        ),
        (
            "@prefix a",
            "b: <urn:p#> .\n\n<a> <b> 1 .\n",
            marks,
        ),
        ("<a> <b> ?a", "b .\n", marks),
        ("<a> <b> _:a", "b .\n", marks),
    ] {
        let mut allowed = String::new();
        for character in invisible() {
            let text = format!("{start}{character}{end}");
            if Facts::try_read(&text).await.is_none() {
                assert_ne!(format(&text).await.code, 0, "{text:?}");
                continue;
            }
            assert_eq!(formatted(&text).await, text);
            allowed.push(character);
        }
        assert_eq!(allowed, expected, "{start}");
    }
}

/// The length of a line is that with the codes, or a second run would break
/// it.
#[tokio::test]
async fn codes_count_for_the_length_of_a_line() {
    let rule = |length: usize, it: &str| {
        let text = "é".repeat(length);
        format!("{{ ?x <urn:p> 1 }} => {{ ?x <urn:q> \"{text}{it}\" }} .")
    };
    let fixed = rule(0, "\\u200B").chars().count();
    let fits = formatted(&rule(120 - fixed, "\u{200B}")).await;
    assert_eq!(fits.lines().count(), 1, "{fits}");
    let long = formatted(&rule(121 - fixed, "\u{200B}")).await;
    assert_eq!(long.lines().count(), 5, "{long}");
}
