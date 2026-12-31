//! [`Remark`] — what a person should know about an input.

use {
    crate::{
        ChangeObserver,
        DirectedComments,
        EditorialNotes,
        FormatError,
        LeftOutComments,
        LiteralChange,
        Omissions,
        PrefixRename,
        SourceRemark,
        Syntax,
        formats::ontology::{Repeat, Repeats},
    },
    iri_namespace::{PrefixBinding, PrefixFinding},
    rdf_structural_model::{DocumentPosition, Literal, LiteralFacets, Subject},
    std::{
        fmt::{self, Write as _},
        io,
        num::NonZeroU64,
        path::Path,
    },
};

/// How much a remark matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Severity {
    Note,
    Warning,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Note => "note",
            Self::Warning => "warning",
        })
    }
}

/// What a person should know about an input that can be formatted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Remark {
    pub(crate) severity: Severity,
    /// The line that it is about, if it is about one.
    line:                Option<NonZeroU64>,
    text:                String,
}

impl Remark {
    const fn note(line: Option<NonZeroU64>, text: String) -> Self {
        Self { severity: Severity::Note, line, text }
    }

    const fn warning(line: Option<NonZeroU64>, text: String) -> Self {
        Self { severity: Severity::Warning, line, text }
    }

    /// The remark about a repetition: the text for a single one, or that for
    /// more of them.
    fn repeated(repeated: Repeat, texts: [&str; 2]) -> Option<Self> {
        let line = repeated.first.map(DocumentPosition::line);
        let text = match repeated.count {
            0 => return None,
            1 => texts[0].to_owned(),
            count => format!("{count} {}; this is the first", texts[1]),
        };
        Some(Self::note(line, text))
    }

    /// The remark with the `name` of the input and the line.
    pub(crate) fn about(&self, name: &Path) -> String {
        let (name, severity, text) =
            (name.display(), self.severity, &self.text);
        match self.line {
            Some(line) => format!("{name}:{line}: {severity}: {text}"),
            None => format!("{name}: {severity}: {text}"),
        }
    }
}

/// Takes the remarks about one input to a person.
pub(crate) trait Reporter: Send {
    fn report(
        &mut self,
        remark: Remark,
    ) -> impl Future<Output = io::Result<()>> + Send;

    /// The text was decoded already, and names this encoding. The command
    /// reads files, so there it does not happen.
    fn declared_encoding(&mut self, _name: &str) {}

    /// What a document in the layout of FIBO does not have.
    fn omissions(
        &mut self,
        omissions: Omissions,
    ) -> impl Future<Output = io::Result<()>> + Send {
        async move {
            let Some(first) = omissions.first() else {
                return Ok(());
            };
            let text = format!("the --fibo layout leaves out {omissions}");
            self.report(Remark::warning(Some(first.line()), text)).await
        }
    }

    /// That the document called `name` is RDF/XML, if the name says OWL/XML.
    fn misnamed(
        &mut self,
        name: &Path,
        syntax: Syntax,
    ) -> impl Future<Output = io::Result<()>> + Send {
        let is_misnamed = syntax == Syntax::RdfXml &&
            Syntax::of_graph(name) == Some(Syntax::OwlXml);
        async move {
            if !is_misnamed {
                return Ok(());
            }
            let text = "this is RDF/XML, although the name says OWL/XML; it \
                        stays RDF/XML";
            self.report(Remark::note(None, text.to_owned())).await
        }
    }

    /// What the reader found. It is a warning if statements can be missing.
    fn source(
        &mut self,
        remarks: &[SourceRemark],
    ) -> impl Future<Output = io::Result<()>> + Send {
        async move {
            for remark in remarks {
                let line = remark.position().map(DocumentPosition::line);
                if let SourceRemark::DeclaredEncoding(name) = remark {
                    self.declared_encoding(name);
                    continue;
                }
                let text = remark.to_string();
                let remark = if remark.is_warning() {
                    Remark::warning(line, text)
                } else {
                    Remark::note(line, text)
                };
                self.report(remark).await?;
            }
            Ok(())
        }
    }

    /// The comments that the new document, in `syntax`, cannot have.
    fn lost(
        &mut self,
        lost: LeftOutComments,
        syntax: Syntax,
    ) -> impl Future<Output = io::Result<()>> + Send {
        async move {
            let Some(first) = lost.first() else {
                return Ok(());
            };
            let text = format!(
                "{} {} left out, because {}",
                lost.in_words(),
                if lost.count() == 1 { "is" } else { "are" },
                syntax.comment_limits()
            );
            self.report(Remark::warning(Some(first.line()), text)).await
        }
    }

    /// The comments that can look different from what they say.
    fn directed(
        &mut self,
        directed: DirectedComments,
    ) -> impl Future<Output = io::Result<()>> + Send {
        async move {
            let Some((line, _)) = directed.first() else {
                return Ok(());
            };
            let text = directed.to_string();
            self.report(Remark::warning(Some(line), text)).await
        }
    }

