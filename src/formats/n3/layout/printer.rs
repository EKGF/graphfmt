//! [`Printer`] — writes a document in the layout.

use {
    super::{
        super::{
            piece::{Piece, PieceKind},
            split::Split,
            store::Store,
        },
        ahead::Ahead,
        level::Level,
        page::Page,
    },
    crate::FormatError,
    rdf_n3_codec::LineGap,
    tokio::io::AsyncRead,
};

/// Writes a document in the layout, piece by piece.
pub(in crate::formats::n3) struct Printer<'a, R> {
    pub(super) ahead:    Ahead<'a, R>,
    pub(super) page:     Page,
    /// The innermost brackets around the next piece.
    pub(super) level:    Level,
    // bounded: by the nesting limit of the reader.
    pub(super) outer:    Vec<Level>,
    /// The piece written last, apart from comments.
    pub(super) last:     Option<PieceKind>,
    /// How many comments come next that no separator overtakes.
    pub(super) comments: usize,
}

impl<'a, R: AsyncRead + Unpin + Send> Printer<'a, R> {
    pub(in crate::formats::n3) const fn new(
        source: Split<'a, R>,
        header: String,
    ) -> Self {
        Self {
            ahead:    Ahead::new(source),
            page:     Page::new(header),
            level:    Level::new(None, 0, false),
            outer:    Vec::new(),
            last:     None,
            comments: 0,
        }
    }

    /// Write everything into `target`.
    pub(in crate::formats::n3) async fn print(
        mut self,
        target: &mut Store,
    ) -> Result<(), FormatError> {
        loop {
            if self.comments == 0 && self.separate().await? {
                continue;
            }
            let Some(piece) = self.ahead.peek(0).await? else {
                break;
            };
            if piece.is_comment() {
                self.comments = self.comments.saturating_sub(1);
                if let Some(comment) = self.ahead.next().await? {
                    self.comment(&comment);
                }
            } else {
                self.token().await?;
            }
            if self.page.is_full() {
                target.push(self.page.take().as_bytes()).await?;
            }
        }
        self.page.end();
        target.push(self.page.take().as_bytes()).await?;
        Ok(())
    }

    /// A comment stays at the end of its line, or on a line of its own.
    fn comment(&mut self, comment: &Piece) {
        if comment.gap == LineGap::SameLine && self.page.is_started() {
            self.page.push(" ");
        } else {
            let is_apart =
                comment.gap == LineGap::EmptyLine && !self.level.is_empty;
            self.page.line(self.level.comments(), is_apart);
        }
        self.page.piece(comment);
        self.level.is_empty = false;
    }
}
