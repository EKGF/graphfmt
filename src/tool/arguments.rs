//! [`Arguments`] — the command line.

use {
    super::{
        failure::{BaseAdvice, Failure},
        job::Layout,
    },
    crate::{
        CanonicalOptions,
        Comments,
        DocumentBase,
        PrefixPrecedence,
        RelativeIris,
        Syntax,
        opening::Opening,
    },
    async_fs_io::AsyncFile,
    clap::{Args, Parser, Subcommand},
    std::{
        ffi::OsStr,
        path::{Path, PathBuf},
    },
};

/// A formatter and converter for graph files.
///
/// Rewrites Turtle, TriG, N-Triples, N-Quads and RDF/XML in one canonical
/// layout, and ontologies in OWL functional syntax, OWL/XML, OWL Manchester
/// syntax and OWL/JSON too. Notation3 files keep their order, and JSON-LD files
/// their shape. Files are replaced in place, each one only after it was
/// formatted completely. Without files, or with `-`, the tool reads standard
/// input and writes to standard output.
///
/// With `--output`, the input stays as it is and the result goes to a file of
/// its own: Turtle, TriG, N-Triples, N-Quads, RDF/XML or JSON-LD, also from a
/// web page with RDFa.
#[derive(Debug, Clone, Parser)]
#[command(
    name = "graphfmt",
    version,
    max_term_width = 80,
    args_conflicts_with_subcommands = true,
    disable_help_subcommand = true
)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a flag of its own on the command line"
)]
pub struct Arguments {
    /// What to do instead of formatting
    #[command(subcommand)]
    pub command:           Option<Command>,
    /// Write the RDF/XML layout that rdf-toolkit 2.0 writes for FIBO
    #[arg(long)]
    pub fibo:              bool,
    /// The syntax of the input. Without this option, the file name tells:
    /// `.ttl` is Turtle, `.trig` is TriG, `.nt` is N-Triples, `.nq` is
    /// N-Quads, `.n3` is Notation3, `.jsonld` and `.json` are JSON-LD,
    /// `.ofn` is OWL functional syntax, `.owx` is OWL/XML, `.omn` is OWL
    /// Manchester syntax, `.owj` and `.owjl` are OWL/JSON, `.rdf` and `.xml`
    /// are RDF/XML, and `.html`, `.htm` and `.xhtml` are web pages with RDFa.
    /// An `.owl` file is RDF/XML, OWL/XML, OWL functional syntax, OWL
    /// Manchester syntax or Turtle, by how it starts
    #[arg(long, value_name = "SYNTAX", conflicts_with = "fibo")]
    pub syntax:            Option<Syntax>,
    /// Write the result to this file, or with `-` to standard output, and
    /// leave the input as it is. The extension tells the syntax: use this to
    /// convert a file
    #[arg(long, short, value_name = "FILE", conflicts_with = "fibo")]
    pub output:            Option<PathBuf>,
    /// The syntax of the output, if its name does not tell
    #[arg(long, value_name = "SYNTAX", conflicts_with = "fibo")]
    pub to:                Option<Syntax>,
    /// The address of the file that is read, such as
    /// `https://example.com/file`. Relative IRIs become full ones with it. A
    /// base in the file wins. Not for Notation3 and JSON-LD, which keep
    /// relative IRIs, nor for N-Triples, N-Quads, OWL functional syntax, OWL
    /// Manchester syntax and OWL/JSON, which have none
    #[arg(long, value_name = "IRI", conflicts_with = "fibo")]
    pub base:              Option<DocumentBase>,
    /// Keep every comment as a comment. Without this option a remark above a
    /// named subject becomes a `skos:editorialNote` of that subject,
    /// and what the OWL API generated is left out
    #[arg(long, conflicts_with_all = ["fibo", "remove_comments"])]
    pub keep_comments:     bool,
    /// Leave out the comments, and also the processing instructions of XML.
    /// Without this option a file with processing instructions is refused
    #[arg(long, conflicts_with = "fibo")]
    pub remove_comments:   bool,
    /// Use the prefixes of the `.namespaces` files also where a file declares
    /// others. Each change is reported
    #[arg(long, conflicts_with = "fibo")]
    pub override_prefixes: bool,
    /// What the relative IRIs in OWL/XML mean, where Protégé and the W3C do
    /// not agree. Without this option, a file that Protégé, ROBOT or another
    /// program with the OWL API wrote is read as they do, and any other file
    /// with such an IRI is refused. For all other formats it changes nothing
    #[arg(long, value_name = "READING", conflicts_with = "fibo")]
    pub relative_iris:     Option<RelativeIris>,
    /// Write nothing; list the files that would change and exit with code 1
    /// if there are any
    #[arg(long)]
    pub check:             bool,
    /// The files to format, or `-` for standard input
    #[arg(value_name = "FILE")]
    pub files:             Vec<PathBuf>,
}

