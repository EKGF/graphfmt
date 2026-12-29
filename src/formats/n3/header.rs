//! [`Header`] — the declarations at the top of a document.

use {
    super::{
        declaration::Declaration,
        piece::{Piece, PieceKind},
        renames::Renames,
    },
    crate::FormatError,
    rdf_n3_codec::LineGap,
    std::fmt::Write as _,
};

/// The declarations at the top of a document, with their comments.
#[derive(Debug)]
pub(super) struct Header {
    /// The comments that are about the document.
    top:          Vec<Remark>,
    /// Whether an empty line comes before the first declaration.
    is_apart:     bool,
    // bounded: the declarations by the reader, all comments by `limit`.
    declarations: Vec<Entry>,
    bytes:        usize,
    limit:        usize,
}

/// A comment on lines of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Remark {
    text:     String,
    /// Whether an empty line comes before it.
    is_apart: bool,
}

#[derive(Debug, Clone)]
struct Entry {
    declaration: Declaration,
    above:       Vec<String>,
    /// The comment at the end of its line.
    beside:      Option<String>,
}

impl Entry {
    fn says_as(&self, other: &Self) -> bool {
        self.declaration.says_as(&other.declaration) &&
            self.above == other.above &&
            self.beside == other.beside
    }
}

impl Header {
    /// A header whose comments may take `limit` bytes.
    pub(super) const fn new(limit: usize) -> Self {
        Self {
            top: Vec::new(),
            is_apart: false,
            declarations: Vec::new(),
            bytes: 0,
            limit,
        }
    }

    pub(super) const fn is_empty(&self) -> bool { self.declarations.is_empty() }

    fn text(&mut self, comment: &Piece) -> Result<String, FormatError> {
        let text = comment.comment_text().to_owned();
        self.bytes += text.len() + size_of::<Entry>();
        if self.bytes > self.limit {
            return Err(FormatError::PrefixComments { limit: self.limit });
        }
        Ok(text)
    }

    /// The comments at the top of the document.
    pub(super) fn set_top(
        &mut self,
        comments: &[Piece],
    ) -> Result<(), FormatError> {
        for comment in comments {
            let is_apart = !self.top.is_empty() && self.is_apart;
            let text = self.text(comment)?;
            self.top.push(Remark { text, is_apart });
            self.is_apart = matches!(comment.kind, PieceKind::Comment {
                is_detached: true,
                ..
            });
        }
        Ok(())
    }

    /// A declaration, with the comments above it.
    pub(super) fn declare(
        &mut self,
        declaration: Declaration,
        comments: &[Piece],
    ) -> Result<(), FormatError> {
        let mut above = Vec::with_capacity(comments.len());
        for comment in comments {
            above.push(self.text(comment)?);
        }
        let beside = None;
        self.declarations.push(Entry { declaration, above, beside });
        Ok(())
    }

    /// A comment behind the last declaration, on its line.
    pub(super) fn comment(
        &mut self,
        comment: &Piece,
    ) -> Result<(), FormatError> {
        let text = self.text(comment)?;
        if let Some(entry) = self.declarations.last_mut() {
            entry.beside = Some(text);
        }
        Ok(())
    }

    /// Give the declarations their new prefixes, and put them in order. Those
    /// of the same prefix, which only new names can cause, become one with all
    /// comments.
    pub(super) fn arrange(&mut self, renames: &Renames) {
        for entry in &mut self.declarations {
            entry.declaration.rename(renames);
        }
        self.declarations
            .sort_by(|one, other| one.declaration.order(&other.declaration));
        self.declarations.dedup_by(|next, kept| {
            let is_same = next.declaration.repeats(&kept.declaration);
            if is_same {
                kept.above.append(&mut next.above);
                match (&kept.beside, next.beside.take()) {
                    (None, beside) => kept.beside = beside,
                    (Some(_), beside) => kept.above.extend(beside),
                }
            }
            is_same
        });
        // Nobody can tell the comments above the first declaration from those
        // at the top.
        if let Some(first) = self.declarations.first_mut() {
            for text in std::mem::take(&mut first.above) {
                let is_apart = std::mem::take(&mut self.is_apart);
                self.top.push(Remark { text, is_apart });
            }
        }
    }

    /// Whether both say the same.
    pub(super) fn says_as(&self, other: &Self) -> bool {
        self.top == other.top &&
            self.declarations.len() == other.declarations.len() &&
            self.declarations
                .iter()
                .zip(&other.declarations)
                .all(|(one, other)| one.says_as(other))
    }

    /// The text, without a line break at its end.
    pub(super) fn write(&self) -> String {
        let mut text = String::new();
        for remark in &self.top {
            Self::line(&mut text, &remark.text, remark.is_apart);
        }
        let mut is_apart = self.is_apart;
        for entry in &self.declarations {
            for comment in &entry.above {
                Self::line(&mut text, comment, std::mem::take(&mut is_apart));
            }
            let line = entry.declaration.text();
            Self::line(&mut text, &line, std::mem::take(&mut is_apart));
            if let Some(comment) = &entry.beside {
                let _ = write!(text, " {comment}");
            }
        }
        text
    }

    fn line(text: &mut String, line: &str, is_apart: bool) {
        if !text.is_empty() {
            text.push_str(if is_apart { "\n\n" } else { "\n" });
        }
        text.push_str(line);
    }

    /// The gap before what follows something that is not there any more.
    pub(super) fn gap(before: Option<LineGap>, own: LineGap) -> LineGap {
        before.map_or(own, |before| own.max(before))
    }
}
