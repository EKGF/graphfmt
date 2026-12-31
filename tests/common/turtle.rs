//! Graphs in form 1: read, compared, written in another order.

use {
    super::{fingerprint::statements, random::Random},
    graphfmt::{
        CanonicalFormatter,
        CanonicalOptions,
        Comments,
        DocumentBase,
        EditorialNote,
        FormatBudget,
        FormatError,
        LeftOutComments,
        PrefixPrecedence,
        ProjectPrefixes,
        Syntax as Language,
        WriterSink,
    },
    iri_rfc3987::Iri,
    rdf_line_codec::{LineSyntax, RdfVersion as LineVersion, RecordReader},
    rdf_structural_model::{
        BlankNodeId,
        DatasetItem,
        GraphName,
        LanguageTag,
        Literal,
        LiteralFacets,
        LiteralMetadata,
        Subject,
        Term,
        Triple,
    },
    rdf_turtle_codec::{RdfVersion, ReadLimits, Syntax, TurtleReader},
    sort_governor::{SorterConfig, SorterHandle, StaticPressure},
    std::{
        collections::{BTreeMap, HashSet, hash_map::DefaultHasher},
        fmt::Write as _,
        hash::{Hash, Hasher},
        num::NonZeroUsize,
        sync::Arc,
    },
};

/// The formatter for form 1 as a library, for text in memory.
#[derive(Clone)]
pub struct Canonical(CanonicalFormatter);

impl Canonical {
    pub fn new() -> Self { Self::with_budget(FormatBudget::default()) }

    pub fn with_budget(budget: FormatBudget) -> Self {
        let sorter = SorterHandle::spawn(
            SorterConfig::from_fd_limit(256),
            64,
            Arc::new(StaticPressure::new(512 * 1024 * 1024, 0)),
            std::env::temp_dir(),
        );
        let scratch = std::env::temp_dir();
        Self(CanonicalFormatter::new(sorter, scratch, budget))
    }

    /// Format a Turtle document.
    pub async fn format(&self, text: &str) -> Result<String, FormatError> {
        self.convert(text, Language::Turtle, Language::Turtle).await
    }

    const fn options(comments: Comments) -> CanonicalOptions {
        let precedence = PrefixPrecedence::DocumentFirst;
        CanonicalOptions {
            comments,
            precedence,
            base: None,
            needs_keyword: false,
            relative_iris: None,
        }
    }

    /// Format a document as the command does by default. Returns the comments
    /// that became notes too.
    pub async fn with_notes(
        &self,
        text: &str,
        syntax: Language,
    ) -> (String, Vec<EditorialNote>) {
        let made = self.convert_with_notes(text, (syntax, syntax)).await;
        let (output, notes, lost) = made.unwrap();
        assert_eq!(lost.count(), 0);
        (output, notes)
    }

    /// Convert a document as the command does by default.
    pub async fn convert_with_notes(
        &self,
        text: &str,
        syntaxes: (Language, Language),
    ) -> Result<(String, Vec<EditorialNote>, LeftOutComments), FormatError>
    {
        let project = ProjectPrefixes::default();
        let text = text.as_bytes();
        let options = Self::options(Comments::ToNotes);
        let document = self.0.prepare(text, None, syntaxes, &project, options);
        let mut document = Box::pin(document).await?;
        let lost = document.lost_comments();
        let mut taken = document.take_notes();
        let mut notes = Vec::new();
        while let Some(note) = taken.next().await? {
            notes.push(note);
        }
        let mut sink = WriterSink(Vec::new());
        document.write(&mut sink).await?;
        Ok((String::from_utf8(sink.0).unwrap(), notes, lost))
    }

    pub async fn convert(
        &self,
        text: &str,
        from: Language,
        to: Language,
    ) -> Result<String, FormatError> {
        self.make(text, (from, to), Comments::Keep).await
    }

    /// Format a document as with `--remove-comments`.
    pub async fn without_comments(
        &self,
        text: &str,
        syntax: Language,
    ) -> String {
        let made = self.make(text, (syntax, syntax), Comments::Remove).await;
        made.unwrap()
    }

