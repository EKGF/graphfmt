//! [`Frame`] — an object or an array whose end was not read yet.

use {
    super::{
        aliases::Aliases,
        members::Members,
        record::Span,
        role::{MemberKey, Role},
    },
    rdf_jsonld_codec::JsonText,
    rdf_structural_model::DocumentPosition,
};

/// The name of a member whose value was not read yet.
pub(super) struct Name {
    pub(super) written:  JsonText,
    pub(super) value:    String,
    /// Where it is in the log.
    pub(super) start:    u64,
    pub(super) position: DocumentPosition,
}

/// An object or an array whose end was not read yet.
pub(super) struct Frame {
    pub(super) role:         Role,
    /// Where it is in the log.
    pub(super) start:        u64,
    pub(super) position:     DocumentPosition,
    pub(super) content:      Content,
    /// Whether the log has it in one piece, with nothing else in between.
    pub(super) is_in_place:  bool,
    /// The memory that its members take.
    pub(super) member_bytes: usize,
}

pub(super) enum Content {
    /// The items stay in their order.
    Array {
        /// The parts of it in the log, up to `next`.
        // bounded: two for each item that is not in place. Those are longer
        // than what the log has in memory, or were sorted on disk.
        parts: Vec<Span>,
        next:  u64,
    },
    /// The nodes of a graph, which are put in order.
    Graph(Members),
    Object {
        members: Members,
        name:    Option<Name>,
        iri:     NodeIri,
    },
}

/// What a node of the graph says about its IRI.
#[derive(Debug, Default)]
pub(super) struct NodeIri {
    /// The value of `@id`.
    keyword:     Option<String>,
    /// The value of another name for it.
    alias:       Option<String>,
    has_context: bool,
}

impl NodeIri {
    /// Look at a member of the node, with its value if that is a string.
    pub(super) fn see(
        &mut self,
        name: &str,
        value: Option<&str>,
        aliases: &Aliases,
    ) {
        if name == "@context" {
            self.has_context = true;
        } else if name == "@id" {
            self.keyword = value.map(str::to_owned);
        } else if aliases.is_id(name) {
            self.alias = value.map(str::to_owned);
        }
    }

    /// The place of the node in its graph. A context of its own could give
    /// the other name another meaning.
    fn key(self) -> MemberKey {
        let alias = self.alias.filter(|_| !self.has_context);
        let iri = self.keyword.or(alias);
        MemberKey::node(iri.filter(|it| !it.starts_with("_:")))
    }
}

impl Frame {
    /// What the memory for a member is taken to need beside its name.
    const MEMBER_BYTES: usize = 128;

    pub(super) fn new(
        role: Role,
        is_object: bool,
        start: u64,
        position: DocumentPosition,
    ) -> Self {
        let members = Members::Listed(Vec::new());
        let content = if is_object {
            Content::Object {
                members,
                name: None,
                iri: NodeIri {
                    keyword:     None,
                    alias:       None,
                    has_context: false,
                },
            }
        } else if matches!(role, Role::Graph) {
            Content::Graph(members)
        } else {
            Content::Array { parts: Vec::new(), next: start + 1 }
        };
        Self {
            role,
            start,
            position,
            content,
            is_in_place: true,
            member_bytes: 0,
        }
    }

    /// What an object or an array is that comes now.
    pub(super) fn child(&self, is_object: bool, aliases: &Aliases) -> Role {
        let is_context = match &self.content {
            Content::Object { name: Some(name), .. } => {
                if self.role == Role::Document &&
                    !is_object &&
                    aliases.is_graph(&name.value)
                {
                    return Role::Graph;
                }
                // In a context, `@context` is part of a term.
                name.value == "@context"
            },
            Content::Array { .. } => self.role == Role::Context,
            Content::Graph(_) if is_object => return Role::Node,
            Content::Object { .. } | Content::Graph(_) => false,
        };
        if is_context {
            Role::Context
        } else {
            Role::Other
        }
    }

    /// Count a member or a node with this key.
    pub(super) const fn count(&mut self, key: &MemberKey) -> usize {
        let bytes = key.name.len() + Self::MEMBER_BYTES;
        self.member_bytes += bytes;
        bytes
    }

    pub(super) const fn members(&mut self) -> Option<&mut Members> {
        match &mut self.content {
            Content::Object { members, .. } | Content::Graph(members) => {
                Some(members)
            },
            Content::Array { .. } => None,
        }
    }
}

impl Content {
    /// The place in a graph, if this is one of its nodes.
    pub(super) fn node_key(&mut self) -> MemberKey {
        match self {
            Self::Object { iri, .. } => std::mem::take(iri).key(),
            _ => MemberKey::node(None),
        }
    }
}