/// What the tool can do beside formatting.
#[derive(Debug, Clone, Subcommand)]
pub enum Command {
    /// Create or update a `.namespaces` file
    ///
    /// Reads the `.ttl`, `.trig`, `.nt`, `.nq`, `.rdf` and `.owl` files in a
    /// folder and the folders in it, and adds a line for each namespace that
    /// they use and that no `.namespaces` file has yet. All other lines stay as
    /// they are. A prefix that the files do not agree on is reported and not
    /// added.
    Namespaces(NamespacesArguments),
    /// Format documents in an editor, as a language server
    ///
    /// Speaks the Language Server Protocol on standard input and output. An
    /// editor starts this command; see <https://ekgf.org/graphfmt/editors/>.
    #[cfg(feature = "lsp")]
    Lsp,
}

/// The command line of `graphfmt namespaces`.
#[derive(Debug, Clone, Args)]
pub struct NamespacesArguments {
    /// The folder with the `.namespaces` file
    #[arg(value_name = "FOLDER", default_value = ".")]
    pub folder:        PathBuf,
    /// Remove the lines for namespaces that no file uses
    #[arg(long)]
    pub prune:         bool,
    /// Write nothing; exit with code 1 if the `.namespaces` file would change
    #[arg(long)]
    pub check:         bool,
    /// What the relative IRIs in OWL/XML mean, as for `graphfmt`
    #[arg(long, value_name = "READING")]
    pub relative_iris: Option<RelativeIris>,
}

/// What the command line asks for.
#[derive(Debug, Clone)]
pub(super) enum Work {
    /// Update a `.namespaces` file.
    Namespaces(NamespacesArguments),
    /// Be a language server.
    #[cfg(feature = "lsp")]
    Serve,
    /// Standard input to standard output.
    Standard,
    /// Files, in this order.
    Files(Vec<PathBuf>),
    /// One input to an output of its own.
    Convert(Conversion),
}

/// One input, and where to write the result.
#[derive(Debug, Clone)]
pub(super) struct Conversion {
    /// The input, unless it is standard input.
    pub(super) input:  Option<PathBuf>,
    /// The output, unless it is standard output.
    pub(super) output: Option<PathBuf>,
}

/// A command line that asks for something the tool does not do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(super) enum UsageError {
    #[error("standard input has no file name; tell its syntax with --syntax")]
    StandardInputWithoutSyntax,
    #[error("`-` stands for standard input and cannot be used with files")]
    StandardInputWithFiles,
    #[error("--output is for one input")]
    OutputForFiles,
    #[error("--to needs --output for a file; `--output -` is standard output")]
    SyntaxWithoutOutput,
    #[error("--base is the address of one file; name one input")]
    BaseForFiles,
    #[error("--check compares with a file; name it with --output")]
    CheckWithoutFile,
}

