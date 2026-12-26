//! Formats every valid document of the W3C tests for RDF.
//!
//! Needs `GRAPHFMT_W3C_DIR`, a git checkout of <https://github.com/w3c/rdf-tests>
//! (`.scripts/fetch-w3c.sh` makes one):
//! `cargo test --test w3c -- --ignored --nocapture`.

mod common;

use {
    common::{
        read,
        turtle::{Canonical, Graph},
    },
    graphfmt::{FormatError, Syntax},
    rdf_structural_model::{Subject, Term},
    std::path::{Path, PathBuf},
};

/// The test documents of one folder with a manifest.
struct Suite {
    folder:    PathBuf,
    documents: Vec<String>,
}

impl Suite {
    const ACTION: &str =
        "http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#action";
    const BASE: &str = "http://manifest.example/";
    const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

    /// The documents of the tests of `kinds` in the folder `name`.
    async fn open(name: &str, kinds: &[&str]) -> Self {
        let root = std::env::var_os("GRAPHFMT_W3C_DIR")
            .expect("GRAPHFMT_W3C_DIR names a checkout of rdf-tests");
        let folder = Path::new(&root).join("rdf").join(name);
        let manifest = read(&folder.join("manifest.ttl")).await;
        let manifest = format!("@base <{}> .\n{manifest}", Self::BASE);
        let graph = Graph::read(&manifest).await;
        let tests: Vec<&Subject> = graph
            .iter()
            .filter(|triple| triple.predicate().as_str() == Self::TYPE)
            .filter(|triple| {
                match triple.object() {
                    Term::Iri(kind) => {
                        kinds.iter().any(|it| kind.as_str().ends_with(it))
                    },
                    _ => false,
                }
            })
            .map(rdf_structural_model::Triple::subject)
            .collect();
        let documents = graph
            .iter()
            .filter(|triple| triple.predicate().as_str() == Self::ACTION)
            .filter(|triple| tests.contains(&triple.subject()))
            .filter_map(|triple| {
                match triple.object() {
                    Term::Iri(file) => file.as_str().strip_prefix(Self::BASE),
                    _ => None,
                }
            })
            .map(str::to_owned)
            .collect();
        Self { folder, documents }
    }

    /// Format every document in both syntaxes, starting from `syntax`.
    async fn check(&self, syntax: Syntax) -> usize {
        let formatter = Canonical::new();
        for name in &self.documents {
            let source = read(&self.folder.join(name)).await;
            let source = Self::with_base(name, &source, syntax);
            let graph = Graph::read_as(&source, syntax).await;
            // Only the notes are new, and a second run has none.
            let (output, notes) = formatter.with_notes(&source, syntax).await;
            let after = Graph::read_as(&output, syntax).await;
            let (again, more) = formatter.with_notes(&output, syntax).await;
            assert_eq!((again, more), (output, vec![]), "{name}");
            let before = Graph::read_as(&source, syntax).await;
            let before = before.with_notes(&notes).await;
            assert_eq!(
                after.fingerprint(),
                before.fingerprint(),
                "{name}"
            );
            for to in [Syntax::Turtle, Syntax::RdfXml, Syntax::TriG] {
                let converted = formatter.convert(&source, syntax, to).await;
                let output = match converted {
                    Ok(output) => output,
                    // XML has no names for some properties, and no way to
                    // write some characters.
                    Err(FormatError::RdfXml(_)) if syntax != to => continue,
                    Err(FormatError::NamedGraph { .. })
                        if syntax == Syntax::TriG =>
                    {
                        assert!(source.contains('{'), "{name}");
                        continue;
                    },
                    Err(error) => panic!("{name} to {to}: {error}"),
                };
                let after = Graph::read_as(&output, to).await;
                assert_eq!(after.fingerprint(), graph.fingerprint(), "{name}");
                let again = formatter.convert(&output, to, to).await.unwrap();
                assert_eq!(again, output, "{name}: a second run changes it");
            }
        }
        self.documents.len()
    }

    /// The document with the base that the test gives it, if it has none.
    fn with_base(name: &str, source: &str, syntax: Syntax) -> String {
        let base = format!("http://base.example/{name}");
        match syntax {
            Syntax::Turtle | Syntax::TriG => {
                format!("@base <{base}> .{source}")
            },
            Syntax::RdfXml => {
                let mut root = 0;
                loop {
                    root += source[root..].find('<').unwrap();
                    let markup = &source[root + 1..];
                    if markup.starts_with("!--") {
                        root += markup.find("-->").unwrap();
                    } else if markup.starts_with(char::is_alphabetic) {
                        break;
                    }
                    root += 1;
                }
                let (before, tag) = source.split_at(root);
                let end = tag.find([' ', '\n', '\r', '\t', '/', '>']);
                let (name, rest) = tag.split_at(end.unwrap());
                if rest.split('>').next().unwrap().contains("xml:base") {
                    return source.to_owned();
                }
                format!("{before}{name} xml:base=\"{base}\"{rest}")
            },
            other => panic!("no W3C tests for {other}"),
        }
    }

    async fn check_all(
        folders: &[&str],
        kinds: &[&str],
        syntax: Syntax,
    ) -> usize {
        let mut count = 0;
        for folder in folders {
            let found = Self::open(folder, kinds).await.check(syntax).await;
            println!("{folder}: {found} documents");
            assert!(found > 0, "{folder}");
            count += found;
        }
        count
    }
}

#[tokio::test]
#[ignore = "needs a checkout of the W3C tests"]
async fn turtle_documents_keep_their_graph() {
    let folders = [
        "rdf11/rdf-turtle",
        "rdf12/rdf-turtle/eval",
        "rdf12/rdf-turtle/syntax",
    ];
    let kinds = ["#TestTurtleEval", "#TestTurtlePositiveSyntax"];
    let count = Suite::check_all(&folders, &kinds, Syntax::Turtle).await;
    assert!(count >= 290, "{count}");
}

#[tokio::test]
#[ignore = "needs a checkout of the W3C tests"]
async fn rdf_xml_documents_keep_their_graph() {
    let folders = ["rdf11/rdf-xml", "rdf12/rdf-xml/eval"];
    let kinds = ["#TestXMLEval"];
    let count = Suite::check_all(&folders, &kinds, Syntax::RdfXml).await;
    assert!(count >= 130, "{count}");
}

#[tokio::test]
#[ignore = "needs a checkout of the W3C tests"]
async fn trig_documents_keep_their_dataset() {
    let folders = [
        "rdf11/rdf-trig",
        "rdf12/rdf-trig/eval",
        "rdf12/rdf-trig/syntax",
    ];
    let kinds = ["#TestTrigEval", "#TestTrigPositiveSyntax"];
    let count = Suite::check_all(&folders, &kinds, Syntax::TriG).await;
    assert!(count >= 290, "{count}");
}
