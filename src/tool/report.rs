//! What the tool prints.

use {
    crate::{
        ChangeObserver,
        EditorialNotes,
        FormatError,
        LeftOutComments,
        LiteralChange,
        Omissions,
        PrefixRename,
    },
    iri_namespace::{PrefixBinding, PrefixFinding, PrefixResolution},
    rdf_structural_model::{Literal, LiteralFacets, Subject},
    std::{fmt::Write as _, io, path::Path},
    tokio::io::{AsyncWriteExt, Stderr, Stdout},
};

/// Standard output and standard error.
pub(super) struct Console {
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

    pub(super) async fn warn(&mut self, line: &str) -> io::Result<()> {
        self.errors.write_all(line.as_bytes()).await?;
        self.errors.flush().await
    }

    /// Report what a document in the layout of FIBO does not have.
    pub(super) async fn omissions(
        &mut self,
        name: &Path,
        omissions: Omissions,
    ) -> io::Result<()> {
        let Some(first) = omissions.first() else {
            return Ok(());
        };
        let line = format!(
            "{}:{}: warning: the --fibo layout leaves out {omissions}\n",
            name.display(),
            first.line(),
        );
        self.warn(&line).await
    }

    /// Report the comments that XML cannot have.
    pub(super) async fn lost(
        &mut self,
        name: &Path,
        lost: LeftOutComments,
    ) -> io::Result<()> {
        let Some(first) = lost.first() else {
            return Ok(());
        };
        let (name, line) = (name.display(), first.line());
        let comments = match lost.count() {
            1 => "this comment is".to_owned(),
            count => format!("{count} comments are"),
        };
        let line = format!(
            "{name}:{line}: warning: {comments} left out, because XML allows \
             no `--` and no control characters in a comment\n"
        );
        self.warn(&line).await
    }

    /// Report the comments that the OWL API generated.
    pub(super) async fn generated_comments(
        &mut self,
        name: &Path,
        generated: LeftOutComments,
    ) -> io::Result<()> {
        let Some(first) = generated.first() else {
            return Ok(());
        };
        let (name, line) = (name.display(), first.line());
        let comments = match generated.count() {
            1 => {
                "this comment is left out: the OWL API generated it".to_owned()
            },
            count => {
                format!(
                    "{count} comments are left out: the OWL API generated them"
                )
            },
        };
        self.warn(&format!("{name}:{line}: note: {comments}\n"))
            .await
    }

    /// Report the comments that became notes, and how many are `kept`.
    pub(super) async fn notes(
        &mut self,
        name: &Path,
        mut notes: EditorialNotes,
        kept: u64,
    ) -> Result<(), FormatError> {
        let name = name.display();
        let mut is_any = false;
        while let Some(note) = notes.next().await? {
            is_any = true;
            let (line, subject) = (note.line(), note.subject());
            let text = if note.is_new() {
                format!(
                    "this comment is now a skos:editorialNote of <{subject}>"
                )
            } else {
                format!(
                    "this comment is left out, because <{subject}> has the \
                     same skos:editorialNote"
                )
            };
            self.warn(&format!("{name}:{line}: note: {text}\n"))
                .await
                .map_err(FormatError::Write)?;
        }
        if is_any && kept > 0 {
            let stay = if kept == 1 {
                "comment stays a comment"
            } else {
                "comments stay comments"
            };
            self.warn(&format!("{name}: note: {kept} {stay}\n"))
                .await
                .map_err(FormatError::Write)?;
        }
        Ok(())
    }

    /// Report the prefixes of a document that a `.namespaces` file replaces.
    pub(super) async fn renames(
        &mut self,
        name: &Path,
        renames: &[PrefixRename],
    ) -> io::Result<()> {
        for rename in renames {
            let line = format!("{}: note: {rename}\n", name.display());
            self.warn(&line).await?;
        }
        Ok(())
    }

    /// Report the prefixes that were generated for a document.
    pub(super) async fn generated(
        &mut self,
        name: &Path,
        prefixes: &[PrefixBinding],
    ) -> io::Result<()> {
        for prefix in prefixes {
            let line = format!(
                "{}: warning: no prefix is declared for <{}>; it gets '{}:'\n",
                name.display(),
                prefix.namespace(),
                prefix.label(),
            );
            self.warn(&line).await?;
        }
        Ok(())
    }

    /// Report what may be wrong with the prefixes of a document. Returns
    /// whether two of its namespaces are almost equal.
    pub(super) async fn findings(
        &mut self,
        name: &Path,
        prefixes: &PrefixResolution,
    ) -> io::Result<bool> {
        let mut is_doubtful = false;
        for finding in prefixes.findings() {
            is_doubtful |=
                matches!(finding, PrefixFinding::NearDuplicate { .. });
            let line = format!("{}: warning: {finding}\n", name.display());
            self.warn(&line).await?;
        }
        Ok(is_doubtful)
    }

    pub(super) const fn changes<'a>(
        &'a mut self,
        name: &'a Path,
    ) -> ChangeReport<'a> {
        ChangeReport { console: self, name }
    }
}

/// Reports the changed literals of one input on standard error.
pub(super) struct ChangeReport<'a> {
    console: &'a mut Console,
    name:    &'a Path,
}

impl ChangeReport<'_> {
    /// The number of characters of a literal that are shown.
    const SHOWN: usize = 60;

    fn literal(literal: &Literal<String>) -> String {
        let text = literal.lexical();
        let mut shown = match text.char_indices().nth(Self::SHOWN) {
            Some((end, _)) => format!("{:?}...", &text[..end]),
            None => format!("{text:?}"),
        };
        if let LiteralFacets::Language(tag) = literal.metadata().facets() {
            let _ = write!(shown, "@{}", tag.as_str());
        }
        shown
    }
}

impl ChangeObserver for ChangeReport<'_> {
    async fn literal_changed(
        &mut self,
        change: &LiteralChange,
    ) -> io::Result<()> {
        let subject = match change.subject() {
            Subject::Iri(iri) => format!("<{iri}>"),
            Subject::BlankNode(node) => format!("_:{}", node.label()),
            Subject::Extension(never) => match *never {},
        };
        let line = format!(
            "{}: note: {subject} <{}>: {}: {} -> {}\n",
            self.name.display(),
            change.property(),
            change.changes(),
            Self::literal(change.before()),
            Self::literal(change.after()),
        );
        self.console.warn(&line).await
    }
}
