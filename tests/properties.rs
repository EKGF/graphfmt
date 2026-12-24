//! What holds for every graph, on random ones.

mod common;

use {
    common::{
        generate::Generated,
        random::Random,
        turtle::{Canonical, Graph},
    },
    graphfmt::Syntax,
    std::collections::BTreeMap,
};

const GRAPHS: u64 = 300;

#[tokio::test]
async fn one_graph_has_one_document() {
    let formatter = Canonical::new();
    for seed in 0..GRAPHS {
        let mut random = Random::new(seed);
        let source = Generated::graph(&mut random).document();
        let graph = Graph::read(&source).await;
        let output = formatter.format(&source).await.unwrap();
        let read = Graph::read(&output).await;
        assert_eq!(read.len(), graph.len(), "seed {seed}:\n{output}");
        assert_eq!(
            read.fingerprint(),
            graph.fingerprint(),
            "seed {seed}:\n{output}"
        );
        let again = formatter.format(&output).await.unwrap();
        assert_eq!(again, output, "seed {seed}: a second run");
        let head: String = source
            .lines()
            .filter(|line| line.starts_with("PREFIX"))
            .flat_map(|line| [line, "\n"])
            .collect();
        let (turtle, rdf_xml) = (Syntax::Turtle, Syntax::RdfXml);
        let xml = formatter.convert(&source, turtle, rdf_xml).await.unwrap();
        let read = Graph::read_as(&xml, rdf_xml).await;
        assert_eq!(
            read.fingerprint(),
            graph.fingerprint(),
            "seed {seed}:\n{xml}"
        );
        let again = formatter.convert(&xml, rdf_xml, rdf_xml).await.unwrap();
        assert_eq!(again, xml, "seed {seed}: a second run");
        for _ in 0..3 {
            let shuffled = graph.shuffled(&head, &mut random);
            let from_shuffled = formatter.format(&shuffled).await.unwrap();
            assert_eq!(from_shuffled, output, "seed {seed}: shuffled");
        }
        let shuffled = graph.shuffled(&head, &mut random);
        let from_shuffled = formatter.convert(&shuffled, turtle, rdf_xml);
        assert_eq!(
            from_shuffled.await.unwrap(),
            xml,
            "seed {seed}: shuffled"
        );
    }
}

/// How two documents differ, in lines.
struct Change {
    lines:    usize,
    subjects: usize,
}

impl Change {
    fn between(before: &str, after: &str) -> Self {
        let (before_head, before) = Self::parts(before);
        let (after_head, after) = Self::parts(after);
        let mut change = Self {
            lines:    Self::lines(before_head, after_head),
            subjects: 0,
        };
        let mut names: Vec<_> = before.keys().chain(after.keys()).collect();
        names.sort();
        names.dedup();
        for name in names {
            let of = |parts: &BTreeMap<_, _>| {
                parts.get(name).copied().unwrap_or_default()
            };
            let lines = Self::lines(of(&before), of(&after));
            change.lines += lines;
            change.subjects += usize::from(lines > 0);
        }
        change
    }

    /// The prefixes, and the text of each subject. No subject of these
    /// graphs has a full stop on a line of its own inside its text.
    fn parts(text: &str) -> (&str, BTreeMap<&str, &str>) {
        let (head, body) = text.split_once("\n\n").unwrap_or(("", text));
        let subjects = body.split("\n.\n").filter_map(|part| {
            let part = part.trim_start_matches('\n');
            let name = part.split_whitespace().next()?;
            Some((name, part))
        });
        (head, subjects.collect())
    }

    /// The lines that `diff` marks: those outside the longest common part.
    fn lines(before: &str, after: &str) -> usize {
        let before: Vec<_> = before.lines().collect();
        let after: Vec<_> = after.lines().collect();
        let mut row = vec![0; after.len() + 1];
        for old in &before {
            let mut diagonal = 0;
            for (at, new) in after.iter().enumerate() {
                let above = row[at + 1];
                row[at + 1] = if old == new {
                    diagonal + 1
                } else {
                    above.max(row[at])
                };
                diagonal = above;
            }
        }
        before.len() + after.len() - 2 * row[after.len()]
    }
}

/// A new statement about a named subject changes the text of that subject
/// and at most one prefix line. Where a value list outgrows its line, the
/// whole list moves to lines of its own, so the bound has that list in it.
#[tokio::test]
async fn one_more_statement_is_a_small_difference() {
    let formatter = Canonical::new();
    let mut counts = BTreeMap::<usize, usize>::new();
    let mut xml_counts = BTreeMap::<usize, usize>::new();
    for seed in 0..GRAPHS {
        let mut random = Random::new(seed);
        let mut graph = Generated::tree(&mut random);
        let before = formatter.format(&graph.document()).await.unwrap();
        let added = Generated::statement(&mut random);
        if graph.0.contains(&added) {
            continue;
        }
        graph.0.push(added.clone());
        let after = formatter.format(&graph.document()).await.unwrap();
        let change = Change::between(&before, &after);
        assert_eq!(change.subjects, 1, "seed {seed}: {added}");
        *counts.entry(change.lines).or_default() += 1;
        let (from, to) = (Syntax::Turtle, Syntax::RdfXml);
        let before = formatter.convert(&before, from, to).await.unwrap();
        let after = formatter.convert(&after, from, to).await.unwrap();
        let lines = Change::lines(&before, &after);
        *xml_counts.entry(lines).or_default() += 1;
    }
    println!("changed lines in RDF/XML: {xml_counts:?}");
    let largest = *xml_counts.keys().next_back().unwrap();
    assert!(largest <= 12, "{xml_counts:?}");
    let total: usize = counts.values().sum();
    let small: usize = counts.range(..=5).map(|(_, count)| count).sum();
    let largest = *counts.keys().next_back().unwrap();
    println!("changed lines: {counts:?}, {small} of {total} up to 5");
    assert!(small * 100 >= total * 90, "{counts:?}");
    assert!(largest <= 16, "{counts:?}");
}
