//! Random documents with comments of every kind.

use {
    super::{generate::Generated, random::Random},
    std::fmt::Write as _,
};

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
pub fn document(random: &mut Random) -> (String, usize) {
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
