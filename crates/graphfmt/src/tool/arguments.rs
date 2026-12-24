//! [`Arguments`] — the command line.

use {
    clap::Parser,
    std::{ffi::OsStr, path::PathBuf},
};

/// Rewrites RDF and OWL files in one canonical layout.
///
/// Files are replaced in place, each one only after it was formatted
/// completely. Without files, or with `-`, the tool reads standard input and
/// writes to standard output.
#[derive(Debug, Clone, Parser)]
#[command(name = "graphfmt", version, max_term_width = 80)]
pub struct Arguments {
    /// Write the RDF/XML layout that rdf-toolkit 2.0 writes for FIBO
    #[arg(long)]
    pub fibo:  bool,
    /// Write nothing; list the files that would change and exit with code 1
    /// if there are any
    #[arg(long)]
    pub check: bool,
    /// The RDF/XML files to format, or `-` for standard input
    #[arg(value_name = "FILE")]
    pub files: Vec<PathBuf>,
}

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Input {
    /// Standard input to standard output.
    Standard,
    /// Files, in this order.
    Files(Vec<PathBuf>),
}

/// A command line that asks for something the tool does not do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(super) enum UsageError {
    #[error(
        "the default canonical form is not available yet; pass --fibo for the \
         layout that rdf-toolkit 2.0 writes for FIBO"
    )]
    FormNotAvailable,
    #[error("`-` stands for standard input and cannot be used with files")]
    StandardInputWithFiles,
}

impl Arguments {
    pub(super) fn input(&self) -> Result<Input, UsageError> {
        if !self.fibo {
            return Err(UsageError::FormNotAvailable);
        }
        let is_dash = |file: &PathBuf| file.as_os_str() == OsStr::new("-");
        match self.files.as_slice() {
            [] => Ok(Input::Standard),
            [only] if is_dash(only) => Ok(Input::Standard),
            files if files.iter().any(is_dash) => {
                Err(UsageError::StandardInputWithFiles)
            },
            files => Ok(Input::Files(files.to_vec())),
        }
    }
}
