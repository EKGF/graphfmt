//! [`Piece`] — a token that can wait.

use {
    super::declaration::Declaration,
    rdf_n3_codec::{Bracket, Keyword, LineGap, Token, TokenKind, TokenRole},
    rdf_structural_model::DocumentPosition,
    std::sync::Arc,
};

/// A token that can wait for others, or a whole declaration.
#[derive(Debug, Clone)]
pub(super) struct Piece {
    pub(super) kind:        PieceKind,
    /// What is written for it.
    pub(super) text:        String,
    /// What the prefix of a name stands for.
    pub(super) namespace:   Option<Arc<str>>,
    pub(super) declaration: Option<Box<Declaration>>,
    pub(super) role:        TokenRole,
    /// How many brackets are open around it.
    pub(super) depth:       usize,
    /// The line breaks before it.
    pub(super) gap:         LineGap,
    pub(super) position:    DocumentPosition,
}

/// What a piece is, as far as the layout depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PieceKind {
    Comment {
        /// Whether it stands between two statements.
        is_between:  bool,
        /// Whether an empty line follows.
        is_detached: bool,
    },
    Open(Bracket),
    Close(Bracket),
    Dot,
    Semicolon,
    Comma,
    /// `!`, `^` or `^^`.
    Joint,
    /// A language tag, which follows its string.
    Tag,
    Keyword(Keyword),
    /// A name with a prefix, whose label has this many bytes.
    Name(usize),
    /// A name without a colon.
    BareName,
    /// A whole declaration of a prefix or a base, with its period.
    Declaration,
    /// Any other term.
    Term,
}

impl PieceKind {
    pub(super) const fn of(token: &Token<'_>) -> Self {
        match token.kind() {
            TokenKind::Comment { is_detached, .. } => {
                Self::Comment {
                    is_between: matches!(
                        token.statement(),
                        rdf_n3_codec::StatementPart::Between
                    ),
                    is_detached,
                }
            },
            TokenKind::Open(bracket) => Self::Open(bracket),
            TokenKind::Close(bracket) => Self::Close(bracket),
            TokenKind::Dot => Self::Dot,
            TokenKind::Semicolon => Self::Semicolon,
            TokenKind::Comma => Self::Comma,
            TokenKind::Forward |
            TokenKind::Backward |
            TokenKind::DatatypeMark => Self::Joint,
            TokenKind::LanguageTag { .. } => Self::Tag,
            TokenKind::Keyword(keyword) => Self::Keyword(keyword),
            TokenKind::PrefixedName { prefix, .. } => Self::Name(prefix.len()),
            TokenKind::BareName { .. } => Self::BareName,
            _ => Self::Term,
        }
    }

    pub(super) const fn is_comment(self) -> bool {
        matches!(self, Self::Comment { .. })
    }

    /// Whether this belongs directly behind `before`, without white space.
    pub(super) const fn joins(self, before: Self) -> bool {
        matches!(self, Self::Joint | Self::Tag) ||
            matches!(before, Self::Joint) ||
            matches!((before, self), (Self::Open(_), Self::Close(_)))
    }
}

impl Piece {
    pub(super) const fn is_comment(&self) -> bool { self.kind.is_comment() }

    /// The number of characters, or `None` if it has a line break.
    pub(super) fn width(&self) -> Option<usize> {
        let has_break = self.text.contains(['\n', '\r']);
        (!has_break).then(|| self.text.chars().count())
    }

    /// The text of a comment, without white space at its end.
    pub(super) fn comment_text(&self) -> &str { self.text.trim_end() }

    /// Whether both say the same. White space does not count.
    pub(super) fn says_as(&self, other: &Self) -> bool {
        let is_same_text = if self.is_comment() {
            other.is_comment() && self.comment_text() == other.comment_text()
        } else {
            self.kind == other.kind && self.text == other.text
        };
        is_same_text &&
            self.namespace == other.namespace &&
            self.declaration == other.declaration &&
            self.depth == other.depth
    }
}
