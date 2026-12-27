//! [`Aliases`] — the names that the context of a document gives to keywords.

use {
    super::tokens::Tokens,
    crate::FormatError,
    rdf_jsonld_codec::JsonToken,
    std::collections::BTreeSet,
    tokio::io::AsyncRead,
};

/// The other names of `@id` and `@graph` in the document itself. A context
/// that is not in the document could change every name, so only what comes
/// after one counts.
#[derive(Debug, Default)]
pub(super) struct Aliases {
    // bounded: together `MOST` names.
    ids:    BTreeSet<String>,
    graphs: BTreeSet<String>,
}

impl Aliases {
    /// No context needs more. If there are more, none counts.
    const MOST: usize = 64;

    /// Read `tokens` up to the end of the context of the document.
    pub(super) async fn read<R: AsyncRead + Unpin>(
        mut tokens: Tokens<R>,
    ) -> Result<Self, FormatError> {
        let mut depth = 0_usize;
        let mut context: Option<Reading> = None;
        while let Some(placed) = tokens.next().await? {
            let token = placed.token;
            if let Some(reading) = &mut context {
                if reading.add(token) {
                    return Ok(reading.finish());
                }
                continue;
            }
            match token {
                JsonToken::StartArray if depth == 0 => break,
                JsonToken::StartObject | JsonToken::StartArray => depth += 1,
                JsonToken::End => depth -= 1,
                JsonToken::Name(name)
                    if depth == 1 && name.value() == "@context" =>
                {
                    context = Some(Reading::default());
                },
                _ => {},
            }
        }
        Ok(Self::default())
    }

    pub(super) fn is_id(&self, name: &str) -> bool { self.ids.contains(name) }

    pub(super) fn is_graph(&self, name: &str) -> bool {
        name == "@graph" || self.graphs.contains(name)
    }

    fn set(&mut self, term: &str, iri: Option<&str>) {
        self.ids.remove(term);
        self.graphs.remove(term);
        if self.ids.len() + self.graphs.len() > Self::MOST {
            return;
        }
        match iri {
            Some("@id") => self.ids.insert(term.to_owned()),
            Some("@graph") => self.graphs.insert(term.to_owned()),
            _ => false,
        };
    }
}

/// Reads the value of a `@context`.
#[derive(Debug, Default)]
struct Reading {
    /// Before the object that is being read.
    before:     Aliases,
    /// In that object, which can come before its `@import`.
    inside:     Aliases,
    depth:      usize,
    in_array:   bool,
    /// The names of the member at each of the two levels that count.
    term:       String,
    part:       String,
    /// What the definition of the term says it stands for.
    iri:        Option<String>,
    has_scopes: bool,
}

impl Reading {
    /// Add a token of the context. Returns whether it was the last one.
    fn add(&mut self, token: JsonToken) -> bool {
        // Those of the array do not count.
        let level = self.depth - usize::from(self.in_array);
        match token {
            JsonToken::StartArray if self.depth == 0 => {
                self.in_array = true;
                self.depth = 1;
            },
            JsonToken::StartObject | JsonToken::StartArray => {
                self.depth += 1;
                if level == 1 {
                    self.iri = None;
                }
            },
            JsonToken::End => {
                self.depth -= 1;
                match level {
                    2 => {
                        let iri = self.iri.take();
                        self.define(iri.as_deref());
                    },
                    1 => self.before.absorb(std::mem::take(&mut self.inside)),
                    _ => {},
                }
            },
            JsonToken::Name(name) => {
                let name = name.value().into_owned();
                match level {
                    1 => self.term = name,
                    2 => {
                        self.has_scopes |= name == "@context";
                        self.part = name;
                    },
                    _ => {},
                }
                return false;
            },
            // Another document, or `null`: no name is certain any more.
            _ if level == 0 => self.before = Aliases::default(),
            JsonToken::String(iri) if level == 1 => {
                self.define(Some(&iri.value()));
            },
            JsonToken::String(iri) if level == 2 && self.part == "@id" => {
                self.iri = Some(iri.value().into_owned());
            },
            _ if level == 1 => self.define(None),
            _ => {},
        }
        self.depth == 0
    }

    fn define(&mut self, iri: Option<&str>) {
        if self.term == "@import" {
            self.before = Aliases::default();
        }
        self.before.set(&self.term, None);
        self.inside.set(&self.term, iri);
    }

    fn finish(&mut self) -> Aliases {
        let mut found = std::mem::take(&mut self.before);
        if self.has_scopes {
            // The type of the document could change what its names mean.
            found.graphs.clear();
        }
        if found.ids.len() + found.graphs.len() > Aliases::MOST {
            return Aliases::default();
        }
        found
    }
}

impl Aliases {
    fn absorb(&mut self, other: Self) {
        self.ids.extend(other.ids);
        self.graphs.extend(other.graphs);
    }
}
