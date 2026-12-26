//! [`Tokens`] — from the tokens of the codec to pieces.

use {
    super::{
        declaration::{Declaration, Topic},
        meaning::Meaning,
        piece::{Piece, PieceKind},
        renames::Renames,
    },
    crate::{FormatBudget, FormatError},
    iri_namespace::PrefixLabel,
    rdf_n3_codec::{
        Keyword,
        LineGap,
        N3TokenReader,
        Namespace,
        ReadError,
        Token,
        TokenKind,
        TokenRole,
    },
    std::{
        collections::{BTreeMap, VecDeque},
        sync::Arc,
    },
    tokio::io::AsyncRead,
};

/// Reads pieces. Prefixes have their new names, and a declaration is one
/// piece, in the form with `@`. A comment inside a declaration follows it.
pub(super) struct Tokens<'a, R> {
    reader:         N3TokenReader<R>,
    renames:        &'a Renames,
    keeps_comments: bool,
    /// The most bytes of comments that wait in `ready`.
    limit:          usize,
    // bounded: the comments of one declaration, by `limit`.
    ready:          VecDeque<Piece>,
    // bounded: one for each prefix that the reader has.
    meanings:       BTreeMap<String, Meaning>,
    /// The line breaks before comments that were left out.
    gap:            Option<LineGap>,
}

impl<'a, R: AsyncRead + Unpin + Send> Tokens<'a, R> {
    pub(super) fn new(
        source: R,
        budget: &FormatBudget,
        renames: &'a Renames,
        keeps_comments: bool,
    ) -> Self {
        Self {
            reader: budget.n3_reader(source),
            renames,
            keeps_comments,
            limit: budget.comment_bytes().get(),
            ready: VecDeque::new(),
            meanings: BTreeMap::new(),
            gap: None,
        }
    }

    pub(super) async fn next(&mut self) -> Result<Option<Piece>, FormatError> {
        if let Some(piece) = self.ready.pop_front() {
            return Ok(Some(piece));
        }
        let Some(mut piece) = self.read().await? else {
            return Ok(None);
        };
        if let PieceKind::Keyword(
            Keyword::Prefix |
            Keyword::SparqlPrefix |
            Keyword::Base |
            Keyword::SparqlBase |
            Keyword::Version |
            Keyword::SparqlVersion,
        ) = piece.kind
        {
            piece = self.declaration(piece).await?;
        }
        Ok(Some(piece))
    }

    /// The rest of the declaration that `first` starts.
    async fn declaration(
        &mut self,
        first: Piece,
    ) -> Result<Piece, FormatError> {
        let PieceKind::Keyword(keyword) = first.kind else {
            return Ok(first);
        };
        let has_period = matches!(
            keyword,
            Keyword::Prefix | Keyword::Base | Keyword::Version
        );
        let mut label = String::new();
        let mut meaning = None;
        let mut value = String::new();
        let mut bytes = 0;
        while let Some(piece) = self.read().await? {
            match piece.kind {
                PieceKind::Comment { is_detached, .. } => {
                    bytes += piece.text.len() + size_of::<Piece>();
                    if bytes > self.limit {
                        return Err(FormatError::PrefixComments {
                            limit: self.limit,
                        });
                    }
                    let gap = if self.ready.is_empty() {
                        piece.gap
                    } else {
                        LineGap::NextLine
                    };
                    let kind =
                        PieceKind::Comment { is_between: true, is_detached };
                    self.ready.push_back(Piece { kind, gap, ..piece });
                },
                PieceKind::Dot => break,
                _ if piece.text.starts_with(['<', '"', '\'']) => {
                    value = piece.text;
                    if !has_period {
                        break;
                    }
                },
                _ => {
                    label = piece.text;
                    label.pop();
                    meaning = piece.meaning;
                },
            }
        }
        let topic = match keyword {
            Keyword::Version | Keyword::SparqlVersion => Topic::Version,
            Keyword::Base | Keyword::SparqlBase => {
                let base = self.reader.prefixes().base();
                meaning = base
                    .map(|base| Meaning::Absolute(Arc::from(base.as_str())));
                Topic::Base
            },
            _ => {
                let label = PrefixLabel::try_new(label)
                    .expect("the reader accepted this prefix");
                Topic::Prefix(label)
            },
        };
        let mut declaration = Declaration::new(topic, value, meaning);
        declaration.rename(self.renames);
        Ok(Piece {
            kind: PieceKind::Declaration,
            text: declaration.text(),
            declaration: Some(Box::new(declaration)),
            role: TokenRole::Declaration,
            ..first
        })
    }

    /// The next token.
    async fn read(&mut self) -> Result<Option<Piece>, FormatError> {
        loop {
            let mut piece = match self.reader.lend_token().await {
                Ok(Some(token)) => {
                    Self::piece(&token, &mut self.meanings, self.renames)
                },
                Ok(None) => return Ok(None),
                Err(error) => {
                    let position = match error {
                        ReadError::Io(_) => None,
                        _ => self.reader.error_position(),
                    };
                    return Err(FormatError::Read {
                        error: error.into(),
                        position,
                    });
                },
            };
            if let Some(gap) = self.gap.take() {
                piece.gap = piece.gap.max(gap);
            }
            if self.keeps_comments || !piece.is_comment() {
                return Ok(Some(piece));
            }
            self.gap = Some(piece.gap);
        }
    }

    fn piece(
        token: &Token<'_>,
        meanings: &mut BTreeMap<String, Meaning>,
        renames: &Renames,
    ) -> Piece {
        let known = match token.kind() {
            TokenKind::PrefixedName { prefix, .. } |
            TokenKind::PrefixLabel { prefix } => Some(prefix),
            TokenKind::BareName => Some(""),
            _ => None,
        };
        let meaning = known
            .zip(token.namespace())
            .map(|(prefix, it)| Self::shared(meanings, prefix, it));
        let new_name = match (token.kind(), &meaning) {
            (TokenKind::PrefixedName { local, .. }, Some(meaning)) => {
                renames.get(meaning).map(|label| (label, local))
            },
            _ => None,
        };
        let (kind, text) = match new_name {
            Some((label, local)) => {
                (
                    PieceKind::Name(label.as_str().len()),
                    format!("{label}:{local}"),
                )
            },
            None => (PieceKind::of(token), token.text().to_owned()),
        };
        Piece {
            kind,
            text,
            meaning,
            declaration: None,
            role: token.role(),
            depth: token.depth(),
            gap: token.gap(),
            position: token.position(),
        }
    }

    /// What `prefix` stands for, which most names share with others.
    fn shared(
        meanings: &mut BTreeMap<String, Meaning>,
        prefix: &str,
        namespace: Namespace<'_>,
    ) -> Meaning {
        if let Some(known) = meanings.get(prefix) &&
            known.is(namespace)
        {
            return known.clone();
        }
        let meaning = Meaning::of(namespace);
        meanings.insert(prefix.to_owned(), meaning.clone());
        meaning
    }
}
