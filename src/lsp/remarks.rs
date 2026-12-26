//! [`Remarks`] — what the command prints on standard error.

use {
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
}

impl Remarks {
    /// The remarks that one run can add to the log. The FIBO layout has one
    /// for each literal that it changes.
    const MAX: usize = 100;

    pub(super) const fn about(name: PathBuf) -> Self {
        Self { name, lines: Vec::new(), left_out: 0 }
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