    async fn make(
        &self,
        text: &str,
        syntaxes: (Language, Language),
        comments: Comments,
    ) -> Result<String, FormatError> {
        let project = ProjectPrefixes::default();
        let text = text.as_bytes();
        let options = Self::options(comments);
        let document = self.0.prepare(text, None, syntaxes, &project, options);
        let mut sink = WriterSink(Vec::new());
        Box::pin(document).await?.write(&mut sink).await?;
        Ok(String::from_utf8(sink.0).unwrap())
    }

    /// Why a document that has this address is refused.
    pub async fn refusal(
        &self,
        syntaxes: (Language, Language),
        base: Option<DocumentBase>,
    ) -> Option<FormatError> {
        let project = ProjectPrefixes::default();
        let options =
            CanonicalOptions { base, ..Self::options(Comments::Keep) };
        let text = "".as_bytes();
        let document = self.0.prepare(text, None, syntaxes, &project, options);
        Box::pin(document).await.err()
    }
}

/// The distinct statements of a document.
#[derive(Clone)]
pub struct Graph(Vec<Triple>);

impl Graph {
    pub fn new(triples: impl IntoIterator<Item = Triple>) -> Self {
        let mut seen = HashSet::new();
        let mut distinct = Vec::new();
        for triple in triples {
            if seen.insert(triple.clone()) {
                distinct.push(triple);
            }
        }
        Self(distinct)
    }

    pub async fn read_as(text: &str, language: Language) -> Self {
        match language {
            // Every N-Triples document is one in Turtle.
            Language::Turtle | Language::NTriples => Self::read(text).await,
            Language::RdfXml => Self::new(statements(text).await),
            Language::TriG => Self::of_dataset(text).await,
            Language::NQuads => Self::of_items(Self::lines_of(text).await),
            other => panic!("the tests cannot read {other}"),
        }
    }

    pub async fn read(text: &str) -> Self {
        let items = Self::items(text, Syntax::Turtle).await;
        Self::new(items.into_iter().filter_map(|item| {
            match item {
                DatasetItem::Quad(quad) => Some(quad.into_parts().0),
                DatasetItem::Graph(_) => None,
            }
        }))
    }

    /// A dataset as one graph: each graph is a subject, and each statement in
    /// it is a triple term about that subject. So nothing that a dataset says
    /// is lost, and graphs can be compared as statements are.
    pub async fn of_dataset(text: &str) -> Self {
        Self::of_items(Self::items(text, Syntax::TriG).await)
    }

    async fn lines_of(text: &str) -> Vec<DatasetItem> {
        let scope = Iri::parse_owned("urn:test".to_owned()).unwrap();
        let syntax = LineSyntax::new(scope, LineVersion::V12, 255);
        let mut records = RecordReader::new(
            text.as_bytes(),
            NonZeroUsize::new(1 << 24).unwrap(),
        );
        let mut items = Vec::new();
        while let Some(quad) = syntax.next_nquad(&mut records).await.unwrap() {
            items.push(DatasetItem::Quad(quad));
        }
        items
    }

    fn of_items(items: Vec<DatasetItem>) -> Self {
        let iri = |text: &str| Iri::parse_owned(text.to_owned()).unwrap();
        let name = |graph: &GraphName| {
            match graph.clone() {
                GraphName::Default => None,
                GraphName::Iri(iri) => Some(Subject::Iri(iri)),
                GraphName::BlankNode(node) => Some(Subject::BlankNode(node)),
                GraphName::Extension(never) => match never {},
            }
        };
        let is_graph = |graph| {
            let kind = Term::Iri(iri("urn:test:graph"));
            Triple::new(graph, iri("urn:test:is"), kind)
        };
        let mut triples = Vec::new();
        for item in items {
            triples.extend(name(item.graph()).map(is_graph));
            if let DatasetItem::Quad(quad) = item {
                let (triple, graph) = quad.into_parts();
                triples.push(match name(&graph) {
                    None => triple,
                    Some(graph) => {
                        let term = Term::Triple(Box::new(triple));
                        Triple::new(graph, iri("urn:test:has"), term)
                    },
                });
            }
        }
        Self::new(triples)
    }

