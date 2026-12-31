//! Formats ontologies of the OBO Foundry.
//!
//! Needs `GRAPHFMT_OBO_DIR`, a folder that `.scripts/fetch-obo.sh` made, and a
//! release build: `cargo test --release --test obo -- --ignored --nocapture`.

mod common;

use {
    common::{
        Folder,
        fingerprint::Fingerprint,
        random::Random,
        read,
        shuffle::Shuffler,
        turtle::Graph,
    },
    owl_functional_codec::{Event, FunctionalReader, Limits},
    owl_json_codec::{
        DocumentForm,
        Header,
        ImportEntry,
        OwlJsonWriter,
        Prefixes,
    },
    rdf_canonical_form::InvisibleCharacters,
    std::{num::NonZeroUsize, path::PathBuf},
};

const SEEDS: u64 = 4;

/// One of the ontologies, in a folder of its own.
struct Ontology {
    name:   &'static str,
    source: String,
    folder: Folder,
}

impl Ontology {
    const FILE: &str = "ontology.owl";

    async fn open(name: &'static str) -> Self {
        let root = std::env::var_os("GRAPHFMT_OBO_DIR")
            .expect("GRAPHFMT_OBO_DIR names a folder of fetch-obo.sh");
        let path = PathBuf::from(root).join(name).with_extension("owl");
        let folder = Folder::new().await;
        // The search for `.namespaces` files ends here.
        folder.write(".git", "").await;
        Self { name, source: read(&path).await, folder }
    }

    /// Run the command, which has to end with `code`.
    async fn run(&self, arguments: &[&str], code: i32) -> String {
        let ran = self.folder.run(arguments, "").await;
        let name = self.name;
        assert_eq!(ran.code, code, "{name}: {}", ran.errors);
        ran.errors
    }

    /// Format `text` in place.
    async fn format(&self, options: &[&str], text: &str) -> String {
        self.folder.write(Self::FILE, text).await;
        self.run(&[options, &[Self::FILE]].concat(), 0).await;
        self.folder.read(Self::FILE).await
    }

    async fn check(&self) {
        let name = self.name;
        let graph = Fingerprint::of(&self.source).await;
        let output = self.format(&[], &self.source).await;
        assert!(
            Fingerprint::of(&output).await == graph,
            "{name}: graph"
        );
        self.run(&["--check", Self::FILE], 0).await;

        // All comments of these files are from the OWL API.
        assert!(
            self.source.contains("<!--") && !output.contains("<!--"),
            "{name}: comments"
        );
        self.run(&[Self::FILE, "-o", "converted.ttl"], 0).await;
        let turtle = self.folder.read("converted.ttl").await;
        let turtle = Graph::read(&turtle).await.iter().cloned().collect();
        assert!(
            Fingerprint::of_statements(turtle) == graph,
            "{name}: graph in Turtle"
        );
        self.run(&["converted.ttl", "-o", "back.owl"], 0).await;
        assert!(
            self.folder.read("back.owl").await == output,
            "{name}: there and back"
        );

        let shuffler = Shuffler::new(&output).await;
        for seed in 0..SEEDS {
            let document = shuffler.document(&mut Random::new(seed));
            assert!(
                Fingerprint::of(&document).await == graph,
                "{name}: seed {seed}: graph"
            );
            let from_shuffled = self.format(&[], &document).await;
            assert!(from_shuffled == output, "{name}: seed {seed}");
        }
        println!("{name}: {} bytes", output.len());
    }

    /// The FIBO layout changes white space in literals, so the graph can be
    /// another one after the first run.
    async fn check_fibo(&self) {
        let output = self.format(&["--fibo"], &self.source).await;
        let graph = Fingerprint::of(&output).await;
        self.run(&["--fibo", "--check", Self::FILE], 0).await;
        let shuffler = Shuffler::new(&output).await;
        for seed in 0..SEEDS {
            let document = shuffler.document(&mut Random::new(seed));
            assert!(
                Fingerprint::of(&document).await == graph,
                "{}: seed {seed}: graph",
                self.name
            );
            let from_shuffled = self.format(&["--fibo"], &document).await;
            assert!(
                from_shuffled == output,
                "{}: seed {seed}",
                self.name
            );
        }
    }
}

#[tokio::test]
#[ignore = "needs the OBO ontologies and a release build"]
async fn ontologies_have_one_canonical_form() {
    for name in ["bfo", "iao", "obi", "ro", "so"] {
        Ontology::open(name).await.check().await;
    }
}

#[tokio::test]
#[ignore = "needs the OBO ontologies and a release build"]
async fn ontologies_have_one_fibo_layout() {
    for name in ["bfo", "obi", "so"] {
        Ontology::open(name).await.check_fibo().await;
    }
}

/// The lists of their SWRL rules have cells of the type `swrl:AtomList`, which
/// the FIBO layout cannot say. rdf-toolkit 2.0 leaves these types out.
#[tokio::test]
#[ignore = "needs the OBO ontologies and a release build"]
async fn lists_with_typed_cells_have_no_fibo_layout() {
    for name in ["iao", "ro"] {
        let ontology = Ontology::open(name).await;
        ontology
            .folder
            .write(Ontology::FILE, &ontology.source)
            .await;
        let errors = ontology.run(&["--fibo", Ontology::FILE], 4).await;
        assert!(
            errors.contains("a cell of the collection has an rdf:type"),
            "{name}: {errors}"
        );
        let after = ontology.folder.read(Ontology::FILE).await;
        assert!(
            after == ontology.source,
            "{name}: the file changed"
        );
    }
}

