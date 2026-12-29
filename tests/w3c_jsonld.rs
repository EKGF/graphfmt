//! Converts the documents of the W3C tests for JSON-LD, there and back.
//!
//! Needs `GRAPHFMT_JSONLD_DIR`, a git checkout of
//! <https://github.com/w3c/json-ld-api> (`.scripts/fetch-jsonld.sh` makes
//! one): `cargo test --test w3c_jsonld -- --ignored --nocapture`.

mod common;

use {
    common::{Folder, turtle::Graph},
    graphfmt::Syntax,
    serde_json::Value,
    std::{
        collections::BTreeMap,
        fmt::Write as _,
        path::{Path, PathBuf},
    },
};

/// The tests that give the statements of a document.
struct Suite {
    root:   PathBuf,
    base:   String,
    tests:  Vec<Value>,
    folder: Folder,
}

/// What became of a test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    /// The statements are those that the test asks for.
    Same,
    /// graphfmt refuses what the test wants to be dropped.
    Loss,
    /// graphfmt refuses what is not valid, as the test asks.
    Refused,
    /// The test has a setting that graphfmt has not.
    Setting,
    /// graphfmt accepts what the test wants to be refused.
    Accepted,
    /// graphfmt refuses what the test wants to be read.
    Failed,
    /// The statements are other ones.
    Other,
}

impl Suite {
    /// The settings of a test that graphfmt has no option for.
    const SETTINGS: [&str; 4] = [
        "expandContext",
        "produceGeneralizedRdf",
        "rdfDirection",
        "useJCS",
    ];

    async fn open() -> Self {
        let root = std::env::var_os("GRAPHFMT_JSONLD_DIR")
            .expect("GRAPHFMT_JSONLD_DIR names a checkout of json-ld-api");
        let root = Path::new(&root).join("tests");
        let manifest = common::read(&root.join("toRdf-manifest.jsonld")).await;
        let mut manifest: Value = serde_json::from_str(&manifest).unwrap();
        let tests = manifest["sequence"].take();
        let folder = Folder::new().await;
        folder.write(".git", "").await;
        let base = manifest["baseIri"].as_str().unwrap().to_owned();
        let suite = Self {
            root,
            base,
            tests: tests.as_array().unwrap().clone(),
            folder,
        };
        suite.name_contexts().await;
        suite
    }

    /// A `.namespaces` file that names every file as the copy of a context.
    async fn name_contexts(&self) {
        let mut lines = String::new();
        let mut folders = vec![self.root.join("toRdf")];
        while let Some(folder) = folders.pop() {
            let mut entries =
                async_fs_io::DirectoryReader::open(&folder).await.unwrap();
            while let Some(entry) = entries.next().await.unwrap() {
                let path = entry.path().to_owned();
                if entry.kind() == async_fs_io::DirectoryEntryKind::Directory {
                    folders.push(path);
                    continue;
                }
                if path.extension().is_none_or(|it| it != "jsonld") {
                    continue;
                }
                let name = path.strip_prefix(&self.root).unwrap();
                let name = name.to_str().unwrap().replace('\\', "/");
                let copy = self.folder.path(&name);
                async_fs_io::ensure_dir(copy.parent().unwrap())
                    .await
                    .unwrap();
                self.folder.write(&name, &common::read(&path).await).await;
                writeln!(lines, "@context {}{name} {name}", self.base).unwrap();
            }
        }
        self.folder.write(".namespaces", &lines).await;
    }

    /// Make JSON-LD of `quads`, which come from `name`, and read that.
    async fn come_back(&self, name: &str, quads: &str) {
        for syntaxes in [["n-quads", "json-ld"], ["json-ld", "n-quads"]] {
            let [from, to] = syntaxes;
            let input = if from == "n-quads" {
                quads.to_owned()
            } else {
                self.folder.read("there.jsonld").await
            };
            let arguments = ["--syntax", from, "--to", to, "--output", "-"];
            let ran = self.folder.run(&arguments, &input).await;
            assert_eq!(ran.code, 0, "{name}: {}\n{input}", ran.errors);
            if to == "json-ld" {
                self.folder.write("there.jsonld", &ran.output).await;
                let check = ["--check", "there.jsonld"];
                let check = self.folder.run(&check, "").await;
                assert_eq!(check.code, 0, "{name}: {}", ran.output);
            } else {
                assert_eq!(ran.output, quads, "{name}: {input}");
            }
        }
    }

