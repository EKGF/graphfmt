//! Writes N-Triples and N-Quads.

use {
    crate::{FormatError, Syntax},
    rdf_canonical_form::{Comment, LabellingStage},
    rdf_line_codec::{LineEncoder, RdfVersion},
    rdf_structural_model::{MAX_TRIPLE_TERM_DEPTH, Quad},
    rdf_turtle_codec::DocumentWriter,
    std::num::NonZeroUsize,
};

/// Makes the text of single lines, as the canonical forms of N-Triples and
/// N-Quads in RDF 1.2 have them.
pub(crate) struct LineText {
    encoder:    LineEncoder,
    has_graphs: bool,
}

impl LineText {
    pub(crate) fn new(syntax: Syntax) -> Self {
        Self {
            encoder:    LineEncoder::preserving_blank_node_labels(
                RdfVersion::V12,
                NonZeroUsize::MAX,
                MAX_TRIPLE_TERM_DEPTH.get(),
                LabellingStage::scope(),
            ),
            has_graphs: syntax.format().has_named_graphs,
        }
    }

    /// The line for a statement, without its line break.
    pub(crate) fn of(&self, quad: &Quad) -> Result<String, FormatError> {
        let mut line = Vec::new();
        if self.has_graphs {
            self.encoder.encode_nquad(quad, &mut line)?;
        } else {
            self.encoder.encode_ntriple(quad.triple(), &mut line)?;
        }
        line.pop();
        Ok(String::from_utf8(line).expect("the encoder writes UTF-8"))
    }
}

/// Writes lines and comments in the order in which they come.
#[derive(Default)]
pub(crate) struct LinesWriter {
    text:     String,
    /// The last statement, and the comment at its end. Others that come for it
    /// go above it.
    last:     Option<(String, Option<Comment>)>,
    comments: u64,
}

impl LinesWriter {
    const FULL: usize = 64 * 1024;

    pub(crate) fn statement(&mut self, line: String) {
        self.end();
        self.last = Some((line, None));
    }

    /// Write a comment on lines of its own, below what there is.
    pub(crate) fn comment(&mut self, comment: &Comment) {
        self.end();
        self.above(comment);
    }

    /// Write a comment at the end of the line of the last statement. Only one
    /// comment, and only one line, can end a line.
    pub(crate) fn comment_beside(&mut self, comment: Comment) {
        match &mut self.last {
            Some((_, beside @ None))
                if !comment.text().contains(['\n', '\r']) =>
            {
                self.comments += 1;
                *beside = Some(comment);
            },
            _ => self.above(&comment),
        }
    }

    fn above(&mut self, comment: &Comment) {
        self.comments += 1;
        self.text.push_str(&DocumentWriter::comment_lines(comment));
    }

    /// Nothing more belongs to the last statement.
    pub(crate) fn end(&mut self) {
        let Some((line, beside)) = self.last.take() else {
            return;
        };
        self.text.push_str(&line);
        if let Some(comment) = beside {
            self.text.push_str(" #");
            self.text.push_str(comment.text());
        }
        self.text.push('\n');
    }

    /// How many comments were written.
    pub(crate) const fn comments(&self) -> u64 { self.comments }

    /// Whether it is time to take the text.
    pub(crate) const fn is_full(&self) -> bool { self.text.len() >= Self::FULL }

    pub(crate) fn take(&mut self) -> String { std::mem::take(&mut self.text) }
}
