//! Finds the graph that has no name.

use {
    super::{super::tokens::Tokens, second_look::SecondLook},
    crate::FormatError,
    rdf_jsonld_codec::JsonToken,
    rdf_structural_model::DocumentPosition,
};

/// An object or array that is being read.
struct Open {
    start:     DocumentPosition,
    /// The member that is being read. An array has that of its object.
    member:    String,
    has_graph: bool,
    has_id:    bool,
    /// Whether it says more than its graph and its context.
    has_more:  bool,
}

impl Open {
    fn new(start: DocumentPosition, member: String) -> Self {
        Self {
            start,
            member,
            has_graph: false,
            has_id: false,
            has_more: false,
        }
    }

    fn name(&mut self, name: &str) {
        match name {
            "@graph" => self.has_graph = true,
            "@id" => self.has_id = true,
            "@context" => {},
            _ => self.has_more = true,
        }
        name.clone_into(&mut self.member);
    }

    /// Whether this text can give a keyword another name, or make a graph
    /// without the keyword. A context elsewhere can do that too.
    fn hides_graphs(&self, text: &str) -> bool {
        match text {
            "@graph" => true,
            "@id" => self.member != "@type",
            _ => matches!(self.member.as_str(), "@context" | "@import"),
        }
    }

    /// Whether this is a graph without a name. The whole document is the
    /// default graph if it has nothing else.
    const fn is_nameless(&self, is_document: bool) -> bool {
        self.has_graph && !self.has_id && (self.has_more || !is_document)
    }
}

impl SecondLook<'_> {
    /// Where the object starts that is a graph without a name. `None` if more
    /// than one object can be it, or the context can hide one.
    pub(super) async fn nameless_graph(
        &self,
    ) -> Result<Option<DocumentPosition>, FormatError> {
        let mut tokens = Tokens::new(self.document.read().await?, self.budget);
        // bounded: by the depth that the reader allows.
        let mut open: Vec<Open> = Vec::new();
        let mut found = None;
        while let Some(placed) = tokens.next().await? {
            match placed.token {
                JsonToken::StartObject => {
                    open.push(Open::new(placed.start, String::new()));
                },
                JsonToken::StartArray => {
                    let member = open.last().map(|it| it.member.clone());
                    let member = member.unwrap_or_default();
                    open.push(Open::new(placed.start, member));
                },
                JsonToken::End => {
                    let Some(ended) = open.pop() else { break };
                    if ended.is_nameless(open.is_empty()) &&
                        found.replace(ended.start).is_some()
                    {
                        return Ok(None);
                    }
                },
                JsonToken::Name(name) => {
                    if let Some(open) = open.last_mut() {
                        open.name(&name.value());
                    }
                },
                JsonToken::String(text) => {
                    let text = text.value();
                    if open.last().is_some_and(|it| it.hides_graphs(&text)) {
                        return Ok(None);
                    }
                },
                _ => {},
            }
        }
        Ok(found)
    }
}
