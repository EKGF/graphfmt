//! [`Page`] — the lines that are written.

use super::super::piece::Piece;

/// The text so far, and where it is on its line.
pub(super) struct Page {
    /// What was not taken yet.
    text:       String,
    column:     usize,
    /// How far the line is indented.
    indent:     usize,
    /// Whether nothing was written yet, not even a header.
    is_new:     bool,
    /// Whether an empty line has to come next, after the header.
    is_apart:   bool,
    /// Whether the line ends with a comment, so nothing can follow on it.
    is_comment: bool,
}

impl Page {
    /// The spaces for one level.
    pub(super) const INDENT: usize = 4;
    /// The longest line, unless one value is longer.
    pub(super) const WIDTH: usize = 120;

    /// A page that goes on after `header`, which can be empty.
    pub(super) const fn new(header: String) -> Self {
        let is_new = header.is_empty();
        Self {
            text: header,
            column: 0,
            indent: 0,
            is_new,
            is_apart: !is_new,
            is_comment: false,
        }
    }

    /// What is left of the line.
    pub(super) const fn room(&self) -> usize {
        Self::WIDTH.saturating_sub(self.column)
    }

    pub(super) const fn indent(&self) -> usize { self.indent }

    /// Whether something stands on this line, so that a comment can follow.
    pub(super) const fn is_started(&self) -> bool {
        self.column > 0 && !self.is_comment
    }

    /// Start a new line, after an empty one if `is_apart`.
    pub(super) fn line(&mut self, indent: usize, is_apart: bool) {
        let is_apart = std::mem::take(&mut self.is_apart) || is_apart;
        if !std::mem::take(&mut self.is_new) {
            self.text.push_str(if is_apart { "\n\n" } else { "\n" });
        }
        self.text.extend(std::iter::repeat_n(' ', indent));
        self.column = indent;
        self.indent = indent;
        self.is_comment = false;
    }

    /// Go on on this line, or on a new one behind a comment.
    pub(super) fn space(&mut self, indent: usize) {
        if self.is_comment {
            self.line(indent, false);
        } else {
            self.push(" ");
        }
    }

    /// Go on without white space, or on a new line behind a comment.
    pub(super) fn join(&mut self, indent: usize) {
        if self.is_comment {
            self.line(indent, false);
        }
    }

    /// Write text without a line break.
    pub(super) fn push(&mut self, text: &str) {
        self.text.push_str(text);
        self.column += text.chars().count();
    }

    pub(super) fn piece(&mut self, piece: &Piece) {
        if piece.is_comment() {
            self.push(piece.comment_text());
            self.is_comment = true;
            return;
        }
        self.push(&piece.text);
        if let Some(end) = piece.text.rfind(['\n', '\r']) {
            self.column = piece.text[end + 1..].chars().count();
        }
    }

    /// Whether there is enough to pass on.
    pub(super) const fn is_full(&self) -> bool { self.text.len() >= 64 * 1024 }

    pub(super) fn take(&mut self) -> String { std::mem::take(&mut self.text) }

    /// The end of the last line.
    pub(super) fn end(&mut self) {
        if !self.is_new {
            self.text.push('\n');
        }
    }
}
