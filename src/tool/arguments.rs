//! [`Arguments`] — the command line.

use {
    super::{failure::Failure, job::Layout},
    crate::{Comments, Syntax},
    clap::Parser,
    std::{
        ffi::OsStr,
        path::{Path, PathBuf},
    },
};

/// Rewrites graph files in one canonical layout.
///
/// Files are replaced in place, each one only after it was formatted
/// completely. Without files, or with `-`, the tool reads standard input and
/// writes to standard output.
#[derive(Debug, Clone, Parser)]
#[command(name = "graphfmt", version, max_term_width = 80)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a flag of its own on the command line"
)]
pub struct Arguments {
    /// Write the RDF/XML layout that rdf-toolkit 2.0 writes for FIBO
    #[arg(long)]
    pub fibo:            bool,
    /// The syntax of the input. Without this option, the file name tells:
    /// `.ttl` is Turtle, and `.rdf`, `.owl` and `.xml` are RDF/XML
    #[arg(long, value_name = "SYNTAX", conflicts_with = "fibo")]
    pub syntax:          Option<Syntax>,
    /// Keep every comment as a comment. Without this option a remark above a
    /// named subject becomes a `skos:editorialNote` of that subject
    #[arg(long, conflicts_with_all = ["fibo", "remove_comments"])]
    pub keep_comments:   bool,
    /// Leave out the comments, and also the processing instructions of XML.
    /// Without this option a file with processing instructions is refused
    #[arg(long, conflicts_with = "fibo")]
    pub remove_comments: bool,
    /// Write nothing; list the files that would change and exit with code 1
    /// if there are any
    #[arg(long)]
    pub check:           bool,
    /// The files to format, or `-` for standard input
    #[arg(value_name = "FILE")]
    pub files:           Vec<PathBuf>,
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
    #[error("standard input has no file name; tell its syntax with --syntax")]
    StandardInputWithoutSyntax,
    #[error("`-` stands for standard input and cannot be used with files")]
    StandardInputWithFiles,
}

impl Arguments {
    pub(super) fn input(&self) -> Result<Input, UsageError> {
        let is_dash = |file: &PathBuf| file.as_os_str() == OsStr::new("-");
        let standard = || {
            if self.fibo || self.syntax.is_some() {
                Ok(Input::Standard)
            } else {
                Err(UsageError::StandardInputWithoutSyntax)
            }
        };
        match self.files.as_slice() {
            [] => standard(),
            [only] if is_dash(only) => standard(),
            files if files.iter().any(is_dash) => {
                Err(UsageError::StandardInputWithFiles)
            },
            files => Ok(Input::Files(files.to_vec())),
        }
    }

    /// What to write for the input called `name`.
    pub(super) fn layout(&self, name: &Path) -> Result<Layout, Failure> {
        if self.fibo {
            return Ok(Layout::Fibo);
        }
        let comments = if self.remove_comments {
            Comments::Remove
        } else if self.keep_comments {
            Comments::Keep
        } else {
            Comments::ToNotes
        };
        match self.syntax.or_else(|| Syntax::of_path(name)) {
            Some(syntax) => Ok(Layout::Canonical { syntax, comments }),
            None => Err(Failure::UnknownSyntax),
        }
    }
}