/// The axioms of an ontology that the OWL API wrote in functional syntax: each
/// is on one line, unless a text in it has more lines.
struct Axioms<'a> {
    /// The prefixes, the address, the imports and the annotations.
    head:  &'a str,
    lines: Vec<String>,
}

impl<'a> Axioms<'a> {
    fn of(source: &'a str) -> Self {
        let start = source.find("\nOntology(").unwrap();
        let end = start + source[start..].find("\n\n").unwrap();
        let mut lines = Vec::new();
        let mut axiom = String::new();
        for line in source[end..].lines() {
            if axiom.is_empty() && !line.starts_with(char::is_uppercase) {
                continue;
            }
            axiom.push_str(line);
            axiom.push('\n');
            let quotes = axiom.replace("\\\\", "").replace("\\\"", "");
            if quotes.matches('"').count() % 2 == 0 {
                lines.push(std::mem::take(&mut axiom));
            }
        }
        Self { head: &source[..end], lines }
    }

    fn shuffled(&mut self, random: &mut Random) -> String {
        random.shuffle(&mut self.lines);
        format!("{}\n{})\n", self.head, self.lines.concat())
    }
}

/// These are as their authors edit them.
#[tokio::test]
#[ignore = "needs the OBO ontologies and a release build"]
async fn ontologies_in_functional_syntax_have_one_document() {
    const BARE: &[&str] = &["--remove-comments"];
    for name in ["bfo-core", "cl-edit", "envo-edit"] {
        let ontology = Ontology::open(name).await;
        let output = ontology.format(&[], &ontology.source).await;
        let check = &["--check", Ontology::FILE];
        assert_eq!(ontology.run(check, 0).await, "", "{name}");
        assert!(
            !output.contains("\n####"),
            "{name}: a banner stays"
        );

        let mut axioms = Axioms::of(&ontology.source);
        let bare = ontology.format(BARE, &ontology.source).await;
        for seed in 0..SEEDS {
            let document = axioms.shuffled(&mut Random::new(seed));
            let from_shuffled = ontology.format(BARE, &document).await;
            assert!(from_shuffled == bare, "{name}: seed {seed}");
        }
        println!("{name}: {} axioms", axioms.lines.len());
    }
}

/// The ontology in `functional`, in OWL/JSON with lines. Nothing changes its
/// place, and individuals keep their labels.
async fn to_owl_json(functional: &str) -> String {
    let token_bytes = NonZeroUsize::new(16 * 1024 * 1024).unwrap();
    let limits = Limits { token_bytes, prefixes: 1000 };
    let mut reader = FunctionalReader::new(functional.as_bytes(), limits);
    let mut writer = OwlJsonWriter::new(Vec::new(), DocumentForm::Lines)
        .with_full_addresses()
        .with_codes_for(InvisibleCharacters::contains);
    let (mut prefixes, mut header) = (Prefixes::default(), Header::default());
    let mut has_header = false;
    while let Some(event) = reader.next_event().await.unwrap() {
        match event {
            Event::Prefix { name, namespace } => {
                prefixes.declare(&name, namespace).unwrap();
            },
            Event::Ontology(id) => header = header.with_ontology_id(id),
            Event::Import(iri) => {
                header = header.with_import(ImportEntry::new(iri));
            },
            Event::OntologyAnnotation(it) => {
                header = header.with_annotation(*it);
            },
            Event::Axiom(axiom) => {
                if !has_header {
                    has_header = true;
                    let header = std::mem::take(&mut header);
                    let prefixes = std::mem::take(&mut prefixes);
                    let header = header.with_prefixes(prefixes);
                    writer.write_header(&header).await.unwrap();
                }
                writer.write_axiom(&axiom).await.unwrap();
            },
            Event::End => {},
        }
    }
    String::from_utf8(writer.finish().await.unwrap()).unwrap()
}

/// The order, the prefixes and the labels of OWL/JSON are those of functional
/// syntax.
#[tokio::test]
#[ignore = "needs the OBO ontologies and a release build"]
async fn ontologies_in_json_have_the_order_of_functional_syntax() {
    const JSON: &[&str] = &["--syntax", "owl-json"];
    for name in ["bfo-core", "cl-edit", "envo-edit"] {
        let ontology = Ontology::open(name).await;
        let functional = &["--syntax", "owl-functional", "--remove-comments"];
        let expected = ontology.format(functional, &ontology.source).await;
        let expected = to_owl_json(&expected).await;

        let source = to_owl_json(&ontology.source).await;
        let (header, axioms) = source.split_once('\n').unwrap();
        let mut axioms: Vec<_> = axioms.lines().collect();
        for seed in 0..SEEDS {
            Random::new(seed).shuffle(&mut axioms);
            let document = format!("{header}\n{}\n", axioms.join("\n"));
            let output = ontology.format(JSON, &document).await;
            assert!(output == expected, "{name}: seed {seed}");
        }
        let check = [JSON, &["--check", Ontology::FILE]].concat();
        assert_eq!(ontology.run(&check, 0).await, "", "{name}");
        println!("{name}: {} axioms in OWL/JSON", axioms.len());
    }
}