    async fn items(text: &str, syntax: Syntax) -> Vec<DatasetItem> {
        let iri = |text: &str| Iri::parse_owned(text.to_owned()).unwrap();
        let limits = ReadLimits {
            token_bytes: NonZeroUsize::new(1 << 24).unwrap(),
            prefixes:    4096,
        };
        let mut reader = TurtleReader::new(
            text.as_bytes(),
            syntax,
            RdfVersion::V12,
            iri("urn:test"),
            limits,
        )
        .with_nesting_limit(4096);
        let mut items = Vec::new();
        loop {
            match reader.next_item().await {
                Ok(Some(item)) => items.push(item),
                Ok(None) => return items,
                Err(error) => {
                    panic!("{error} at {:?}", reader.error_position())
                },
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Triple> { self.0.iter() }

    /// The graph with its languages in lower case, as N-Triples and N-Quads
    /// have them. It is the same graph in RDF.
    pub fn lowered(&self) -> Self { Self::new(self.0.iter().map(lowered)) }

    pub fn len(&self) -> usize { self.0.len() }

    /// These statements, and the `notes` that comments became.
    pub async fn with_notes(self, notes: &[EditorialNote]) -> Self {
        let mut lines = String::new();
        for note in notes {
            let text = note.text().replace('\\', "\\\\");
            let text = text.replace('"', "\\\"").replace('\n', "\\n");
            let (subject, property) = (note.subject(), EditorialNote::PROPERTY);
            let line = format!("<{subject}> <{property}> \"{text}\" .");
            match note.graph() {
                None => writeln!(lines, "{line}"),
                Some(name) if name.starts_with("_:") => {
                    writeln!(lines, "GRAPH {name} {{ {line} }}")
                },
                Some(name) => writeln!(lines, "GRAPH <{name}> {{ {line} }}"),
            }
            .unwrap();
        }
        let notes = Self::of_dataset(&lines).await;
        Self::new(self.0.into_iter().chain(notes.0))
    }

    /// The statements one by one, without any prefix.
    pub fn lines(&self) -> Vec<String> { self.0.iter().map(line).collect() }

    /// A document with the same statements in a random order, and with other
    /// labels. `head` goes first.
    pub fn shuffled(&self, head: &str, random: &mut Random) -> String {
        let mut lines = self.lines();
        random.shuffle(&mut lines);
        let mut labels = BTreeMap::new();
        let mut document = head.to_owned();
        for line in lines {
            let mut parts = line.split("_:");
            document.push_str(parts.next().unwrap());
            for part in parts {
                let end = part.find(' ').unwrap();
                let label = labels.len();
                let label = labels
                    .entry(part[..end].to_owned())
                    .or_insert_with(|| random.below(1 << 40) * 4096 + label);
                write!(document, "_:x{label}{}", &part[end..]).unwrap();
            }
        }
        document
    }

    /// Equal for graphs that differ in blank node labels alone and, but for
    /// contrived graphs, for no others. It shares no code with the formatter.
    pub fn fingerprint(&self) -> Vec<u64> {
        let mut colors = BTreeMap::<String, u64>::new();
        // Colours that are all different do not change any more.
        for _ in 0..self.0.len().min(24) + 2 {
            let mut next = BTreeMap::<String, Vec<u64>>::new();
            for triple in &self.0 {
                let hash = color(triple, &colors);
                nodes(triple, &mut |node, place| {
                    let label = node.label().to_owned();
                    next.entry(label).or_default().push(of(&(hash, place)));
                });
            }
            colors = next
                .into_iter()
                .map(|(node, mut hashes)| {
                    hashes.sort_unstable();
                    (node, of(&hashes))
                })
                .collect();
        }
        let mut hashes: Vec<_> =
            self.0.iter().map(|triple| color(triple, &colors)).collect();
        hashes.sort_unstable();
        hashes
    }
}

fn lowered(triple: &Triple) -> Triple {
    let object = match triple.object() {
        Term::Triple(nested) => Term::Triple(Box::new(lowered(nested))),
        Term::Literal(literal) => {
            let metadata = literal.metadata();
            let lower = |tag: &LanguageTag| {
                let tag = tag.as_str().to_ascii_lowercase();
                LanguageTag::try_new(tag).unwrap()
            };
            let facets = match metadata.facets() {
                LiteralFacets::None => LiteralFacets::None,
                LiteralFacets::Language(tag) => {
                    LiteralFacets::Language(lower(tag))
                },
                LiteralFacets::Directional { language, direction } => {
                    LiteralFacets::Directional {
                        language:  lower(language),
                        direction: *direction,
                    }
                },
            };
            let datatype = metadata.datatype().clone();
            let metadata = LiteralMetadata::new(datatype, facets);
            let text = literal.lexical().to_owned();
            Term::Literal(Literal::try_new(text, metadata).unwrap())
        },
        other => other.clone(),
    };
    let subject = triple.subject().clone();
    Triple::new(subject, triple.predicate().clone(), object)
}

fn of(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn nodes(triple: &Triple, see: &mut dyn FnMut(&BlankNodeId<String>, u8)) {
    if let Subject::BlankNode(node) = triple.subject() {
        see(node, 0);
    }
    match triple.object() {
        Term::BlankNode(node) => see(node, 1),
        Term::Triple(nested) => {
            nodes(nested, &mut |node, place| see(node, place + 2));
        },
        _ => {},
    }
}

fn color(triple: &Triple, colors: &BTreeMap<String, u64>) -> u64 {
    let node = |node: &BlankNodeId<String>| {
        colors.get(node.label()).copied().unwrap_or(0)
    };
    let subject = match triple.subject() {
        Subject::BlankNode(label) => of(&(0, node(label))),
        other => of(&(1, other)),
    };
    let object = match triple.object() {
        Term::BlankNode(label) => of(&(0, node(label))),
        Term::Triple(nested) => of(&(1, color(nested, colors))),
        other => of(&(2, other)),
    };
    of(&(subject, triple.predicate(), object))
}

fn line(triple: &Triple) -> String { format!("{} .\n", statement(triple)) }

fn statement(triple: &Triple) -> String {
    let subject = match triple.subject() {
        Subject::Iri(iri) => format!("<{iri}>"),
        Subject::BlankNode(node) => format!("_:{}", node.label()),
        Subject::Extension(never) => match *never {},
    };
    let object = match triple.object() {
        Term::Iri(iri) => format!("<{iri}>"),
        Term::BlankNode(node) => format!("_:{}", node.label()),
        Term::Triple(nested) => format!("<<( {} )>>", statement(nested)),
        Term::Literal(literal) => {
            let mut text = String::from("\"");
            for letter in literal.lexical().chars() {
                match letter {
                    '"' => text.push_str("\\\""),
                    '\\' => text.push_str("\\\\"),
                    // The underscore keeps `_:` out of the text.
                    '_' | '\0'..=' ' => {
                        write!(text, "\\u{:04X}", u32::from(letter)).unwrap();
                    },
                    _ => text.push(letter),
                }
            }
            text.push('"');
            match literal.metadata().facets() {
                LiteralFacets::None => {
                    write!(text, "^^<{}>", literal.metadata().datatype())
                },
                LiteralFacets::Language(tag) => {
                    write!(text, "@{}", tag.as_str())
                },
                LiteralFacets::Directional { language, direction } => {
                    let direction = direction.as_str();
                    write!(text, "@{}--{direction}", language.as_str())
                },
            }
            .unwrap();
            text
        },
        Term::Extension(never) => match *never {},
    };
    format!("{subject} <{}> {object}", triple.predicate())
}
