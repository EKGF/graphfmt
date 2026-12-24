//! What the tool prints.

use {
    crate::{ChangeObserver, LiteralChange},
    iri_namespace::{PrefixFinding, PrefixOrigin, PrefixResolution},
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

    /// Tell what is worth knowing about the prefixes of a document. Returns
    /// whether two of its namespaces are almost equal.
    pub(super) async fn prefixes(
        &mut self,
        name: &Path,
        prefixes: &PrefixResolution,
    ) -> io::Result<bool> {
        let name = name.display();
        for prefix in prefixes.prefixes() {
            if prefix.origin() == PrefixOrigin::Generated {
                let (label, namespace) = (
                    prefix.binding().label(),
                    prefix.binding().namespace(),
                );
                let line = format!(
                    "{name}: warning: no prefix is declared for \
                     <{namespace}>; it gets '{label}:'\n"
                );
                self.warn(&line).await?;
            }
        }
        let mut is_doubtful = false;
        for finding in prefixes.findings() {
            is_doubtful |=
                matches!(finding, PrefixFinding::NearDuplicate { .. });
            self.warn(&format!("{name}: warning: {finding}\n")).await?;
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
