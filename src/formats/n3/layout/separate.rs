//! What stands between statements, properties and values.

use {
    super::{super::piece::PieceKind, level::Stage, printer::Printer},
    crate::FormatError,
    rdf_n3_codec::Bracket,
    tokio::io::AsyncRead,
};

impl<R: AsyncRead + Unpin + Send> Printer<'_, R> {
    /// Write the separator that comes next, before comments that stand between
    /// it and the last term. Returns whether to look again; else
    /// [`Self::comments`] is set.
    pub(super) async fn separate(&mut self) -> Result<bool, FormatError> {
        if !self.level.is_open() {
            return Ok(false);
        }
        let (count, next) = self.ahead.after_comments().await?;
        self.comments = count;
        match next {
            Some(PieceKind::Semicolon) => {
                self.ahead.remove(count);
                if self.is_needed(count).await? {
                    self.mark(";");
                    self.level.stage = Stage::Semicolon;
                }
            },
            Some(PieceKind::Comma) => {
                self.ahead.remove(count);
                self.mark(",");
                self.level.stage = Stage::Comma;
            },
            Some(PieceKind::Dot) => {
                if self.level.is_flat {
                    self.level.finish();
                } else if !self.end_statement(count) {
                    return Ok(false);
                }
                self.ahead.remove(count);
            },
            Some(PieceKind::Close(Bracket::Formula)) => {
                if self.level.is_flat {
                    self.level.finish();
                } else if !self.end_statement(count) {
                    return Ok(false);
                }
            },
            _ => return Ok(false),
        }
        self.comments = 0;
        Ok(true)
    }

    /// Whether a `;`, which was before the piece at `index`, separates two
    /// properties, or has a comment behind it that says something about it.
    async fn is_needed(&mut self, index: usize) -> Result<bool, FormatError> {
        let next = self.ahead.kind(index).await?;
        let is_loose = matches!(
            next,
            None | Some(
                PieceKind::Semicolon | PieceKind::Dot | PieceKind::Close(_)
            )
        );
        Ok(!is_loose && self.level.stage != Stage::Semicolon)
    }

    fn mark(&mut self, separator: &str) {
        self.page.space(self.level.hanging());
        self.page.push(separator);
    }

    /// End a statement on several lines, before `count` comments. Returns
    /// whether it is done: a period on a line of its own comes behind the
    /// comments.
    fn end_statement(&mut self, count: usize) -> bool {
        if self.level.ends_alone() {
            if self.level.stage != Stage::Semicolon {
                self.mark(";");
                self.level.stage = Stage::Semicolon;
            }
            if count > 0 {
                return false;
            }
            self.page.line(self.level.indent, false);
            self.page.push(".");
        } else {
            self.mark(".");
        }
        self.level.finish();
        true
    }
}
