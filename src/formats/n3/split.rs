//! [`Split`] — takes the declarations out of a document.

use {
    super::{
        header::Header,
        piece::{Piece, PieceKind},
        renames::Renames,
        survey::Survey,
        tokens::Tokens,
    },
    crate::{FormatBudget, FormatError},
    rdf_n3_codec::LineGap,
    std::collections::VecDeque,
    tokio::io::AsyncRead,
};

/// Reads the pieces of a document without those that belong at its top. These
/// are the declarations, the comments directly above and beside them, and the
/// comments at the start of the document.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own about the pieces so far"
)]
pub(super) struct Split<'a, R> {
    tokens:      Tokens<'a, R>,
    /// Whether the declarations move. If not, they are pieces like others.
    moves:       bool,
    header:      Header,
    /// Learns from every piece, if there is one.
    survey:      Option<Survey>,
    // bounded: `above`, and one piece.
    ready:       VecDeque<Piece>,
    /// Comments that wait for what is below them.
    // bounded: by `limit` bytes.
    above: Vec<Piece>,
    bytes:       usize,
    limit:       usize,
    /// Whether something other than a comment was read.
    begun:       bool,
    /// Whether something came that stays where it is.
    has_body:    bool,
    /// Whether a version was declared.
    has_version: bool,
    /// Whether the last piece was a declaration.
    beside:      bool,
    /// The line breaks before what was taken out.
    gap:         Option<LineGap>,
}

impl<'a, R: AsyncRead + Unpin + Send> Split<'a, R> {
    pub(super) fn new(
        source: R,
        budget: &FormatBudget,
        renames: &'a Renames,
        keeps_comments: bool,
        moves: bool,
    ) -> Self {
        let limit = budget.comment_bytes().get();
        Self {
            tokens: Tokens::new(source, budget, renames, keeps_comments),
            moves,
            header: Header::new(limit),
            survey: None,
            ready: VecDeque::new(),
            above: Vec::new(),
            bytes: 0,
            limit,
            begun: false,
            has_body: false,
            has_version: false,
            beside: false,
            gap: None,
        }
    }

    /// Learn about the prefixes while reading.
    pub(super) fn with_survey(mut self, survey: Survey) -> Self {
        self.survey = Some(survey);
        self
    }

    pub(super) async fn next(&mut self) -> Result<Option<Piece>, FormatError> {
        loop {
            if let Some(piece) = self.ready.pop_front() {
                return Ok(Some(piece));
            }
            let Some(piece) = self.tokens.next().await? else {
                self.release();
                return Ok(self.ready.pop_front());
            };
            if let Some(survey) = &mut self.survey {
                survey.observe(&piece)?;
                if self.moves && !survey.can_move() {
                    // The caller starts again; only the survey goes on.
                    self.moves = false;
                    self.header = Header::new(self.limit);
                    self.above.clear();
                }
            }
            if !self.moves {
                return Ok(Some(piece));
            }
            self.sort(piece)?;
        }
    }

    /// The header, once everything is read, and what the survey found.
    pub(super) fn finish(self) -> (Header, Option<Survey>) {
        (self.header, self.survey)
    }

    fn sort(&mut self, mut piece: Piece) -> Result<(), FormatError> {
        let beside = std::mem::replace(&mut self.beside, false);
        match piece.kind {
            PieceKind::Comment { is_between: true, .. }
                if beside && piece.gap == LineGap::SameLine =>
            {
                self.header.comment(&piece)?;
            },
            PieceKind::Comment { is_between: true, is_detached }
                if piece.depth == 0 && piece.gap != LineGap::SameLine =>
            {
                self.bytes += piece.text.len() + size_of::<Piece>();
                if self.bytes > self.limit {
                    return Err(FormatError::PrefixComments {
                        limit: self.limit,
                    });
                }
                self.above.push(piece);
                if is_detached && self.begun {
                    self.release();
                }
            },
            PieceKind::Declaration if self.takes(&piece) => {
                let above = std::mem::take(&mut self.above);
                self.bytes = 0;
                let gap = above.first().map_or(piece.gap, |it| it.gap);
                self.gap = Some(Header::gap(self.gap, gap));
                let above = if std::mem::replace(&mut self.begun, true) {
                    above
                } else {
                    self.header.set_top(&above)?;
                    Vec::new()
                };
                if let Some(declaration) = piece.declaration.take() {
                    self.header.declare(*declaration, &above)?;
                }
                self.beside = true;
            },
            _ => {
                if !std::mem::replace(&mut self.begun, true) {
                    self.take_top()?;
                }
                self.has_body = true;
                self.release();
                self.push(piece);
            },
        }
        Ok(())
    }

    /// Whether a declaration goes to the top. A version is about what follows
    /// it, up to the next one, so it only moves if it is the first one and no
    /// statement comes before it.
    fn takes(&mut self, piece: &Piece) -> bool {
        let is_version =
            piece.declaration.as_ref().is_some_and(|it| it.is_version());
        !is_version ||
            (!std::mem::replace(&mut self.has_version, true) &&
                !self.has_body)
    }

    /// Without a declaration at the start, the comments up to the first empty
    /// line are about the document.
    fn take_top(&mut self) -> Result<(), FormatError> {
        let end = self.above.iter().position(|comment| {
            matches!(comment.kind, PieceKind::Comment {
                is_detached: true,
                ..
            })
        });
        if let Some(end) = end {
            let rest = self.above.split_off(end + 1);
            let top = std::mem::replace(&mut self.above, rest);
            self.header.set_top(&top)?;
        }
        Ok(())
    }

    /// The comments that wait belong to the body.
    fn release(&mut self) {
        self.bytes = 0;
        for comment in std::mem::take(&mut self.above) {
            self.push(comment);
        }
    }

    fn push(&mut self, mut piece: Piece) {
        let before = self.gap.take();
        piece.gap = Header::gap(before, piece.gap);
        self.ready.push_back(piece);
    }
}
