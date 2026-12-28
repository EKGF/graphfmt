//! [`Remarks`] — what the command prints on standard error.

use {
    super::failure::Failure,
    crate::tool::{Remark, Reporter, Severity},
    async_lsp::lsp_types::MessageType,
    std::{io, path::PathBuf},
};

/// Collects the remarks about one document for the log of the editor.
pub(super) struct Remarks {
    name:     PathBuf,
    // bounded: by `MAX`.
    lines:    Vec<(MessageType, String)>,
    left_out: usize,
    /// The encoding that the document names, if that is not UTF-8.
    encoding: Option<Box<str>>,
}

impl Remarks {
    /// The remarks that one run can add to the log. The FIBO layout has one
    /// for each literal that it changes.
    const MAX: usize = 100;

    pub(super) const fn about(name: PathBuf) -> Self {
        Self {
            name,
            lines: Vec::new(),
            left_out: 0,
            encoding: None,
        }
    }

    /// The same for a document whose new text takes the place of the old one.
    ///
    /// That names UTF-8, but the server cannot know in which encoding the
    /// editor saves the file. An editor that keeps the old one would write a
    /// file that breaks every character outside ASCII. So such a document is
    /// refused.
    pub(super) fn into_lines_to_save(
        mut self,
    ) -> Result<Vec<(MessageType, String)>, Failure> {
        match self.encoding.take() {
            Some(name) => Err(Failure::Encoding(name)),
            None => Ok(self.into_lines()),
        }
    }

    pub(super) fn into_lines(mut self) -> Vec<(MessageType, String)> {
        if self.left_out > 0 {
            let name = self.name.display();
            let line = format!("{name}: note: and {} more", self.left_out);
            self.lines.push((MessageType::INFO, line));
        }
        self.lines
    }
}

impl Reporter for Remarks {
    fn declared_encoding(&mut self, name: &str) {
        self.encoding = Some(name.into());
    }

    fn report(
        &mut self,
        remark: Remark,
    ) -> impl Future<Output = io::Result<()>> + Send {
        if self.lines.len() == Self::MAX {
            self.left_out += 1;
            return std::future::ready(Ok(()));
        }
        let kind = match remark.severity {
            Severity::Note => MessageType::INFO,
            Severity::Warning => MessageType::WARNING,
        };
        self.lines.push((kind, remark.about(&self.name)));
        std::future::ready(Ok(()))
    }
}
