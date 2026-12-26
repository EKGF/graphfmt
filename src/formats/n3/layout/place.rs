//! Where a token goes: on this line, or on the next one.

use {
    super::{
        super::piece::{Piece, PieceKind},
        level::{Level, Stage, Style},
        measure::Unit,
        page::Page,
        printer::Printer,
    },
    crate::FormatError,
    rdf_n3_codec::{Bracket, Keyword, LineGap, TokenRole},
    tokio::io::AsyncRead,
};

impl<R: AsyncRead + Unpin + Send> Printer<'_, R> {
    /// Write the next piece, which is not a comment and not a separator.
    pub(super) async fn token(&mut self) -> Result<(), FormatError> {
        let Some(piece) = self.ahead.peek(0).await? else {
            return Ok(());
        };
        let (kind, role, gap) = (piece.kind, piece.role, piece.gap);
        if let PieceKind::Close(_) = kind {
            self.close();
        } else if self.last.is_some_and(|last| kind.joins(last)) {
            self.page.join(self.level.hanging());
        } else {
            self.place(kind, role, gap == LineGap::EmptyLine).await?;
        }
        let inner = match kind {
            PieceKind::Open(bracket) => Some(self.open(bracket, role).await?),
            _ => None,
        };
        if let Some(piece) = self.ahead.next().await? {
            self.write(&piece);
        }
        if let Some(inner) = inner {
            self.outer.push(std::mem::replace(&mut self.level, inner));
        }
        Ok(())
    }

    fn write(&mut self, piece: &Piece) {
        self.page.piece(piece);
        self.last = Some(piece.kind);
        self.level.is_empty = false;
    }

    /// Go to where the closing bracket stands.
    fn close(&mut self) {
        let Some(outer) = self.outer.pop() else {
            return;
        };
        let inner = std::mem::replace(&mut self.level, outer);
        if inner.is_empty {
            return;
        }
        if inner.is_flat {
            self.page.push(" ");
        } else {
            let indent = inner.indent.saturating_sub(Page::INDENT);
            self.page.line(indent, false);
        }
    }

    /// What is inside the bracket that comes next.
    async fn open(
        &mut self,
        bracket: Bracket,
        role: TokenRole,
    ) -> Result<Level, FormatError> {
        let level = self.level;
        let is_part = self.last == Some(PieceKind::Joint);
        let is_side = bracket == Bracket::Formula &&
            !is_part &&
            matches!(role, TokenRole::Subject | TokenRole::Object) &&
            level.breaks_formulas;
        let is_empty = matches!(
            self.ahead.kind(1).await?,
            Some(PieceKind::Close(_))
        );
        let is_flat = is_empty ||
            level.is_flat ||
            (level.style == Style::Flat && !level.is_member_list()) ||
            // As in Turtle, one triple is never broken into lines.
            (Level::is_triple_in(bracket) &&
                !self.ahead.has_comment_inside().await?) ||
            (!is_side &&
                self.ahead
                    .measure(Unit::Term, self.page.room())
                    .await?
                    .fits);
        if !is_flat && self.level.stage == Stage::Subject {
            self.level.is_subject_open = true;
        }
        let indent = self.page.indent() + Page::INDENT;
        Ok(Level::new(Some(bracket), indent, is_flat))
    }

    /// Go to where a term or keyword stands that does not join the last one.
    async fn place(
        &mut self,
        kind: PieceKind,
        role: TokenRole,
        is_apart: bool,
    ) -> Result<(), FormatError> {
        let is_apart = is_apart && !self.level.is_empty;
        if self.level.is_member_list() {
            if self.level.is_flat {
                self.page.push(" ");
            } else {
                self.page.line(self.level.indent, false);
            }
            return Ok(());
        }
        match (self.level.stage, role) {
            (Stage::Start, TokenRole::Verb) => self.verb(kind, false),
            (Stage::Start, _) if self.level.has_statements() => {
                self.statement(kind, role, is_apart).await?;
            },
            (Stage::Start, _) if self.level.is_triple() => {
                if self.level.is_flat {
                    self.page.push(" ");
                } else {
                    self.page.line(self.level.indent, false);
                }
                self.level.stage = Stage::Subject;
            },
            // The name of a triple, and what is said about it.
            (_, TokenRole::Reifier) => self.page.space(self.level.hanging()),
            // `id` and the IRI after it.
            (Stage::Start | Stage::Subject, TokenRole::Subject) => {
                self.page.space(self.level.hanging());
            },
            (stage, TokenRole::Verb) if stage != Stage::Verb => {
                self.verb(kind, is_apart);
            },
            (_, TokenRole::Verb) => {
                self.page.space(self.level.hanging());
                self.see_verb(kind);
            },
            _ => self.value().await?,
        }
        Ok(())
    }

    /// The first token of a statement.
    async fn statement(
        &mut self,
        kind: PieceKind,
        role: TokenRole,
        is_apart: bool,
    ) -> Result<(), FormatError> {
        if self.level.is_flat {
            self.page.push(" ");
        } else {
            self.page.line(self.level.indent, is_apart);
        }
        if kind == PieceKind::Declaration {
            return Ok(());
        }
        self.level.is_directive = role == TokenRole::Declaration;
        self.level.stage = if self.level.is_directive {
            Stage::Verb
        } else {
            Stage::Subject
        };
        if self.level.is_flat {
            return Ok(());
        }
        let room = self.page.room();
        let measure = self.ahead.measure(Unit::Statement, room).await?;
        self.level.style = if measure.fits {
            Style::Flat
        } else if measure.is_many ||
            (measure.is_wide && !self.level.is_directive)
        {
            Style::Broken
        } else {
            Style::Run
        };
        self.level.breaks_formulas =
            !measure.fits && kind == PieceKind::Open(Bracket::Formula);
        Ok(())
    }

    /// The first token of a verb.
    fn verb(&mut self, kind: PieceKind, is_apart: bool) {
        let level = self.level;
        let goes_on = match level.style {
            Style::Flat => true,
            _ if level.is_triple() => true,
            _ if !level.has_statements() => false,
            _ if level.stage == Stage::Semicolon => false,
            Style::Run => true,
            Style::Broken => {
                level.is_subject_open || kind == PieceKind::Keyword(Keyword::A)
            },
        };
        if goes_on {
            self.page.space(level.hanging());
        } else {
            self.page.line(level.properties(), is_apart);
            self.level.is_apart = true;
        }
        self.level.verbs += 1;
        self.level.stage = Stage::Verb;
        self.level.is_list = false;
        self.see_verb(kind);
    }

    /// Both sides of a rule look the same.
    fn see_verb(&mut self, kind: PieceKind) {
        self.level.breaks_formulas |= self.level.style != Style::Flat &&
            matches!(
                kind,
                PieceKind::Keyword(Keyword::Implies | Keyword::ImpliedBy)
            );
    }

    /// The first token of a value.
    async fn value(&mut self) -> Result<(), FormatError> {
        let is_first = self.level.stage != Stage::Comma;
        if is_first && self.level.style != Style::Flat {
            let room = self.page.room().saturating_sub(1);
            let measure = self.ahead.measure(Unit::Values, room).await?;
            self.level.is_list = !measure.fits && measure.is_many;
            self.level.had_list |= self.level.is_list;
        }
        if self.level.is_list {
            self.page.line(self.level.values(), false);
        } else {
            self.page.space(self.level.hanging());
        }
        self.level.stage = Stage::Object;
        Ok(())
    }
}
