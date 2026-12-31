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
    graphfmt::{FormatError, Syntax, VersionedPart},
    rdf_structural_model::{Subject, Term},
    std::path::{Path, PathBuf},
};

/// The test documents of one folder with a manifest.
struct Suite {
    folder:    PathBuf,
    documents: Vec<String>,
    /// What the tests ask for, if it has a file.
    results:   Vec<String>,
}

impl Suite {
    const ACTION: &str =
        "http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#action";
    const ALL: [Syntax; 5] = [
        Syntax::Turtle,
        Syntax::RdfXml,
        Syntax::TriG,
        Syntax::NTriples,
        Syntax::NQuads,
    ];
    const BASE: &str = "http://manifest.example/";
    /// The documents with a part of RDF 1.2 and no `rdf:version="1.2"`. A
    /// reader has to ignore the part, so graphfmt would delete it.
    const REFUSED: [(&str, VersionedPart); 2] = [
        ("rdf12-xml-tt-01.rdf", VersionedPart::TripleTerm),
        ("rdf12-xml-dir-02.rdf", VersionedPart::Direction),
    ];
    const RESULT: &str =
        "http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#result";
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
        let files = |property: &str| -> Vec<String> {
            graph
                .iter()
                .filter(|triple| triple.predicate().as_str() == property)
                .filter(|triple| tests.contains(&triple.subject()))
                .filter_map(|triple| {
                    match triple.object() {
                        Term::Iri(file) => {
                            file.as_str().strip_prefix(Self::BASE)
                        },
                        _ => None,
                    }
                })
                .map(str::to_owned)
                .collect()
        };
        let (documents, results) = (files(Self::ACTION), files(Self::RESULT));
        Self { folder, documents, results }
    }

    /// Format every document in both syntaxes, starting from `syntax`.
    async fn check(&self, syntax: Syntax) -> usize {
        let formatter = Canonical::new();
        for name in &self.documents {
            let source = read(&self.folder.join(name)).await;
            let source = Self::with_base(name, &source, syntax);
            if let Some((_, part)) =
                Self::REFUSED.iter().find(|(it, _)| it == name)
            {
                for to in Self::ALL {
                    let refused = formatter.convert(&source, syntax, to).await;
                    let Err(FormatError::NeedsVersion { part: found, .. }) =
                        refused
                    else {
                        panic!("{name} to {to}: {refused:?}");
                    };
                    assert_eq!(found, *part, "{name} to {to}");
                }
                continue;
            }
            let graph = Graph::read_as(&source, syntax).await;
            // Only the notes are new, and a second run has none.
            let (output, notes) = formatter.with_notes(&source, syntax).await;
            let after = Graph::read_as(&output, syntax).await;
            let (again, more) = formatter.with_notes(&output, syntax).await;
            assert_eq!((again, more), (output, vec![]), "{name}");
            let before = Graph::read_as(&source, syntax).await;
            let before = before.with_notes(&notes).await;
            assert_eq!(
                after.lowered().fingerprint(),
                before.lowered().fingerprint(),
                "{name}"
            );
            for to in Self::ALL {
                let converted = formatter.convert(&source, syntax, to).await;
                let output = match converted {
                    Ok(output) => output,
                    // XML has no names for some properties, and no way to
                    // write some characters.
                    Err(FormatError::RdfXml(_)) if syntax != to => continue,
                    Err(FormatError::NamedGraph { .. })
                        if [Syntax::TriG, Syntax::NQuads].contains(&syntax) =>
                    {
                        assert!(![syntax, Syntax::TriG].contains(&to));
                        continue;
                    },
                    Err(FormatError::EmptyGraph { .. })
                        if (syntax, to) == (Syntax::TriG, Syntax::NQuads) =>
                    {
                        continue;
                    },
                    Err(error) => panic!("{name} to {to}: {error}"),
                };
                let after = Graph::read_as(&output, to).await;
                assert_eq!(
                    after.lowered().fingerprint(),
                    graph.lowered().fingerprint(),
                    "{name}"
                );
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
            // They have no relative IRIs.
            _ => source.to_owned(),
        }
    }

    /// The lines in order, with one label for every blank node.
    fn without_labels(text: &str) -> Vec<String> {
        let mut lines: Vec<_> = text
            .lines()
            .map(|line| {
                let words = line.split(' ').map(|word| {
                    if word.starts_with("_:") { "_:x" } else { word }
                });
                words.collect::<Vec<_>>().join(" ")
            })
            .collect();
        lines.sort_unstable();
        lines
    }

    /// Compare with the canonical lines that the tests ask for.
    async fn check_lines(&self, syntax: Syntax) -> usize {
        let formatter = Canonical::new();
        for (name, result) in self.documents.iter().zip(&self.results) {
            let source = read(&self.folder.join(name)).await;
            let expected = read(&self.folder.join(result)).await;
            let output = formatter.without_comments(&source, syntax).await;
            assert!(output.lines().is_sorted(), "{name}");
            // The canonical form has no order, and no labels of its own.
            assert_eq!(
                Self::without_labels(&output),
                Self::without_labels(&expected),
                "{name}"
            );
        }
        assert_eq!(self.results.len(), self.documents.len());
        self.documents.len()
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

#[tokio::test]
#[ignore = "needs a checkout of the W3C tests"]
async fn lines_keep_their_dataset() {
    for (name, kind, syntax, least) in [
        ("n-triples", "NTriples", Syntax::NTriples, 45),
        ("n-quads", "NQuads", Syntax::NQuads, 45),
    ] {
        let folders = [
            format!("rdf11/rdf-{name}"),
            format!("rdf12/rdf-{name}/syntax"),
        ];
        let folders = [&*folders[0], &*folders[1]];
        let kind = format!("#Test{kind}PositiveSyntax");
        let count = Suite::check_all(&folders, &[&kind], syntax).await;
        assert!(count >= least, "{count}");
    }
}

#[tokio::test]
#[ignore = "needs a checkout of the W3C tests"]
async fn lines_have_the_canonical_form() {
    for (name, kind, syntax) in [
        ("n-triples", "NTriples", Syntax::NTriples),
        ("n-quads", "NQuads", Syntax::NQuads),
    ] {
        let folder = format!("rdf12/rdf-{name}/c14n");
        let kind = format!("#Test{kind}PositiveC14N");
        let suite = Suite::open(&folder, &[&kind]).await;
        let count = suite.check_lines(syntax).await;
        println!("{folder}: {count} documents");
        assert!(count >= 20, "{count}");
    }
}
