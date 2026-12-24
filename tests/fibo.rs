//! Formats every RDF/XML file of a FIBO checkout.
//!
//! Needs `GRAPHFMT_FIBO_DIR`, a git checkout of <https://github.com/edmcouncil/fibo>
//! (`.scripts/fetch-fibo.sh` makes one), and a release build:
//! `cargo test --release --test fibo -- --ignored --nocapture`. The files in
//! form 1 are written to the folder `GRAPHFMT_FORM1_DIR`, if it is set.

mod common;

use {
    common::{
        Formatter,
        fingerprint::Fingerprint,
        random::Random,
        read,
        shuffle::Shuffler,
        turtle::{Canonical, Graph},
    },
    graphfmt::Syntax,
    std::{path::PathBuf, sync::Arc},
    tokio::{sync::Semaphore, task::JoinSet},
};

/// Files that FIBO's commit hook formats but that come out differently.
///
/// Two blank nodes under one class have equal content up to a nested blank
/// node with equal content. rdf-toolkit then takes the order of the labels
/// that its parser gave out, which is the order in the input: it keeps
/// either order. The formatter goes on to compare the rest of the content.
const ORDERED_BY_LABELS: [&str; 1] =
    ["SEC/Securities/SecuritiesIdentificationIndividuals.rdf"];

const SEEDS: u64 = 4;

struct Checked {
    name:      String,
    identical: bool,
    /// How many of the shuffled documents gave the bytes of the file.
    shuffled:  u64,
}

struct Checkout(PathBuf);

impl Checkout {
    fn open() -> Self {
        let path = std::env::var_os("GRAPHFMT_FIBO_DIR")
            .expect("GRAPHFMT_FIBO_DIR names a checkout of FIBO");
        Self(path.into())
    }

    fn files(&self) -> Vec<String> {
        let listed = std::process::Command::new("git")
            .arg("-C")
            .arg(&self.0)
            .args(["ls-files", "*.rdf"])
            .output()
            .unwrap();
        let names = String::from_utf8(listed.stdout).unwrap();
        names.lines().map(str::to_owned).collect()
    }

    /// The commit hook of rdf-toolkit skips these names.
    fn is_hooked(name: &str) -> bool {
        !name.contains("About") && !name.contains("OWL")
    }

    async fn check(
        formatter: Formatter,
        root: PathBuf,
        name: String,
    ) -> Checked {
        let text = read(&root.join(&name)).await;
        let (output, changes) = formatter.format(&text).await.unwrap();
        assert_eq!(changes, 0, "{name}");
        let graph = Fingerprint::of(&text).await;
        assert!(
            Fingerprint::of(&output).await == graph,
            "{name}: graph"
        );
        let again = formatter.format(&output).await.unwrap().0;
        assert!(again == output, "{name}: a second run changes it");
        let shuffler = Shuffler::new(&output).await;
        let mut same = 0;
        for seed in 0..SEEDS {
            let document = shuffler.document(&mut Random::new(seed));
            assert!(
                Fingerprint::of(&document).await == graph,
                "{name}"
            );
            let from_shuffled = formatter.format(&document).await.unwrap().0;
            assert!(from_shuffled == output, "{name}: seed {seed}");
            same += u64::from(from_shuffled == text);
        }
        Checked { name, identical: output == text, shuffled: same }
    }
}

/// FIBO in form 1.
#[derive(Clone)]
struct Form1 {
    fibo:      Formatter,
    canonical: Canonical,
    root:      PathBuf,
}

impl Form1 {
    async fn check(self, name: String) {
        let text = read(&self.root.join(&name)).await;
        let layout = self.fibo.format(&text).await.unwrap().0;
        let (head, triples) = Shuffler::new(&layout).await.into_turtle();
        let graph = Graph::new(triples);
        let fingerprint = graph.fingerprint();
        let mut random = Random::new(0);
        let document = graph.shuffled(&head, &mut random);
        let output = self.canonical.format(&document).await.unwrap();
        let after = Graph::read(&output).await;
        assert_eq!(after.len(), graph.len(), "{name}");
        assert!(
            after.fingerprint() == fingerprint,
            "{name}: graph"
        );
        let again = self.canonical.format(&output).await.unwrap();
        assert!(again == output, "{name}: a second run changes it");
        for _ in 1..SEEDS {
            let shuffled = graph.shuffled(&head, &mut random);
            let from_shuffled = self.canonical.format(&shuffled).await.unwrap();
            assert!(from_shuffled == output, "{name}: shuffled");
        }
        Self::keep(&name, "ttl", &output).await;
    }

