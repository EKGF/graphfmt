//! The same graph in another document.

use {
    super::{fingerprint::statements, random::Random},
    rdf_structural_model::{Literal, LiteralFacets, Subject, Term, Triple},
    std::{collections::BTreeMap, fmt::Write as _},
};

/// Writes a document with one element per statement, in a random order and
/// with other blank node labels, under the declarations of the original.
pub struct Shuffler {
    head:     String,
    /// The prefix of the RDF namespace.
    rdf:      String,
    prefixes: Vec<(String, String)>,
    triples:  Vec<Triple>,
}

impl Shuffler {
    pub async fn new(text: &str) -> Self {
        // The canonical layout has no document type.
        let start = text.find("]>\n").map_or_else(
            || text.find("<rdf:RDF").unwrap(),
            |end| end + "]>\n".len(),
        );
        let end = start + text[start..].find('>').unwrap();
        // Two entities can be written as one string; expand them here.
        let mut root = text[start..end].trim_end_matches('/').to_owned();
        for entity in text[..start].split("<!ENTITY ").skip(1) {
            let (name, value) = entity.split_once(' ').unwrap();
            let value = value.split('"').nth(1).unwrap();
            root = root.replace(&format!("&{name};"), value);
        }
        let mut prefixes = Vec::new();
        for declaration in root.split("xmlns:").skip(1) {
            let (prefix, value) = declaration.split_once('=').unwrap();
            let namespace = value.split('"').nth(1).unwrap();
            prefixes.push((prefix.to_owned(), namespace.to_owned()));
        }
        let rdf = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
        let rdf = prefixes.iter().find(|it| it.1 == rdf).unwrap().0.clone();
        let head = format!("{}{}>\n", &text[..start], &text[start..end]);
        Self {
            head,
            rdf,
            prefixes,
            triples: statements(text).await,
        }
    }

    /// The declarations as Turtle, and the statements.
    pub fn into_turtle(self) -> (String, Vec<Triple>) {
        let mut head = String::new();
        for (prefix, namespace) in &self.prefixes {
            writeln!(head, "PREFIX {prefix}: <{namespace}>").unwrap();
        }
        (head, self.triples)
    }

    pub fn document(&self, random: &mut Random) -> String {
        let mut order: Vec<_> = (0..self.triples.len()).collect();
        random.shuffle(&mut order);
        let mut labels = BTreeMap::new();
        for triple in &self.triples {
            for node in [
                match triple.subject() {
                    Subject::BlankNode(node) => Some(node),
                    _ => None,
                },
                match triple.object() {
                    Term::BlankNode(node) => Some(node),
                    _ => None,
                },
            ]
            .into_iter()
            .flatten()
            {
                labels.entry(node.label()).or_insert(0);
            }
        }
        let mut numbers: Vec<_> = (0..labels.len()).collect();
        random.shuffle(&mut numbers);
        for (label, number) in labels.values_mut().zip(numbers) {
            *label = number;
        }
        let mut text = self.head.clone();
        for at in order {
            self.statement(&mut text, &self.triples[at], &labels);
        }
        writeln!(text, "</{}:RDF>", self.rdf).unwrap();
        text
    }

    fn statement(
        &self,
        text: &mut String,
        triple: &Triple,
        labels: &BTreeMap<&str, usize>,
    ) {
        let rdf = &self.rdf;
        let subject = match triple.subject() {
            Subject::Iri(iri) => {
                format!("{rdf}:about=\"{}\"", Self::escape(iri.as_str()))
            },
            Subject::BlankNode(node) => {
                format!("{rdf}:nodeID=\"n{}\"", labels[node.label()])
            },
            Subject::Extension(never) => match *never {},
        };
        let property = self.name(triple.predicate().as_str());
        write!(text, "<{rdf}:Description {subject}><{property}").unwrap();
        match triple.object() {
            Term::Iri(iri) => {
                let iri = Self::escape(iri.as_str());
                write!(text, " {rdf}:resource=\"{iri}\"/>").unwrap();
            },
            Term::BlankNode(node) => {
                let number = labels[node.label()];
                write!(text, " {rdf}:nodeID=\"n{number}\"/>").unwrap();
            },
            Term::Literal(literal) => {
                let value = Self::escape(literal.lexical());
                let kind = self.kind(literal);
                write!(text, "{kind}>{value}</{property}>").unwrap();
            },
            other => panic!("{other:?}"),
        }
        writeln!(text, "</{rdf}:Description>").unwrap();
    }

    fn kind(&self, literal: &Literal<String>) -> String {
        let datatype = literal.metadata().datatype().as_str();
        match literal.metadata().facets() {
            LiteralFacets::Language(tag) => {
                format!(" xml:lang=\"{}\"", tag.as_str())
            },
            _ if datatype.ends_with("XMLSchema#string") => String::new(),
            _ => {
                format!(
                    " {}:datatype=\"{}\"",
                    self.rdf,
                    Self::escape(datatype)
                )
            },
        }
    }

    fn name(&self, iri: &str) -> String {
        let (prefix, namespace) = self
            .prefixes
            .iter()
            .filter(|(_, namespace)| iri.starts_with(namespace.as_str()))
            .max_by_key(|(_, namespace)| namespace.len())
            .unwrap_or_else(|| panic!("no prefix for {iri}"));
        format!("{prefix}:{}", &iri[namespace.len()..])
    }

    fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\r', "&#13;")
    }
}
