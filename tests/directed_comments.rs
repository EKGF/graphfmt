//! Comments that can look different from what they say, because a character in
//! them changes the direction of the text.

mod common;

use common::Folder;

const ONE: &str = "this comment has a character that changes the direction of \
                   the text (U+202E), so it can look different from what it \
                   says";
const TWO: &str = "2 comments have a character that changes the direction of \
                   the text, so they can look different from what they say; \
                   this is the first one (U+202E)";
const TURTLE: &str = "PREFIX e: <http://e.x/>\n\ne:a e:p 1 . # \
                      one\u{200B}\ne:b e:p 2 . # \u{202E}owt\n# three \
                      \u{2066}x\u{2069}\n";

/// Each of them has the first such comment on its fourth line.
fn documents() -> [(&'static str, String); 9] {
    let lines = "<http://e.x/a> <http://e.x/p> \"1\" .\n# one\u{200B}\n\n\
                 <http://e.x/b> <http://e.x/p> \"2\" . # \u{202E}owt\n\
                 # three \u{2066}x\u{2069}\n";
    let functional =
        "Prefix(e:=<http://e.x/>)\nOntology(<http://e.x/o>\n\
         Declaration(Class(e:a)) # one\u{200B}\nDeclaration(Class(e:b)) # \
         \u{202E}owt\n# three \u{2066}x\u{2069}\nDeclaration(Class(e:c))\n)\n";
    let rdf_xml = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-\
                   syntax-ns#\"\n xmlns:e=\"http://e.x/\">\n<!-- one\n \
                   \u{202E}owt -->\n\n<rdf:Description \
                   rdf:about=\"http://e.x/a\"><e:p>1</e:p></rdf:Description>\n\
                   <!-- three \u{2066}x\u{2069} -->\n</rdf:RDF>\n";
    let owl_xml = "<Ontology xmlns=\"http://www.w3.org/2002/07/owl#\" \
                   ontologyIRI=\"http://e.x/o\"><Prefix name=\"e\" \
                   IRI=\"http://e.x/\"/>\n<Declaration><Class \
                   IRI=\"http://e.x/a\"/></Declaration> <!-- one\u{200B} \
                   -->\n<Declaration><Class IRI=\"http://e.x/b\"/>\
                   </Declaration>\n<!-- \u{202E}owt -->\n<!-- three \
                   \u{2066}x\u{2069} -->\n<Declaration><Class \
                   IRI=\"http://e.x/c\"/></Declaration>\n</Ontology>\n";
    let manchester =
        "Prefix: e: <http://e.x/>\nOntology: <http://e.x/o>\nClass: e:a # \
         one\u{200B}\nClass: e:b # \u{202E}owt\n# three \
         \u{2066}x\u{2069}\nClass: e:c\n";
    [
        ("a.ttl", TURTLE.to_owned()),
        ("a.trig", TURTLE.to_owned()),
        ("a.n3", TURTLE.to_owned()),
        ("a.nt", lines.to_owned()),
        ("a.nq", lines.to_owned()),
        ("a.ofn", functional.to_owned()),
        ("a.owx", owl_xml.to_owned()),
        ("a.omn", manchester.to_owned()),
        ("a.rdf", rdf_xml.to_owned()),
    ]
}

#[tokio::test]
async fn every_format_warns_once_and_keeps_them() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (name, text) in documents() {
        folder.write(name, &text).await;
        let ran = folder.run(&[name], "").await;
        assert_eq!(ran.errors, format!("{name}:4: warning: {TWO}\n"));
        assert_eq!(ran.code, 0, "{name}");
        let formatted = folder.read(name).await;
        for comment in ["\u{202E}owt", "three \u{2066}x\u{2069}"] {
            assert!(formatted.contains(comment), "{formatted}");
        }
        // It is formatted now, and the warning does not change that.
        let check = folder.run(&["--check", name], "").await;
        assert_eq!(
            (check.code, check.output.as_str()),
            (0, ""),
            "{name}"
        );
        assert!(check.errors.ends_with(&format!("warning: {TWO}\n")));
        assert_eq!(
            check.errors.lines().count(),
            1,
            "{}",
            check.errors
        );
        let removed = folder.run(&["--remove-comments", name], "").await;
        assert_eq!((removed.code, removed.errors.as_str()), (0, ""));
    }
}

#[tokio::test]
async fn a_converted_document_has_them_too() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("a.ttl", TURTLE).await;
    for target in ["b.trig", "b.nt", "b.nq", "b.rdf"] {
        let ran = folder.run(&["a.ttl", "--output", target], "").await;
        assert_eq!(ran.errors, format!("a.ttl:4: warning: {TWO}\n"));
        assert_eq!(ran.code, 0, "{target}");
    }
}

/// The marks for Arabic and Hebrew are no surprise, and the other invisible
/// characters hide nothing.
#[tokio::test]
async fn other_invisible_characters_give_no_warning() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (name, text) in documents() {
        let text = text
            .replace('\u{202E}', "\u{200E}\u{200F}\u{61C}\u{200D}")
            .replace(['\u{2066}', '\u{2069}'], "\u{2060}\u{FEFF}");
        folder.write(name, &text).await;
        let ran = folder.run(&[name], "").await;
        assert_eq!((ran.code, ran.errors.as_str()), (0, ""), "{name}");
    }
}

/// In the string of a note, the character is a code, which everybody sees.
#[tokio::test]
async fn a_comment_that_becomes_a_note_gives_no_warning() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let text = "PREFIX e: <http://e.x/>\n\n# Do not \u{202E}sell this \
                one.\ne:a e:p 1 .\n";
    folder.write("a.ttl", text).await;
    let kept = folder
        .run(
            &["--keep-comments", "a.ttl", "--output", "b.ttl"],
            "",
        )
        .await;
    let warning = format!("a.ttl:3: warning: {ONE}\n");
    assert_eq!((kept.code, kept.errors), (0, warning));
    let ran = folder.run(&["a.ttl"], "").await;
    let note = "a.ttl:3: note: this comment is now a skos:editorialNote of \
                <http://e.x/a>\n";
    assert_eq!((ran.code, ran.errors.as_str()), (0, note));
    let formatted = folder.read("a.ttl").await;
    assert!(
        formatted.contains("Do not \\u202Esell"),
        "{formatted}"
    );
}

/// The layout of FIBO has no comments, and says so.
#[tokio::test]
async fn a_comment_that_is_left_out_gives_no_warning() {
    let folder = Folder::new().await;
    let [.., (name, text)] = documents();
    folder.write(name, &text).await;
    let ran = folder.run(&["--fibo", name], "").await;
    let left_out =
        "a.rdf:3: warning: the --fibo layout leaves out 2 comments\n";
    assert_eq!((ran.code, ran.errors.as_str()), (0, left_out));
}