    async fn run(&self, test: &Value) -> (Outcome, String) {
        let input = test["input"].as_str().unwrap();
        let option = &test["option"];
        let is_old = ["processingMode", "specVersion"]
            .iter()
            .any(|it| option[it] == "json-ld-1.0");
        let is_set = |it: &&str| {
            option.get(it).is_some_and(|it| *it != Value::Bool(false))
        };
        if is_old || Self::SETTINGS.iter().any(is_set) {
            return (Outcome::Setting, String::new());
        }
        // Some are in the folder of other tests.
        let source = common::read(&self.root.join(input)).await;
        let copy = self.folder.path(input);
        async_fs_io::ensure_dir(copy.parent().unwrap())
            .await
            .unwrap();
        self.folder.write(input, &source).await;
        let own = format!("{}{input}", self.base);
        let base = option["base"].as_str().unwrap_or(&own);
        let arguments = [
            input, "--syntax", "json-ld", "--base", base, "--to", "n-quads",
            "--output", "-",
        ];
        let ran = self.folder.run(&arguments, "").await;
        let Some(expected) = test["expect"].as_str() else {
            let is_negative = test.get("expectErrorCode").is_some();
            let outcome = match (is_negative, ran.code) {
                (true, 3) | (false, 0) => Outcome::Refused,
                (true, 0) => Outcome::Accepted,
                (_, 4) => Outcome::Loss,
                _ => Outcome::Failed,
            };
            return (outcome, ran.errors);
        };
        let is_loss = ran.errors.contains("would lose data") ||
            ran.errors.contains("this would be lost") ||
            ran.errors.contains("is twice in the same object");
        match ran.code {
            0 => {},
            _ if is_loss => return (Outcome::Loss, ran.errors),
            _ => return (Outcome::Failed, ran.errors),
        }
        let expected = common::read(&self.root.join(expected)).await;
        let of = async |text: &str| {
            Graph::read_as(text, Syntax::NQuads)
                .await
                .lowered()
                .fingerprint()
        };
        let same = of(&ran.output).await == of(&expected).await;
        if same {
            self.come_back(input, &ran.output).await;
        }
        let outcome = if same { Outcome::Same } else { Outcome::Other };
        (
            outcome,
            format!("{}\n--- expected\n{expected}", ran.output),
        )
    }
}

#[tokio::test]
#[ignore = "needs the W3C tests"]
async fn the_statements_are_those_of_the_w3c_tests() {
    let suite = Suite::open().await;
    let mut names: BTreeMap<Outcome, Vec<&str>> = BTreeMap::new();
    for test in &suite.tests {
        let name = test["@id"].as_str().unwrap();
        let (outcome, text) = suite.run(test).await;
        names.entry(outcome).or_default().push(name);
        if !matches!(
            outcome,
            Outcome::Same | Outcome::Refused | Outcome::Setting
        ) {
            println!("{outcome:?} {name} {}: {text}", test["name"]);
        }
    }
    let counts: Vec<_> = names
        .iter()
        .map(|(outcome, names)| (*outcome, names.len()))
        .collect();
    assert_eq!(counts, [
        (Outcome::Same, 267),
        (Outcome::Loss, 42),
        (Outcome::Refused, 106),
        (Outcome::Setting, 48),
        (Outcome::Failed, 2),
        (Outcome::Other, 3),
    ]);
    // JSON-LD drops the statements with an IRI that is not a full one.
    assert_eq!(names[&Outcome::Failed], ["#tli12", "#tli14"]);
    // They have a base direction, which these tests want to be dropped.
    assert_eq!(names[&Outcome::Other], [
        "#tdi04", "#tdi05", "#tdi06"
    ]);
}
