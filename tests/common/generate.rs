//! Random graphs with everything that RDF 1.2 has.

use super::random::Random;

/// Statements, one per line, without prefixes.
pub struct Generated(pub Vec<String>);

impl Generated {
    const PREFIXES: &str = "PREFIX a: <http://a.example/>\n\
                            PREFIX b: <http://a.example/b#>\n\
                            PREFIX c: <http://c.example/x/>\n";

    /// A graph whose blank nodes are trees, lists, shared nodes and cycles.
    pub fn graph(random: &mut Random) -> Self {
        let mut lines = Vec::new();
        for _ in 0..=random.below(12) {
            let subject = Self::iri(random);
            Self::describe(&subject, 0, random, &mut lines);
        }
        for _ in 0..random.below(3) {
            Self::tangle(random, &mut lines);
        }
        lines.sort();
        lines.dedup();
        Self(lines)
    }

    /// A graph with named subjects and trees of blank nodes below them.
    pub fn tree(random: &mut Random) -> Self {
        let mut lines = Vec::new();
        for _ in 0..4 + random.below(20) {
            let subject = Self::iri(random);
            Self::describe(&subject, 0, random, &mut lines);
        }
        lines.sort();
        lines.dedup();
        Self(lines)
    }

    pub fn document(&self) -> String {
        format!("{}{}", Self::PREFIXES, self.0.concat())
    }

    /// The graph in N-Triples, with its languages in lower case, as the
    /// canonical form has them.
    pub fn plain(&self) -> String {
        let integer = "<http://www.w3.org/2001/XMLSchema#integer>";
        let text = self.0.concat().replace("@EN", "@en");
        let text = text.replace("@nl-BE", "@nl-be");
        let words = text.split(' ').map(|word| {
            match word.parse::<u8>() {
                Ok(number) => format!("\"{number}\"^^{integer}"),
                Err(_) => word.to_owned(),
            }
        });
        words.collect::<Vec<_>>().join(" ")
    }

    /// Another statement about one of the named subjects.
    pub fn statement(random: &mut Random) -> String {
        let (subject, property) = (Self::iri(random), Self::property(random));
        format!("{subject} {property} {} .\n", Self::leaf(random))
    }

    fn describe(
        subject: &str,
        depth: usize,
        random: &mut Random,
        lines: &mut Vec<String>,
    ) {
        for _ in 0..random.below(5) {
            let property = Self::property(random);
            let object = match random.below(6) {
                0 if depth < 4 => {
                    let node = Self::node(random);
                    Self::describe(&node, depth + 1, random, lines);
                    node
                },
                1 if depth < 4 => Self::list(depth, random, lines),
                _ => Self::leaf(random),
            };
            lines.push(format!("{subject} {property} {object} .\n"));
        }
    }

    fn list(
        depth: usize,
        random: &mut Random,
        lines: &mut Vec<String>,
    ) -> String {
        let rdf = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
        let mut rest = format!("<{rdf}nil>");
        for _ in 0..random.below(5) {
            let cell = Self::node(random);
            let member = if random.below(4) == 0 {
                let node = Self::node(random);
                Self::describe(&node, depth + 1, random, lines);
                node
            } else {
                Self::leaf(random)
            };
            lines.push(format!("{cell} <{rdf}first> {member} .\n"));
            lines.push(format!("{cell} <{rdf}rest> {rest} .\n"));
            rest = cell;
        }
        rest
    }

    /// A few nodes that refer to each other.
    fn tangle(random: &mut Random, lines: &mut Vec<String>) {
        let count = 1 + random.below(5);
        let nodes: Vec<_> = (0..count).map(|_| Self::node(random)).collect();
        for _ in 0..random.below(3 * count) {
            let (from, to) = (
                &nodes[random.below(count)],
                &nodes[random.below(count)],
            );
            let property = Self::property(random);
            lines.push(match random.below(5) {
                0 => format!("{from} {property} {} .\n", Self::leaf(random)),
                1 => {
                    format!(
                        "{from} {property} <<( {to} {property} {} )>> .\n",
                        Self::leaf(random)
                    )
                },
                2 => format!("{} {property} {to} .\n", Self::iri(random)),
                _ => format!("{from} {property} {to} .\n"),
            });
        }
    }

    fn node(random: &mut Random) -> String {
        format!("_:g{}", random.below(1 << 48))
    }

    fn iri(random: &mut Random) -> String {
        let namespace = [
            "http://a.example/",
            "http://a.example/b#",
            "http://c.example/x/",
            "http://other.example/NoPrefix/",
            "urn:x:",
        ][random.below(5)];
        format!("<{namespace}n{}>", random.below(9))
    }

    fn property(random: &mut Random) -> String {
        [
            "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>",
            "<http://www.w3.org/2000/01/rdf-schema#label>",
            "<http://www.w3.org/2000/01/rdf-schema#seeAlso>",
            "<http://a.example/p>",
            "<http://a.example/q>",
            "<http://c.example/x/r>",
            "<http://undeclared.example/ns#p>",
        ][random.below(7)]
        .to_owned()
    }

    fn leaf(random: &mut Random) -> String {
        const TEXTS: [&str; 6] = [
            "a",
            "two\\nlines",
            "\\\"quoted\\\"",
            "",
            "long text that takes a good part of one line",
            "\u{e9}\u{1F600}",
        ];
        const SUFFIXES: [&str; 6] = [
            "",
            "@en",
            "@EN",
            "@nl-BE",
            "@ar--rtl",
            "^^<http://a.example/type>",
        ];
        match random.below(4) {
            0 => format!("{}", random.below(100)),
            1 => {
                let text = TEXTS[random.below(TEXTS.len())];
                format!(
                    "\"{text}\"{}",
                    SUFFIXES[random.below(SUFFIXES.len())]
                )
            },
            _ => Self::iri(random),
        }
    }
}