    async fn check_rdf_xml(self, name: String) {
        let text = read(&self.root.join(&name)).await;
        let layout = self.fibo.format(&text).await.unwrap().0;
        let xml = Syntax::RdfXml;
        let convert =
            async |text: &str| self.canonical.convert(text, xml, xml).await;
        let output = convert(&layout).await.unwrap();
        let graph = Fingerprint::of(&layout).await;
        assert!(
            Fingerprint::of(&output).await == graph,
            "{name}: graph"
        );
        let again = convert(&output).await.unwrap();
        assert!(again == output, "{name}: a second run changes it");
        let statements = Shuffler::new(&layout).await;
        for seed in 0..SEEDS {
            let shuffled = statements.document(&mut Random::new(seed));
            let from_shuffled = convert(&shuffled).await.unwrap();
            assert!(from_shuffled == output, "{name}: shuffled");
        }
        Self::keep(&name, "rdf", &output).await;
    }

    async fn keep(name: &str, extension: &str, output: &str) {
        let Some(folder) = std::env::var_os("GRAPHFMT_FORM1_DIR") else {
            return;
        };
        let path = PathBuf::from(folder).join(name).with_extension(extension);
        let parent = path.parent().unwrap();
        async_fs_io::ensure_dir(parent).await.unwrap();
        let bytes = output.as_bytes();
        async_fs_io::write_bytes(&path, bytes).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a FIBO checkout and a release build"]
async fn files_have_one_canonical_form_in_turtle() {
    let checkout = Checkout::open();
    let form = Form1 {
        fibo:      Formatter::new(),
        canonical: Canonical::new(),
        root:      checkout.0.clone(),
    };
    let turns = Arc::new(Semaphore::new(4));
    let mut tasks = JoinSet::new();
    for name in checkout.files() {
        let (form, turns) = (form.clone(), Arc::clone(&turns));
        tasks.spawn(async move {
            let _turn = turns.acquire_owned().await.unwrap();
            form.check(name).await;
        });
    }
    let count = tasks.join_all().await.len();
    println!("{count} files, each from {SEEDS} random orders");
    assert!(count >= 296);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a FIBO checkout and a release build"]
async fn files_have_one_canonical_form_in_rdf_xml() {
    let checkout = Checkout::open();
    let form = Form1 {
        fibo:      Formatter::new(),
        canonical: Canonical::new(),
        root:      checkout.0.clone(),
    };
    let turns = Arc::new(Semaphore::new(4));
    let mut tasks = JoinSet::new();
    for name in checkout.files() {
        let (form, turns) = (form.clone(), Arc::clone(&turns));
        tasks.spawn(async move {
            let _turn = turns.acquire_owned().await.unwrap();
            form.check_rdf_xml(name).await;
        });
    }
    let count = tasks.join_all().await.len();
    println!("{count} files in RDF/XML, each from {SEEDS} random orders");
    assert!(count >= 296);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a FIBO checkout and a release build"]
async fn files_come_out_as_they_are() {
    let checkout = Checkout::open();
    let formatter = Formatter::new();
    let turns = Arc::new(Semaphore::new(4));
    let mut tasks = JoinSet::new();
    for name in checkout.files() {
        let (formatter, root) = (formatter.clone(), checkout.0.clone());
        let turns = Arc::clone(&turns);
        tasks.spawn(async move {
            let _turn = turns.acquire_owned().await.unwrap();
            Checkout::check(formatter, root, name).await
        });
    }
    let mut checked = tasks.join_all().await;
    checked.sort_by(|a, b| a.name.cmp(&b.name));
    let (hooked, skipped): (Vec<_>, Vec<_>) = checked
        .into_iter()
        .partition(|file| Checkout::is_hooked(&file.name));
    for (group, files) in [("hooked", &hooked), ("skipped", &skipped)] {
        let identical = files.iter().filter(|it| it.identical).count();
        let shuffled = files.iter().filter(|it| it.shuffled == SEEDS).count();
        println!(
            "{group}: {identical} of {} files identical, {shuffled} after \
             shuffling with each of {SEEDS} seeds",
            files.len()
        );
    }
    let different: Vec<_> = hooked
        .iter()
        .filter(|file| !file.identical)
        .map(|file| file.name.as_str())
        .collect();
    assert_eq!(different, ORDERED_BY_LABELS);
    assert!(hooked.len() >= 291);
}
