//! [`Outline`] — what has to be known of a document before it is read.

use {
    super::super::{role, tokens::Tokens},
    crate::FormatError,
    rdf_jsonld_codec::JsonToken,
    tokio::io::AsyncRead,
};

/// What the top of a document has.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Outline {
    /// Whether it, or an object that it lists, has a keyword.
    pub(super) has_keyword: bool,
    /// Where its context is, if it comes after its graph.
    pub(super) late:        Option<LateContext>,
}

/// A context after the graph, in bytes from the start of the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LateContext {
    /// After the `{` of the document.
    pub(super) front: u64,
    /// The start of its name.
    pub(super) start: u64,
    /// The start of what comes after its value: a name or the `}`.
    pub(super) next:  u64,
}

/// The members of the document that count.
#[derive(Debug, Default)]
struct Members {
    has_graph: bool,
    /// The start of the name of the context, if it comes after the graph.
    context:   Option<u64>,
    next:      Option<u64>,
    /// There are more contexts, or one comes first.
    is_other:  bool,
}

impl Members {
    fn name(&mut self, name: &str, start: u64) {
        if self.context.is_some() && self.next.is_none() {
            self.next = Some(start);
        }
        match name {
            "@context" if self.has_graph && self.context.is_none() => {
                self.context = Some(start);
            },
            "@context" => self.is_other = true,
            "@graph" => self.has_graph = true,
            _ => {},
        }
    }
}

impl Outline {
    /// Read all of the document.
    pub(super) async fn read<R: AsyncRead + Unpin>(
        mut tokens: Tokens<R>,
    ) -> Result<Self, FormatError> {
        let mut outline = Self::default();
        let mut front = None;
        let mut members = Members::default();
        let mut depth = 0_usize;
        while let Some(placed) = tokens.next().await? {
            let start = placed.start.byte_offset();
            match placed.token {
                JsonToken::StartObject | JsonToken::StartArray => {
                    if depth == 0 && placed.token == JsonToken::StartObject {
                        front = Some(start + 1);
                    }
                    depth += 1;
                },
                JsonToken::End => {
                    depth -= 1;
                    if depth == 0 && members.next.is_none() {
                        members.next = Some(start);
                    }
                },
                JsonToken::Name(name) => {
                    let is_at_top =
                        depth == 1 || (depth == 2 && front.is_none());
                    if is_at_top {
                        let name = name.value();
                        outline.has_keyword |= role::is_keyword(&name);
                        if depth == 1 {
                            members.name(&name, start);
                        }
                    }
                },
                _ => {},
            }
        }
        if let (false, Some(front), Some(start), Some(next)) = (
            members.is_other,
            front,
            members.context,
            members.next,
        ) {
            outline.late = Some(LateContext { front, start, next });
        }
        Ok(outline)
    }
}