    /// The comments that the OWL API generated.
    fn generated_comments(
        &mut self,
        generated: LeftOutComments,
    ) -> impl Future<Output = io::Result<()>> + Send {
        async move {
            let Some(first) = generated.first() else {
                return Ok(());
            };
            let text = match generated.count() {
                1 => {
                    "this comment is left out: the OWL API generated it"
                        .to_owned()
                },
                count => {
                    format!(
                        "{count} comments are left out: the OWL API generated \
                         them"
                    )
                },
            };
            self.report(Remark::note(Some(first.line()), text)).await
        }
    }

    /// What an ontology has more than once.
    fn repetitions(
        &mut self,
        repeats: Repeats,
    ) -> impl Future<Output = io::Result<()>> + Send {
        const PARTS: [&str; 2] = [
            "this is already in the file above, and is written once",
            "axioms, imports or annotations are already in the file above, \
             and are written once",
        ];
        const PAIRS: [&str; 2] = [
            "this axiom about two names is already in the file above, and is \
             written once",
            "axioms about two names are already in the file above, and are \
             written once",
        ];
        const OPERANDS: [&str; 2] = [
            "an operand is twice in the same set, and is written once",
            "operands are already in the same set, and are written once",
        ];
        const ANNOTATIONS: [&str; 2] = [
            "an annotation is twice on the same axiom, and is written once",
            "annotations are already on the same axiom, and are written once",
        ];
        async move {
            for (repeated, texts) in [
                (repeats.parts, PARTS),
                (repeats.pairs, PAIRS),
                (repeats.operands, OPERANDS),
                (repeats.annotations, ANNOTATIONS),
            ] {
                if let Some(remark) = Remark::repeated(repeated, texts) {
                    self.report(remark).await?;
                }
            }
            Ok(())
        }
    }

    /// The comments that became notes, and how many are `kept`.
    fn notes(
        &mut self,
        mut notes: EditorialNotes,
        kept: u64,
    ) -> impl Future<Output = Result<(), FormatError>> + Send {
        async move {
            let mut is_any = false;
            while let Some(note) = notes.next().await? {
                is_any = true;
                let subject = note.subject();
                let text = if note.is_new() {
                    format!(
                        "this comment is now a skos:editorialNote of \
                         <{subject}>"
                    )
                } else {
                    format!(
                        "this comment is left out, because <{subject}> has \
                         the same skos:editorialNote"
                    )
                };
                self.report(Remark::note(NonZeroU64::new(note.line()), text))
                    .await
                    .map_err(FormatError::Write)?;
            }
            if is_any && kept > 0 {
                let stay = if kept == 1 {
                    "comment stays a comment"
                } else {
                    "comments stay comments"
                };
                self.report(Remark::note(None, format!("{kept} {stay}")))
                    .await
                    .map_err(FormatError::Write)?;
            }
            Ok(())
        }
    }

    /// The prefixes of a document that a `.namespaces` file replaces.
    fn renames(
        &mut self,
        renames: &[PrefixRename],
    ) -> impl Future<Output = io::Result<()>> + Send {
        async move {
            for rename in renames {
                self.report(Remark::note(None, rename.to_string())).await?;
            }
            Ok(())
        }
    }

    /// The prefixes that were generated for a document.
    fn generated(
        &mut self,
        prefixes: &[PrefixBinding],
    ) -> impl Future<Output = io::Result<()>> + Send {
        async move {
            for prefix in prefixes {
                let text = format!(
                    "no prefix is declared for <{}>; it gets '{}:'",
                    prefix.namespace(),
                    prefix.label(),
                );
                self.report(Remark::warning(None, text)).await?;
            }
            Ok(())
        }
    }

    /// What may be wrong with the prefixes of a document. Returns whether two
    /// of its namespaces are almost equal.
    fn findings(
        &mut self,
        findings: &[PrefixFinding],
    ) -> impl Future<Output = io::Result<bool>> + Send {
        async move {
            let mut is_doubtful = false;
            for finding in findings {
                is_doubtful |=
                    matches!(finding, PrefixFinding::NearDuplicate { .. });
                self.report(Remark::warning(None, finding.to_string()))
                    .await?;
            }
            Ok(is_doubtful)
        }
    }
}

/// Reports the changed literals of one input.
pub(super) struct ChangeReport<'a, R>(pub(super) &'a mut R);

impl<R> ChangeReport<'_, R> {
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

impl<R: Reporter> ChangeObserver for ChangeReport<'_, R> {
    async fn literal_changed(
        &mut self,
        change: &LiteralChange,
    ) -> io::Result<()> {
        let subject = match change.subject() {
            Subject::Iri(iri) => format!("<{iri}>"),
            Subject::BlankNode(node) => format!("_:{}", node.label()),
            Subject::Extension(never) => match *never {},
        };
        let text = format!(
            "{subject} <{}>: {}: {} -> {}",
            change.property(),
            change.changes(),
            Self::literal(change.before()),
            Self::literal(change.after()),
        );
        self.0.report(Remark::note(None, text)).await
    }

    async fn source_remarked(
        &mut self,
        remark: &SourceRemark,
    ) -> io::Result<()> {
        self.0.source(std::slice::from_ref(remark)).await
    }
}
