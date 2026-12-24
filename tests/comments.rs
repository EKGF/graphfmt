//! Comments stay with what they belong to.

mod common;

use {
    common::{
        Folder,
        generate::Generated,
        random::Random,
        turtle::{Canonical, Graph},
    },
    graphfmt::Syntax,
    std::fmt::Write as _,
};

const TURTLE: [&str; 2] = [
    include_str!("fixtures/form1/in/comments.ttl"),
    include_str!("fixtures/form1/out/comments.ttl"),
];
const RDF_XML: [&str; 2] = [
    include_str!("fixtures/form1/in/comments.rdf"),
    include_str!("fixtures/form1/out/comments.rdf"),
];

#[tokio::test]
async fn every_comment_has_its_place() {
    let formatter = Canonical::new();
    for (syntax, [input, expected]) in
        [(Syntax::Turtle, TURTLE), (Syntax::RdfXml, RDF_XML)]
    {
        for text in [input, expected] {
            let output = formatter.convert(text, syntax, syntax).await;
            assert_eq!(output.unwrap(), expected, "{syntax}");
        }
        let before = Graph::read_as(input, syntax).await.fingerprint();
        let after = Graph::read_as(expected, syntax).await.fingerprint();
        assert_eq!(before, after, "{syntax}");
    }
}

/// Statements with comments, one block for each. A subject has at most one
/// block with a comment above it, because the order of the source counts for
/// comments that belong together.
fn blocks(graph: &Generated, random: &mut Random) -> (Vec<String>, usize) {
    let mut subjects = Vec::new();
    let mut count = 0;
    let mut blocks = Vec::new();
    for line in &graph.0 {
        let mut block = String::new();
        let subject = line.split(' ').next().unwrap();
        if !subjects.contains(&subject) && random.below(3) == 0 {
            subjects.push(subject);
            for _ in 0..=random.below(2) {
                count += 1;
                writeln!(block, "# <{count}> above").unwrap();
            }
        }
        block += line.trim_end();
        if random.below(4) == 0 {
            count += 1;
            write!(block, " # <{count}> beside").unwrap();
        }
        block.push('\n');
        blocks.push(block);
    }
    (blocks, count)
}

#[tokio::test]
async fn no_comment_is_lost_and_the_order_makes_no_difference() {
    let formatter = Canonical::new();
    let mut total = 0;
    for seed in 0..300 {
        let mut random = Random::new(seed);
        let graph = Generated::tree(&mut random);
        let (mut blocks, count) = blocks(&graph, &mut random);
        let head = "PREFIX a: <http://a.example/>\n";
        let source = [head, &blocks.concat()].concat();
        let output = formatter.format(&source).await.unwrap();
        for number in 1..=count {
            let mark = format!("# <{number}> ");
            assert_eq!(
                output.matches(&mark).count(),
                1,
                "{mark}\n{output}"
            );
        }
        let before = Graph::read(&source).await.fingerprint();
        assert_eq!(Graph::read(&output).await.fingerprint(), before);
        let again = formatter.format(&output).await.unwrap();
        assert_eq!(again, output, "seed {seed}: a second run");
        for _ in 0..3 {
            random.shuffle(&mut blocks);
            let shuffled = [head, &blocks.concat()].concat();
            let from_shuffled = formatter.format(&shuffled).await.unwrap();
            assert_eq!(from_shuffled, output, "seed {seed}: shuffled");
        }
        total += count;
    }
    assert!(total > 1000, "{total}");
}

/// More comments at the top and at the end than a sort keeps in memory at
/// one time stay in their order.
#[tokio::test]
async fn many_loose_comments_keep_their_order() {
    let lines = |from: usize| {
        let mut lines = String::new();
        for number in from..from + 20_000 {
            writeln!(lines, "# {number}").unwrap();
        }
        lines
    };
    let text = format!(
        "{}\nPREFIX a: <http://a.example/>\n\na:s\n    a:p a:o ;\n.\n\n{}",
        lines(0),
        lines(100_000)
    );
    let output = Canonical::new().format(&text).await.unwrap();
    assert_eq!(output, text);
}

#[tokio::test]
async fn the_command_keeps_or_removes_them() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (name, [input, expected]) in [("a.ttl", TURTLE), ("a.rdf", RDF_XML)] {
        folder.write(name, input).await;
        let kept = folder.run(&["--keep-comments", name], "").await;
        assert_eq!((kept.code, kept.errors.as_str()), (0, ""));
        assert_eq!(folder.read(name).await, expected);
        let check = folder.run(&["--keep-comments", "--check", name], "").await;
        assert_eq!(check.code, 0);
        let removed = folder.run(&["--remove-comments", name], "").await;
        assert_eq!((removed.code, removed.errors.as_str()), (0, ""));
        let bare = folder.read(name).await;
        assert!(!bare.contains("The end."), "{bare}");
        assert!(!bare.contains("by whom"), "{bare}");
    }
}

#[tokio::test]
async fn the_layout_of_fibo_says_what_it_leaves_out() {
    let folder = Folder::new().await;
    folder.write("a.rdf", RDF_XML[0]).await;
    let ran = folder.run(&["--fibo", "a.rdf"], "").await;
    assert_eq!((ran.code, ran.output.as_str()), (0, ""));
    assert_eq!(
        ran.errors,
        "a.rdf:2: warning: the --fibo layout leaves out 9 comments\n"
    );
    assert!(!folder.read("a.rdf").await.contains("<!--"));
}
