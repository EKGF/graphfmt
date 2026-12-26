//! [`Measure`] — whether something fits on a line.

use {
    super::{
        super::piece::{Piece, PieceKind},
        ahead::Ahead,
        level::Level,
    },
    crate::FormatError,
    rdf_n3_codec::TokenRole,
    tokio::io::AsyncRead,
};

/// What to measure, from the next piece on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    /// A statement.
    Statement,
    /// The values of one property, or of a directive.
    Values,
    /// One term with its path.
    Term,
}

/// What was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Measure {
    /// Whether it fits on the line, with what ends it.
    pub(super) fits:    bool,
    /// Whether a statement has several properties, or a property several
    /// values. This is only known if it does not fit.
    pub(super) is_many: bool,
    /// Whether the first line of the statement is too long, up to the first
    /// place where brackets or values go on on another line.
    pub(super) is_wide: bool,
}

/// How long the first line of a statement is.
#[derive(Debug)]
struct FirstLine {
    width:   usize,
    /// The width up to the end of the verb.
    verb:    usize,
    /// Whether the last piece opened brackets that can be broken into lines.
    is_open: bool,
    /// Whether the line ended.
    is_done: bool,
    /// Whether a property has several values, which get lines of their own.
    is_list: bool,
}

impl FirstLine {
    const fn new() -> Self {
        Self {
            width:   0,
            verb:    0,
            is_open: false,
            is_done: false,
            is_list: false,
        }
    }

    /// Add `piece`, with which everything so far has `width` columns.
    fn add(&mut self, piece: &Piece, width: usize, is_own: bool) {
        self.is_list |= is_own && piece.kind == PieceKind::Comma;
        // Brackets with nothing in them are never broken.
        self.is_done |= std::mem::take(&mut self.is_open) &&
            !matches!(piece.kind, PieceKind::Close(_));
        if self.is_done {
            return;
        }
        self.width = width;
        if is_own && piece.role == TokenRole::Verb {
            self.verb = width;
        }
        match piece.kind {
            PieceKind::Open(bracket) => {
                self.is_open = !Level::is_triple_in(bracket);
            },
            // Text with line breaks.
            _ => self.is_done = piece.width().is_none(),
        }
    }

    const fn is_wide(&self, room: usize) -> bool {
        let end = if self.is_done { 0 } else { Ruler::END };
        if self.is_list {
            self.verb > room
        } else {
            self.width + end > room
        }
    }
}

/// The state while measuring.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own about the pieces so far"
)]
struct Ruler {
    unit:      Unit,
    /// How deep the unit is.
    depth:     usize,
    room:      usize,
    width:     usize,
    fits:      bool,
    is_many:   bool,
    last:      Option<PieceKind>,
    comment:   bool,
    dot:       bool,
    semicolon: bool,
    first:     FirstLine,
}

impl Ruler {
    /// The columns of the ` .`, ` ;` or ` ,` that ends a unit.
    const END: usize = 2;

    const fn new(unit: Unit, depth: usize, room: usize) -> Self {
        Self {
            unit,
            depth,
            room,
            width: 0,
            fits: true,
            is_many: false,
            last: None,
            comment: false,
            dot: false,
            semicolon: false,
            first: FirstLine::new(),
        }
    }

    /// Whether the unit ends before `piece`.
    fn ends(&self, piece: &Piece) -> bool {
        let Some(last) = self.last else {
            return false;
        };
        let is_close = matches!(piece.kind, PieceKind::Close(_));
        if piece.depth != self.depth {
            return piece.depth < self.depth;
        }
        match self.unit {
            Unit::Statement => piece.kind == PieceKind::Dot,
            Unit::Values => {
                matches!(piece.kind, PieceKind::Dot | PieceKind::Semicolon)
            },
            Unit::Term => {
                !is_close && !piece.is_comment() && !piece.kind.joins(last)
            },
        }
    }

    /// Whether nothing more has to be known.
    fn is_done(&self) -> bool {
        !self.fits && (self.is_many || self.unit == Unit::Term)
    }

    fn add(&mut self, piece: &Piece) {
        if piece.is_comment() {
            self.comment = true;
            self.first.is_done |= self.last.is_some();
            return;
        }
        let is_own = piece.depth == self.depth;
        match piece.kind {
            PieceKind::Semicolon => {
                self.semicolon = true;
                return;
            },
            PieceKind::Dot => {
                (self.dot, self.semicolon) = (true, false);
                return;
            },
            PieceKind::Close(_) => {},
            PieceKind::Comma if is_own && self.unit == Unit::Values => {
                self.is_many = true;
            },
            // Several statements or properties never share a line.
            _ if self.dot || self.semicolon => {
                self.fits = false;
                self.is_many |=
                    self.semicolon && is_own && self.unit == Unit::Statement;
            },
            _ => {},
        }
        // A directive is a statement whose period is never left out.
        self.fits &= is_own || piece.role != TokenRole::Declaration;
        (self.dot, self.semicolon) = (false, false);
        self.fits &= !std::mem::take(&mut self.comment);
        if let Some(last) = self.last &&
            !piece.kind.joins(last)
        {
            self.width += 1;
        }
        self.last = Some(piece.kind);
        match piece.width() {
            Some(width) => self.width += width,
            None => self.fits = false,
        }
        self.fits &= self.width + Self::END <= self.room;
        self.first.add(piece, self.width, is_own);
    }

    const fn result(&self) -> Measure {
        Measure {
            fits:    self.fits,
            is_many: self.is_many,
            is_wide: self.first.is_wide(self.room),
        }
    }
}

impl<R: AsyncRead + Unpin + Send> Ahead<'_, R> {
    /// Whether a comment stands in the brackets that come next, or they are
    /// longer than the window.
    pub(super) async fn has_comment_inside(
        &mut self,
    ) -> Result<bool, FormatError> {
        let depth = self.peek(0).await?.map_or(0, |piece| piece.depth);
        let (mut index, mut bytes) = (1, 0);
        while let Some(piece) = self.peek(index).await? {
            if piece.depth <= depth {
                return Ok(false);
            }
            bytes += piece.text.len() + 1;
            if piece.is_comment() || bytes > Self::WINDOW {
                return Ok(true);
            }
            index += 1;
        }
        Ok(false)
    }

    /// Measure the `unit` that starts with the next piece, for a line with
    /// `room` columns left.
    pub(super) async fn measure(
        &mut self,
        unit: Unit,
        room: usize,
    ) -> Result<Measure, FormatError> {
        let depth = self.peek(0).await?.map_or(0, |piece| piece.depth);
        let mut ruler = Ruler::new(unit, depth, room);
        let (mut index, mut bytes) = (0, 0);
        while let Some(piece) = self.peek(index).await? {
            if ruler.ends(piece) {
                break;
            }
            // A separator can be written or not, so it does not count.
            bytes += match piece.kind {
                PieceKind::Dot | PieceKind::Semicolon => 0,
                _ => piece.comment_text().len() + 1,
            };
            ruler.add(piece);
            if ruler.is_done() {
                break;
            }
            if bytes > Self::WINDOW {
                ruler.fits = false;
                break;
            }
            index += 1;
        }
        Ok(ruler.result())
    }
}
