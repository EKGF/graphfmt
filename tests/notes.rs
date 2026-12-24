//! Remarks become notes, and nothing else changes the graph.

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
    include_str!("fixtures/form1/in/notes.ttl"),
    include_str!("fixtures/form1/out/notes.ttl"),
];
const RDF_XML: [&str; 2] = [
    include_str!("fixtures/form1/in/notes.rdf"),
    include_str!("fixtures/form1/out/notes.rdf"),
];

#[tokio::test]
async fn every_remark_has_its_place() {
    let formatter = Canonical::new();
    for (syntax, [input, expected], count) in
        [(Syntax::Turtle, TURTLE, 4), (Syntax::RdfXml, RDF_XML, 3)]
    {
        let (output, notes) = formatter.with_notes(input, syntax).await;
        assert_eq!(output, expected, "{syntax}");
        assert_eq!(notes.len(), count, "{notes:?}");
        let before =
            Graph::read_as(input, syntax).await.with_notes(&notes).await;
        let after = Graph::read_as(&output, syntax).await;
        assert_eq!(before.len(), after.len(), "{syntax}");
        assert_eq!(
            before.fingerprint(),
            after.fingerprint(),
            "{syntax}"
        );
        let (again, notes) = formatter.with_notes(expected, syntax).await;
        assert_eq!(again, expected, "{syntax}");
        assert_eq!(notes, []);
    }
}

/// Comments of every kind, with a number to find them.
fn comment(random: &mut Random, number: usize) -> String {
    let texts = [
        "Remark <n> in words",
        "Remark <n> in words\n#   on two lines",
        "ex:n<n> a ex:Order .",
        "ex:n<n> ;",
        "#### Heading <n> ####",
        "TODO <n>",
        "Copyright <n> by nobody we know",
        "vim: ts=<n> and so on",
        "one <n>\n# two three",
    ];
    texts[random.below(texts.len())].replace("<n>", &format!("z{number}z"))
}

/// Statements with comments wherever a line can start or end.
fn document(random: &mut Random) -> (String, usize) {
    let mut graph = Generated::tree(random);
    let owl = "http://www.w3.org/2002/07/owl#";
    let a = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
    for number in 0..random.below(3) {
        let line = format!("<urn:ontology:{number}> {a} <{owl}Ontology> .\n");
        graph.0.push(line);
    }
    random.shuffle(&mut graph.0);
    let mut lines = vec!["PREFIX a: <http://a.example/>".to_owned()];
    lines.push("PREFIX unused: <http://unused.example/>".to_owned());
    if random.below(2) == 0 {
        lines.push(format!("PREFIX owl: <{owl}>"));
    }
    lines.extend(graph.0.iter().map(|line| line.trim_end().to_owned()));
    let mut text = String::new();
    let mut count = 0;
    let mut space = |text: &mut String, random: &mut Random| {
        while random.below(3) == 0 {
            count += 1;
            let end = if random.below(3) == 0 { "\n\n" } else { "\n" };
            write!(text, "# {}{end}", comment(random, count)).unwrap();
        }
    };
    for line in lines {
        space(&mut text, random);
        // The subject, the property and the value.
        let split = random.below(3);
        let parts: Vec<_> = line.splitn(split + 1, ' ').collect();
        for (at, part) in parts.iter().enumerate() {
            if at > 0 {
                text.push('\n');
                space(&mut text, random);
            }
            text.push_str(part);
        }
        text.push('\n');
    }
    space(&mut text, random);
    (text, count)
}

