//! [`Digest`] — whether two documents say the same.

use {
    super::aliases::Aliases,
    blake3::{Hash, Hasher},
    rdf_jsonld_codec::{JsonText, JsonToken},
};

/// Sums up a document: each name, each value as it is written, and their
/// places. Only three things can differ in documents with the same digest: the
/// order of the members of an object, that of the items of the `@graph` at the
/// top, and whether a character that nobody sees is there itself or as a code.
pub(super) struct Digest<'a> {
    aliases: &'a Aliases,
    // bounded: the depth that the reader allows.
    open:    Vec<Part>,
    whole:   Option<Hash>,
}

/// An object or an array whose end was not read yet.
struct Part {
    kind:  Kind,
    /// The name of the member whose value comes now.
    name:  Option<Hash>,
    /// Whether that value is the graph, if it is an array.
    graph: bool,
    sum:   [u64; 4],
    count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Object = 1,
    /// The order of the items counts.
    Array  = 2,
    /// It does not.
    Graph  = 3,
}

impl<'a> Digest<'a> {
    pub(super) const fn new(aliases: &'a Aliases) -> Self {
        Self { aliases, open: Vec::new(), whole: None }
    }

    pub(super) fn add(&mut self, token: &JsonToken) {
        let value = match token {
            JsonToken::StartObject => return self.start(Kind::Object),
            JsonToken::StartArray => {
                let is_graph = self.open.len() == 1 &&
                    self.open.last().is_some_and(|it| it.graph);
                let kind = if is_graph { Kind::Graph } else { Kind::Array };
                return self.start(kind);
            },
            JsonToken::Name(name) => {
                if let Some(part) = self.open.last_mut() {
                    part.name = Some(Self::string(b'k', name));
                    part.graph = self.aliases.is_graph(&name.value());
                }
                return;
            },
            JsonToken::End => {
                let Some(part) = self.open.pop() else { return };
                part.hash()
            },
            JsonToken::String(text) => Self::string(b's', text),
            JsonToken::Number(number) => Self::text(b'n', number.as_str()),
            JsonToken::Boolean(true) => Self::text(b't', ""),
            JsonToken::Boolean(false) => Self::text(b'f', ""),
            JsonToken::Null => Self::text(b'0', ""),
        };
        match self.open.last_mut() {
            Some(part) => part.add(&value),
            None => self.whole = Some(value),
        }
    }

    /// The digest of the whole document.
    pub(super) const fn finish(&self) -> Option<Hash> { self.whole }

    fn start(&mut self, kind: Kind) {
        self.open.push(Part {
            kind,
            name: None,
            graph: false,
            sum: [0; 4],
            count: 0,
        });
    }

    fn string(tag: u8, text: &JsonText) -> Hash {
        let text = text.clone().with_invisible_as_codes();
        Self::text(tag, text.as_written())
    }

    fn text(tag: u8, text: &str) -> Hash {
        let mut hasher = Hasher::new();
        hasher.update(&[tag]).update(text.as_bytes());
        hasher.finalize()
    }
}

impl Part {
    /// Add a value, with its name in an object and its place in an array.
    fn add(&mut self, value: &Hash) {
        let mut hasher = Hasher::new();
        match self.kind {
            Kind::Object => {
                if let Some(name) = self.name.take() {
                    hasher.update(name.as_bytes());
                }
            },
            Kind::Array => {
                hasher.update(&self.count.to_le_bytes());
            },
            Kind::Graph => {},
        }
        let hash = hasher.update(value.as_bytes()).finalize();
        let (words, _) = hash.as_bytes().as_chunks::<8>();
        for (sum, word) in self.sum.iter_mut().zip(words) {
            *sum = sum.wrapping_add(u64::from_le_bytes(*word));
        }
        self.count += 1;
    }

    fn hash(&self) -> Hash {
        let mut hasher = Hasher::new();
        hasher.update(&[self.kind as u8]);
        for word in self.sum.iter().chain([&self.count]) {
            hasher.update(&word.to_le_bytes());
        }
        hasher.finalize()
    }
}
