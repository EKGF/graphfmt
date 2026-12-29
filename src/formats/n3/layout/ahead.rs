//! [`Ahead`] — the pieces that come next.

use {
    super::super::{
        piece::{Piece, PieceKind},
        split::Split,
    },
    crate::FormatError,
    std::collections::VecDeque,
    tokio::io::AsyncRead,
};

/// Looks at pieces before they are written, with their codes, which count for
/// the length of a line.
pub(super) struct Ahead<'a, R> {
    source:   Split<'a, R>,
    // bounded: `WINDOW` bytes, and three pieces.
    held:     VecDeque<Piece>,
    has_more: bool,
}

impl<'a, R: AsyncRead + Unpin + Send> Ahead<'a, R> {
    /// How many bytes a decision may depend on. What is longer is taken to go
    /// on without an end, so a statement of any size can be formatted.
    pub(super) const WINDOW: usize = 64 * 1024;

    pub(super) const fn new(source: Split<'a, R>) -> Self {
        Self { source, held: VecDeque::new(), has_more: true }
    }

    /// The piece after `index` others.
    pub(super) async fn peek(
        &mut self,
        index: usize,
    ) -> Result<Option<&Piece>, FormatError> {
        while self.held.len() <= index && self.has_more {
            match self.source.next().await? {
                Some(mut piece) => {
                    piece.write_codes();
                    self.held.push_back(piece);
                },
                None => self.has_more = false,
            }
        }
        Ok(self.held.get(index))
    }

    pub(super) async fn kind(
        &mut self,
        index: usize,
    ) -> Result<Option<PieceKind>, FormatError> {
        Ok(self.peek(index).await?.map(|piece| piece.kind))
    }

    pub(super) async fn next(&mut self) -> Result<Option<Piece>, FormatError> {
        self.peek(0).await?;
        Ok(self.held.pop_front())
    }

    /// Drop the piece after `index` others, which was looked at.
    pub(super) fn remove(&mut self, index: usize) { self.held.remove(index); }

    /// How many comments come next, and what follows them. If they are longer
    /// than the window, nothing is said of what follows.
    pub(super) async fn after_comments(
        &mut self,
    ) -> Result<(usize, Option<PieceKind>), FormatError> {
        let (mut count, mut bytes) = (0, 0);
        while bytes <= Self::WINDOW {
            let Some(piece) = self.peek(count).await? else {
                return Ok((count, None));
            };
            if !piece.is_comment() {
                return Ok((count, Some(piece.kind)));
            }
            bytes += piece.comment_text().len() + 1;
            count += 1;
        }
        Ok((count, None))
    }
}
