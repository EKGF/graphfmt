//! What the tool prints.

use {
    super::remark::{Remark, Reporter},
    std::{io, path::Path},
    tokio::io::{AsyncWriteExt, Stderr, Stdout},
};

/// Standard output and standard error.
pub(crate) struct Console {
    pub(super) output: Stdout,
    errors:            Stderr,
}

impl Console {
    pub(super) fn new() -> Self {
        Self {
            output: tokio::io::stdout(),
            errors: tokio::io::stderr(),
        }
    }

    pub(super) async fn print(&mut self, line: &str) -> io::Result<()> {
        self.output.write_all(line.as_bytes()).await?;
        self.output.flush().await
    }

    pub(crate) async fn warn(&mut self, line: &str) -> io::Result<()> {
        self.errors.write_all(line.as_bytes()).await?;
        self.errors.flush().await
    }

    /// Reports about the input called `name`.
    pub(super) const fn about<'a>(
        &'a mut self,
        name: &'a Path,
    ) -> ConsoleReporter<'a> {
        ConsoleReporter { console: self, name }
    }
}

/// Prints remarks about one input on standard error.
pub(super) struct ConsoleReporter<'a> {
    console: &'a mut Console,
    name:    &'a Path,
}

impl Reporter for ConsoleReporter<'_> {
    async fn report(&mut self, remark: Remark) -> io::Result<()> {
        let line = format!("{}\n", remark.about(self.name));
        self.console.warn(&line).await
    }
}
