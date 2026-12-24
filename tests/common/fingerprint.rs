//! Tells whether two documents hold the same graph, without the formatter.

use {
    iri_rfc3987::Iri,
    rdf_structural_model::{Subject, Term, Triple},
    rdf_xml_codec::{Config, RdfXmlReader, XmlLiteralMode},
    std::{
        collections::{BTreeMap, BTreeSet, hash_map::DefaultHasher},
        hash::{Hash, Hasher},
        num::NonZeroUsize,
    },
};

/// The statements of `text`, in the order of the document.
pub async fn statements(text: &str) -> Vec<Triple> {
    let iri = |text: &str| Iri::parse_owned(text.to_owned()).unwrap();
    let limit = NonZeroUsize::new(1 << 30).unwrap();
    let config = Config::new(iri("urn:test"), iri("urn:unresolved"), limit)
        .with_xml_literals(XmlLiteralMode::ExclusiveCanonical);
    let mut reader = RdfXmlReader::new(text.as_bytes(), config);
    let mut triples = Vec::new();
    while let Some(triple) = reader.next_triple().await.unwrap() {
        triples.push(triple);
    }
    triples
}

/// The statements of a graph whose blank nodes form trees, each blank node
/// replaced by a hash of everything below it. Two such graphs are equal if
/// and only if their fingerprints are (but for collisions of the hash).
#[derive(Debug, PartialEq, Eq)]
pub struct Fingerprint(Vec<(u64, u64, u64)>);

impl Fingerprint {
    pub async fn of(text: &str) -> Self {
        Self::of_statements(statements(text).await)
    }

    pub fn of_statements(triples: Vec<Triple>) -> Self {
        // A graph is a set: repeated statements count once.
        let texts: BTreeSet<String> =
            triples.iter().map(|triple| format!("{triple:?}")).collect();
        let distinct = texts.len();
        let mut seen = BTreeSet::new();
        let mut below: BTreeMap<String, Vec<(String, Term)>> = BTreeMap::new();
        let mut all = Vec::with_capacity(distinct);
        for triple in triples {
            if !seen.insert(format!("{triple:?}")) {
                continue;
            }
            let (subject, predicate, object) = triple.into_parts();
            if let Subject::BlankNode(node) = &subject {
                let label = node.label().to_owned();
                let statement = (predicate.as_str().to_owned(), object.clone());
                below.entry(label).or_default().push(statement);
            }
            all.push((subject, predicate, object));
        }
        let mut lines: Vec<_> = all
            .iter()
            .map(|(subject, predicate, object)| {
                let subject = match subject {
                    Subject::BlankNode(node) => {
                        Self::node(&below, node.label(), 0)
                    },
                    other => Self::hash(&format!("{other:?}")),
                };
                let predicate = Self::hash(predicate.as_str());
                (subject, predicate, Self::term(&below, object, 0))
            })
            .collect();
        lines.sort_unstable();
        Self(lines)
    }

    fn term(
        below: &BTreeMap<String, Vec<(String, Term)>>,
        term: &Term,
        depth: usize,
    ) -> u64 {
        match term {
            Term::BlankNode(node) => Self::node(below, node.label(), depth + 1),
            other => Self::hash(&format!("{other:?}")),
        }
    }

    fn node(
        below: &BTreeMap<String, Vec<(String, Term)>>,
        label: &str,
        depth: usize,
    ) -> u64 {
        assert!(depth < 2000, "the blank nodes do not form trees");
        let mut statements: Vec<_> = below
            .get(label)
            .into_iter()
            .flatten()
            .map(|(predicate, object)| {
                (
                    Self::hash(predicate),
                    Self::term(below, object, depth),
                )
            })
            .collect();
        statements.sort_unstable();
        Self::hash(&statements)
    }

    fn hash(value: &(impl Hash + ?Sized)) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }
}
