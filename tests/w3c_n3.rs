//! Formats every document of the W3C tests for Notation3.
//!
//! Needs `GRAPHFMT_N3_DIR`, a git checkout of <https://github.com/w3c/N3>
//! (`.scripts/fetch-n3.sh` makes one):
//! `cargo test --test w3c_n3 -- --ignored --nocapture`.

mod common;

use {
    common::{Folder, facts::Facts, turtle::Graph},
    rdf_structural_model::{Subject, Term},
    std::path::{Path, PathBuf},
};

/// The documents in the tests.
struct Suite {
    root: PathBuf,
}

impl Suite {
    /// How many documents go to one command.
    const BATCH: usize = 50;

    fn open() -> Self {
        let root = std::env::var_os("GRAPHFMT_N3_DIR")
            .expect("GRAPHFMT_N3_DIR names a checkout of w3c/N3");
        Self { root: Path::new(&root).join("tests") }
    }

    /// All documents, also those that no manifest names.
    async fn documents(&self) -> Vec<PathBuf> {
        let mut folders = vec![self.root.clone()];
        let mut documents = Vec::new();
        while let Some(folder) = folders.pop() {
            let mut entries =
                async_fs_io::DirectoryReader::open(&folder).await.unwrap();
            while let Some(entry) = entries.next().await.unwrap() {
                let path = entry.path().to_owned();
                if entry.kind() == async_fs_io::DirectoryEntryKind::Directory {
                    folders.push(path);
                } else if path.extension().is_some_and(|it| it == "n3") {
                    documents.push(path);
                }
            }
        }
        documents.sort();
        documents
    }

    /// The documents that a manifest says are valid, or not valid.
    async fn syntax_tests(&self, kind: &str) -> Vec<PathBuf> {
        const BASE: &str = "http://manifest.example/";
        let folder = self.root.join("N3Tests");
        let manifest = common::read(&folder.join("manifest-parser.ttl")).await;
        let manifest = format!("@base <{BASE}> .\n{manifest}");
        let graph = Graph::read(&manifest).await;
        let tests: Vec<&Subject> = graph
            .iter()
            .filter(|it| {
                matches!(it.object(), Term::Iri(it) if it.as_str().ends_with(kind))
            })
            .map(rdf_structural_model::Triple::subject)
            .collect();
        graph
            .iter()
            .filter(|it| it.predicate().as_str().ends_with("#action"))
            .filter(|it| tests.contains(&it.subject()))
            .filter_map(|it| {
                match it.object() {
                    Term::Iri(file) => file.as_str().strip_prefix(BASE),
                    _ => None,
                }
            })
            .map(|file| folder.join(file))
            .collect()
    }
}

/// The tests say that these are not valid. The codec reads them: most have
/// older syntax that is still in use.
const READ_ANYWAY: [&str; 8] = [
    "graph/empty_graph.n3",
    "cwm_syntax/keywords1.n3",
    "cwm_syntax/keywords2.n3",
    "cwm_syntax/qual-after-user.n3",
    "cwm_syntax/this-quantifiers-ref.n3",
    "cwm_syntax/trailing-semicolon-ref.nt",
    "extra/bad_prefix2.n3",
    "new_syntax/caret_pos.n3",
];

/// What is valid is formatted, says the same, and does not change again. What
/// is not valid stays as it is.
#[tokio::test]
#[ignore = "needs a checkout of the W3C tests"]
async fn every_document_says_the_same() {
    let suite = Suite::open();
    let documents = suite.documents().await;
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let (mut valid, mut invalid) = (0, 0);
    for batch in documents.chunks(Suite::BATCH) {
        let mut texts = Vec::new();
        for (index, path) in batch.iter().enumerate() {
            // Some documents are not UTF-8, on purpose.
            let bytes = async_fs_io::read_bounded(path, 1 << 26).await;
            let Ok(text) = String::from_utf8(bytes.unwrap()) else {
                continue;
            };
            let name = format!("{index}.n3");
            folder.write(&name, &text).await;
            texts.push((name, path, text));
        }
        let names: Vec<&str> =
            texts.iter().map(|(name, ..)| name.as_str()).collect();
        let ran = folder.run(&names, "").await;
        let mut formatted = vec!["--check"];
        for (name, path, before) in &texts {
            let after = folder.read(name).await;
            let error = format!("{name}:");
            let mut errors = ran.errors.lines();
            let error = errors.find(|line| {
                line.starts_with(&error) && line.contains(" error: ")
            });
            if let Some(facts) = Facts::try_read(before).await {
                assert_eq!(error, None, "{path:?}");
                assert_eq!(Facts::read(&after).await, facts, "{path:?}");
                formatted.push(name);
                valid += 1;
            } else {
                assert!(error.is_some(), "{path:?}");
                assert_eq!(&after, before, "{path:?}");
                invalid += 1;
            }
        }
        // Two namespaces that are almost equal are reported each time.
        let check = folder.run(&formatted, "").await;
        assert_eq!(check.output, "", "a second run changes these");
    }
    println!("{valid} valid documents, and {invalid} others");
    assert!(valid >= 1300, "{valid}");
}

#[tokio::test]
#[ignore = "needs a checkout of the W3C tests"]
async fn the_manifest_agrees_about_what_is_valid() {
    let suite = Suite::open();
    for (kind, code) in
        [("#TestN3PositiveSyntax", 0), ("#TestN3NegativeSyntax", 3)]
    {
        let documents = suite.syntax_tests(kind).await;
        assert!(
            documents.len() > 20,
            "{kind}: {}",
            documents.len()
        );
        let folder = Folder::new().await;
        folder.write(".git", "").await;
        for path in documents {
            let bytes = async_fs_io::read_bounded(&path, 1 << 26).await;
            let copy = folder.path("a.n3");
            async_fs_io::write_bytes(&copy, &bytes.unwrap())
                .await
                .unwrap();
            let ran = folder.run(&["a.n3"], "").await;
            let is_read = READ_ANYWAY.iter().any(|it| path.ends_with(it));
            let code = if is_read { 0 } else { code };
            assert_eq!(ran.code, code, "{path:?}: {}", ran.errors);
        }
    }
}
