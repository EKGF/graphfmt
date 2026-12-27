//! [`Reading`] — what one `@context` says about the names of keywords.

use {
    super::aliases::Aliases,
    rdf_jsonld_codec::JsonToken,
    std::{collections::BTreeMap, mem},
};

/// What the contexts that were read so far say.
#[derive(Debug, Clone, Default)]
pub(super) struct Known {
    aliases:    Aliases,
    /// Whether a name has a context of its own.
    has_scopes: bool,
}

impl Known {
    /// After a context that nobody can read here: it could change every name.
    pub(super) fn forget(self) -> Self {
        Self { aliases: Aliases::default(), ..self }
    }

    pub(super) fn into_aliases(self) -> Aliases {
        self.aliases.certain(self.has_scopes)
    }
}

/// The addresses that the objects of a context import, by the place of the
/// object.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Imports {
    // bounded: `Aliases::MOST` of them.
    found:       BTreeMap<usize, String>,
    is_too_long: bool,
}

/// What has to be done before the next token.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Nothing.
    Next,
    /// Read the context with this address.
    Follow(String),
}

/// Reads the value of a `@context`. A context counts on top of those before
/// it.
#[derive(Debug, Default)]
pub(super) struct Reading {
    /// Before the object that is being read.
    pub(super) known: Known,
    /// In that object.
    inside:           Aliases,
    /// Those that a reading before this one found. An object can have its
    /// `@import` at the end, but what it imports comes first.
    imports:          Imports,
    found:            Imports,
    /// The contexts at the top that were started.
    count:            usize,
    depth:            usize,
    in_array:         bool,
    /// The names of the member at each of the two levels that count.
    term:             String,
    part:             String,
    /// What the definition of the term says it stands for.
    iri:              Option<String>,
}

impl Reading {
    pub(super) fn new(known: Known, imports: Imports) -> Self {
        Self { known, imports, ..Self::default() }
    }

    /// Whether the last token was the end of the context.
    pub(super) const fn is_done(&self) -> bool {
        self.depth == 0 && (self.in_array || self.count > 0)
    }

    /// Those to give to another reading, if this one did not know them.
    pub(super) fn missed(&mut self) -> Option<Imports> {
        (self.found != self.imports).then(|| mem::take(&mut self.found))
    }

    pub(super) fn add(&mut self, token: JsonToken) -> Step {
        // The array does not count.
        let level = self.depth - usize::from(self.in_array);
        match token {
            JsonToken::StartArray if self.depth == 0 => {
                self.in_array = true;
                self.depth = 1;
            },
            JsonToken::End => {
                self.depth -= 1;
                self.end(level);
            },
            token if level == 0 => return self.start(token),
            JsonToken::StartObject | JsonToken::StartArray => {
                self.depth += 1;
                if level == 1 {
                    self.iri = None;
                }
            },
            JsonToken::Name(name) => {
                let name = name.value().into_owned();
                match level {
                    1 => self.term = name,
                    2 => {
                        self.known.has_scopes |= name == "@context";
                        self.part = name;
                    },
                    _ => {},
                }
            },
            JsonToken::String(iri) if level == 1 => {
                self.define(Some(&iri.value()));
            },
            JsonToken::String(iri) if level == 2 && self.part == "@id" => {
                self.iri = Some(iri.value().into_owned());
            },
            _ if level == 1 => self.define(None),
            _ => {},
        }
        Step::Next
    }

    /// One of the contexts at the top starts.
    fn start(&mut self, token: JsonToken) -> Step {
        let place = self.count;
        self.count += 1;
        match token {
            JsonToken::StartObject => {
                self.depth += 1;
                if self.imports.is_too_long {
                    self.forget();
                }
                match self.imports.found.get(&place) {
                    Some(iri) => Step::Follow(iri.clone()),
                    None => Step::Next,
                }
            },
            JsonToken::String(iri) => Step::Follow(iri.value().into_owned()),
            token => {
                self.depth +=
                    usize::from(matches!(token, JsonToken::StartArray));
                self.forget();
                Step::Next
            },
        }
    }

    fn end(&mut self, level: usize) {
        match level {
            2 => {
                let iri = self.iri.take();
                self.define(iri.as_deref());
            },
            1 => self.known.aliases.absorb(mem::take(&mut self.inside)),
            _ => {},
        }
    }

    fn define(&mut self, iri: Option<&str>) {
        if self.term == "@import" &&
            let Some(iri) = iri
        {
            if self.found.found.len() < Aliases::MOST {
                self.found.found.insert(self.count - 1, iri.to_owned());
            } else {
                self.found.is_too_long = true;
            }
        }
        self.known.aliases.set(&self.term, None);
        self.inside.set(&self.term, iri);
    }

    fn forget(&mut self) { self.known = mem::take(&mut self.known).forget(); }
}