#[tokio::test]
async fn nothing_is_lost_and_only_the_notes_are_new() {
    let formatter = Canonical::new();
    let mut converted = 0;
    for seed in 0..200 {
        let mut random = Random::new(seed);
        let (source, count) = document(&mut random);
        let (output, notes) =
            formatter.with_notes(&source, Syntax::Turtle).await;
        for number in 1..=count {
            let mark = format!("z{number}z");
            assert!(
                output.contains(&mark),
                "{mark} in {source}\n{output}"
            );
        }
        let before = Graph::read(&source).await.with_notes(&notes).await;
        let after = Graph::read(&output).await;
        assert_eq!(
            before.fingerprint(),
            after.fingerprint(),
            "{source}"
        );
        let (again, more) = formatter.with_notes(&output, Syntax::Turtle).await;
        assert_eq!(more, [], "seed {seed}: {source}\n{output}");
        assert_eq!(again, output, "seed {seed}: {source}");
        converted += notes.len();

        // RDF/XML that has comments in the same places.
        let kept = formatter
            .convert(&source, Syntax::Turtle, Syntax::RdfXml)
            .await;
        let Ok(kept) = kept else {
            continue;
        };
        let (output, notes) = formatter.with_notes(&kept, Syntax::RdfXml).await;
        let before = Graph::read_as(&kept, Syntax::RdfXml)
            .await
            .with_notes(&notes)
            .await;
        let after = Graph::read_as(&output, Syntax::RdfXml).await;
        assert_eq!(
            before.fingerprint(),
            after.fingerprint(),
            "{kept}"
        );
        let (again, more) = formatter.with_notes(&output, Syntax::RdfXml).await;
        assert_eq!(more, [], "seed {seed}: {kept}\n{output}");
        assert_eq!(again, output, "seed {seed}: {kept}");
    }
    assert!(converted > 150, "{converted}");
}

/// A very long comment is not a remark, and it stays whole.
#[tokio::test]
async fn a_long_text_stays_a_comment() {
    let formatter = Canonical::new();
    let line = "# This is one line of a long story.\n";
    for count in [1000, 5000] {
        let text = format!(
            "{}<urn:a>\n    <urn:p> 1 ;\n.\n",
            line.repeat(count)
        );
        let (output, notes) = formatter.with_notes(&text, Syntax::Turtle).await;
        assert_eq!(output == text, count == 5000);
        assert_eq!(notes.len(), usize::from(count == 1000));
    }
}

#[tokio::test]
async fn the_command_reports_every_note() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    folder.write("a.ttl", TURTLE[0]).await;
    let reports = "a.ttl:6: note: this comment is now a skos:editorialNote \
                   of <http://example.com/shop#>\n\
                   a.ttl:24: note: this comment is now a skos:editorialNote \
                   of <http://example.com/shop#order-7>\n\
                   a.ttl:33: note: this comment is now a skos:editorialNote \
                   of <http://example.com/shop#ada>\n\
                   a.ttl:36: note: this comment is left out, because \
                   <http://example.com/shop#cup> has the same \
                   skos:editorialNote\n\
                   a.ttl: note: 15 comments stay comments\n";
    let check = folder.run(&["--check", "a.ttl"], "").await;
    assert_eq!(check.errors, reports);
    assert_eq!(
        (check.code, check.output.as_str()),
        (1, "a.ttl\n")
    );
    assert_eq!(folder.read("a.ttl").await, TURTLE[0]);
    let ran = folder.run(&["a.ttl"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, reports));
    assert_eq!(folder.read("a.ttl").await, TURTLE[1]);
    let check = folder.run(&["--check", "a.ttl"], "").await;
    assert_eq!((check.code, check.errors.as_str()), (0, ""));

    folder.write("b.ttl", TURTLE[0]).await;
    let kept = folder.run(&["--keep-comments", "b.ttl"], "").await;
    assert_eq!((kept.code, kept.errors.as_str()), (0, ""));
    let text = folder.read("b.ttl").await;
    assert_eq!(text.matches("editorialNote").count(), 1);
    for options in ["--remove-comments", "--fibo"] {
        let both = ["--keep-comments", options, "b.ttl"];
        assert_eq!(folder.run(&both, "").await.code, 2);
    }
}
