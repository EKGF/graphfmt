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

    async fn check_turtle(&self) -> usize {
        let formatter = Canonical::new();
        for name in &self.documents {
            let source = read(&self.folder.join(name)).await;
            let source =
                format!("@base <http://base.example/{name}> .{source}");
            let graph = Graph::read(&source).await;
            let output = formatter.format(&source).await.unwrap();
            let after = Graph::read(&output).await;
            assert_eq!(after.fingerprint(), graph.fingerprint(), "{name}");
            let again = formatter.format(&output).await.unwrap();
            assert_eq!(again, output, "{name}: a second run changes it");
        }
        self.documents.len()
    }
}

#[tokio::test]
#[ignore = "needs a checkout of the W3C tests"]
async fn turtle_documents_keep_their_graph() {
    let kinds = ["#TestTurtleEval", "#TestTurtlePositiveSyntax"];
    let mut count = 0;
    for folder in [
        "rdf11/rdf-turtle",
        "rdf12/rdf-turtle/eval",
        "rdf12/rdf-turtle/syntax",
    ] {
        let found = Suite::open(folder, &kinds).await.check_turtle().await;
        println!("{folder}: {found} documents");
        assert!(found > 0, "{folder}");
        count += found;
    }
    assert!(count >= 290, "{count}");
}
