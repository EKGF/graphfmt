//! [`Proof`] — whether two documents say the same.

use {
    super::{
        header::Header,
        piece::{Piece, PieceKind},
        split::Split,
    },
    crate::FormatError,
    rdf_structural_model::DocumentPosition,
    tokio::io::AsyncRead,
};

/// Reads a document and its new form side by side, and compares what they say:
/// every token and every comment, in their order. Only these can differ:
///
/// - white space;
/// - a `;` with nothing behind it, and the period behind the last statement of
///   a formula, which mean nothing;
/// - whether a character of a string or an IRI is written as a code;
/// - on which side of a separator a comment stands.
pub(super) struct Proof<'a, A, B> {
    before: Reading<'a, A>,
    after:  Reading<'a, B>,
}

/// What a document says next.
#[derive(Debug)]
enum Fact {
    /// A term, keyword, bracket or comment.
    Piece(Box<Piece>),
    /// A separator that means something.
    Separator(PieceKind),
}

impl Fact {
    fn says_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Piece(one), Self::Piece(other)) => one.says_as(other),
            (Self::Separator(one), Self::Separator(other)) => one == other,
            _ => false,
        }
    }
}

/// Reads facts.
struct Reading<'a, R> {
    source:    Split<'a, R>,
    /// The separator since the last piece that is not a comment.
    separator: Option<PieceKind>,
    /// What comes after that separator.
    next:      Option<Piece>,
    position:  DocumentPosition,
}

impl<'a, R: AsyncRead + Unpin + Send> Reading<'a, R> {
    const fn new(source: Split<'a, R>) -> Self {
        Self {
            source,
            separator: None,
            next: None,
            position: DocumentPosition::START,
        }
    }

    async fn next(&mut self) -> Result<Option<Fact>, FormatError> {
        if let Some(piece) = self.next.take() {
            return Ok(Some(Fact::Piece(Box::new(piece))));
        }
        while let Some(piece) = self.source.next().await? {
            self.position = piece.position;
            match piece.kind {
                PieceKind::Comment { .. } => {
                    return Ok(Some(Fact::Piece(Box::new(piece))));
                },
                PieceKind::Dot | PieceKind::Semicolon | PieceKind::Comma => {
                    self.separator = Some(piece.kind);
                },
                PieceKind::Close(_) => {
                    self.separator = None;
                    return Ok(Some(Fact::Piece(Box::new(piece))));
                },
                _ => {
                    let Some(separator) = self.separator.take() else {
                        return Ok(Some(Fact::Piece(Box::new(piece))));
                    };
                    self.next = Some(piece);
                    return Ok(Some(Fact::Separator(separator)));
                },
            }
        }
        Ok(self.separator.take().map(Fact::Separator))
    }
}

impl<'a, A, B> Proof<'a, A, B>
where
    A: AsyncRead + Unpin + Send,
    B: AsyncRead + Unpin + Send,
{
    pub(super) const fn new(before: Split<'a, A>, after: Split<'a, B>) -> Self {
        Self {
            before: Reading::new(before),
            after:  Reading::new(after),
        }
    }

    /// Compare everything. The new form has to start with `header`.
    pub(super) async fn check(
        mut self,
        header: &Header,
    ) -> Result<(), FormatError> {
        loop {
            let before = self.before.next().await?;
            // The new form is not what the person wrote, so its place in the
            // message would be of no use.
            let after = match self.after.next().await {
                Ok(after) => after,
                Err(FormatError::Read { position: Some(_), .. }) => {
                    return Err(self.difference());
                },
                Err(error) => return Err(error),
            };
            match (before, after) {
                (None, None) => break,
                (Some(one), Some(other)) if one.says_as(&other) => {},
                _ => return Err(self.difference()),
            }
        }
        let position = self.before.position;
        let (written, _) = self.after.source.finish();
        if header.says_as(&written) {
            Ok(())
        } else {
            Err(FormatError::Changed { position: Some(position) })
        }
    }

    const fn difference(&self) -> FormatError {
        FormatError::Changed { position: Some(self.before.position) }
    }
}