impl Arguments {
    pub(super) fn work(&self) -> Result<Work, UsageError> {
        match &self.command {
            Some(Command::Namespaces(arguments)) => {
                return Ok(Work::Namespaces(arguments.clone()));
            },
            #[cfg(feature = "lsp")]
            Some(Command::Lsp) => return Ok(Work::Serve),
            None => {},
        }
        if self.base.is_some() && self.files.len() > 1 {
            return Err(UsageError::BaseForFiles);
        }
        let is_dash = |file: &PathBuf| file.as_os_str() == OsStr::new("-");
        let standard = || {
            if self.fibo || self.syntax.is_some() {
                Ok(Work::Standard)
            } else {
                Err(UsageError::StandardInputWithoutSyntax)
            }
        };
        if self.output.is_some() || self.to.is_some() {
            return self.conversion(is_dash).map(Work::Convert);
        }
        match self.files.as_slice() {
            [] => standard(),
            [only] if is_dash(only) => standard(),
            files if files.iter().any(is_dash) => {
                Err(UsageError::StandardInputWithFiles)
            },
            files => Ok(Work::Files(files.to_vec())),
        }
    }

    fn conversion(
        &self,
        is_dash: impl Fn(&PathBuf) -> bool,
    ) -> Result<Conversion, UsageError> {
        let input = match self.files.as_slice() {
            [] => None,
            [only] => Some(only.clone()).filter(|file| !is_dash(file)),
            _ => return Err(UsageError::OutputForFiles),
        };
        if input.is_none() && self.syntax.is_none() {
            return Err(UsageError::StandardInputWithoutSyntax);
        }
        if input.is_some() && self.output.is_none() {
            return Err(UsageError::SyntaxWithoutOutput);
        }
        let output = self.output.clone().filter(|file| !is_dash(file));
        if output.is_none() && self.check {
            return Err(UsageError::CheckWithoutFile);
        }
        Ok(Conversion { input, output })
    }

    /// The syntax that the file `path` has by its content, if its `name` does
    /// not tell and the command line does not say.
    pub(super) async fn content(
        &self,
        name: &Path,
        path: &Path,
    ) -> Result<Option<Syntax>, Failure> {
        if self.fibo || self.syntax.is_some() || !Opening::counts_for(name) {
            return Ok(None);
        }
        let mut source = AsyncFile::open(path).await?;
        let start = Opening::read(&mut source).await?;
        match Syntax::of_content(name, &start) {
            Ok(syntax) => Ok(Some(syntax)),
            Err(error) => {
                let (error, advice) = (error.into(), BaseAdvice::None);
                // It is about the start of the file, in every syntax.
                let source = (&mut source, Syntax::RdfXml);
                Err(Failure::locate(error, source, advice).await?)
            },
        }
    }

    /// What to write for the input called `name`, to the file `output` if it
    /// has one of its own. `content` is what [`Self::content`] found.
    pub(super) fn layout(
        &self,
        name: &Path,
        content: Option<Syntax>,
        output: Option<&Path>,
    ) -> Result<Layout, Failure> {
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
        let from = self
            .syntax
            .or(content)
            .or_else(|| Syntax::of_path(name))
            .ok_or(Failure::UnknownSyntax)?;
        let options = CanonicalOptions {
            comments,
            precedence: if self.override_prefixes {
                PrefixPrecedence::ProjectFirst
            } else {
                PrefixPrecedence::DocumentFirst
            },
            base: self.base.clone(),
            relative_iris: self.relative_iris,
            // Only the name says that it is JSON-LD.
            needs_keyword: self.syntax.is_none() &&
                from == Syntax::JsonLd &&
                Syntax::of_graph(name).is_none(),
        };
        let to = match (self.to, output) {
            (Some(to), _) => to,
            (None, Some(output)) => {
                Syntax::of_path(output).ok_or(Failure::UnknownOutput)?
            },
            (None, None) => from,
        };
        if !to.format().is_writable {
            return Err(Failure::ReadOnly(to));
        }
        Layout::usual((from, to), options).map_err(|error| {
            let advice = BaseAdvice::None;
            Failure::Format { error, place: None, advice }
        })
    }
}
