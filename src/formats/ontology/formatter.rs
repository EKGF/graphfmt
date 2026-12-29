//! [`OntologyFormatter`] — formats an ontology in any syntax of OWL 2.

use {
    super::{
        declarations::Declarations,
        digest::Digest,
        entry::Item,
        intake::Intake,
        printer::{Printed, Printer},
        syntax::{GeneratedComments, OntologyReader, OntologySyntax},
    },
    crate::{
        Comments,
        DirectedComments,
        DocumentBase,
        DocumentSink,
        FormatBudget,
        FormatError,
        LeftOutComments,
        NamespacesSurvey,
        PrefixPrecedence,
        ProjectPrefixes,
        SourceRemark,
        formats::store::Store,
        prefixes::{ChosenPrefixes, PrefixCollector},
        tool::Reporter,
    },
    iri_namespace::{PrefixBinding, PrefixOrigin},
    iri_rfc3987::Iri,
    owl_canonical_form::{
        OntologyPart,
        OrderedOntology,
        OrderingLimits,
        OrderingStage,
        PartComments,
    },
    owl_structural_model::Comment,
    sort_governor::SorterHandle,
    std::{
        marker::PhantomData,
        path::{Path, PathBuf},
    },
    tokio::io::{AsyncRead, AsyncWriteExt},
};

/// What a caller can choose about the syntaxes of OWL 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OntologyOptions {
    /// The address of the document, for its relative IRIs.
    pub(crate) base:       Option<DocumentBase>,
    pub(crate) comments:   Comments,
    pub(crate) precedence: PrefixPrecedence,
}

/// Formats an ontology in the syntax `S`.
pub(crate) struct OntologyFormatter<S> {
    sorter:  SorterHandle,
    scratch: PathBuf,
    budget:  FormatBudget,
    limits:  OrderingLimits,
    syntax:  PhantomData<S>,
}

/// Sees the names in the parts of an ontology.
struct Names {
    prefixes: PrefixCollector,
    limits:   OrderingLimits,
    ontology: Option<Iri<String>>,
}

/// A document whose axioms are in their new order.
struct Arranged {
    declarations: Declarations,
    chosen:       ChosenPrefixes,
    ontology:     OrderedOntology,
    above_end:    PartComments,
    below:        Vec<Comment>,
    /// The axioms, imports and annotations in the source.
    parts:        u64,
    /// The comments in the source.
    comments:     u64,
    generated:    LeftOutComments,
    directed:     DirectedComments,
    remark:       Option<SourceRemark>,
}

impl Names {
    async fn observe(
        &mut self,
        part: &OntologyPart,
    ) -> Result<(), FormatError> {
        if let OntologyPart::Header(id) = part {
            self.ontology = id.ontology_iri().cloned();
        }
        let Self { prefixes, limits, ontology } = self;
        prefixes
            .observe_part(part, *limits, ontology.as_ref())
            .await
    }
}

impl<S: OntologySyntax> OntologyFormatter<S> {
    /// The text that may wait before it is stored.
    const TEXT_BYTES: usize = 64 * 1024;

    /// A formatter that keeps long documents in the folder `scratch`.
    pub(crate) fn new(
        sorter: SorterHandle,
        scratch: PathBuf,
        budget: FormatBudget,
    ) -> Self {
        let limits = OrderingLimits::default();
        Self {
            sorter,
            scratch,
            budget,
            limits,
            syntax: PhantomData,
        }
    }

    /// Write the document in `source` to `sink`. Nothing is written before it
    /// is certain that the new document says the same. Returns whether two of
    /// its namespaces are almost equal.
    pub(crate) async fn format(
        &self,
        source: impl AsyncRead + Unpin + Send,
        project: &ProjectPrefixes,
        options: OntologyOptions,
        reporter: &mut impl Reporter,
        sink: &mut impl DocumentSink,
    ) -> Result<bool, FormatError> {
        let comments = options.comments;
        let mut arranged = self.arrange(source, project, options).await?;
        let (mut result, printed) = self.print(&mut arranged).await?;
        let repetitions = arranged.ontology.repetitions();
        if printed.parts + repetitions.parts.count() != arranged.parts {
            return Err(FormatError::Changed { position: None });
        }
        let generated = arranged.generated;
        if comments != Comments::Remove {
            let written = printed.digest.comments() + generated.count();
            let read = arranged.comments;
            if read != written {
                return Err(FormatError::LostComments { read, written });
            }
        }
        if self.sum_up(&mut result).await? != printed.digest.finish() {
            return Err(FormatError::Changed { position: None });
        }
        reporter
            .source(arranged.remark.as_slice())
            .await
            .map_err(FormatError::Write)?;
        reporter
            .directed(arranged.directed)
            .await
            .map_err(FormatError::Write)?;
        reporter
            .generated_comments(generated)
            .await
            .map_err(FormatError::Write)?;
        reporter
            .repetitions(repetitions)
            .await
            .map_err(FormatError::Write)?;
        let is_doubtful = Self::report(&arranged.chosen, reporter).await?;
        result.send(sink).await?;
        Ok(is_doubtful)
    }

    async fn report(
        chosen: &ChosenPrefixes,
        reporter: &mut impl Reporter,
    ) -> Result<bool, FormatError> {
        let ChosenPrefixes { resolution, renames } = chosen;
        reporter
            .renames(renames)
            .await
            .map_err(FormatError::Write)?;
        let is_doubtful = reporter
            .findings(resolution.findings())
            .await
            .map_err(FormatError::Write)?;
        // bounded: by the namespaces of the document.
        let generated: Vec<PrefixBinding> = resolution
            .prefixes()
            .iter()
            .filter(|it| it.origin() == PrefixOrigin::Generated)
            .map(|it| it.binding().clone())
            .collect();
        reporter
            .generated(&generated)
            .await
            .map_err(FormatError::Write)?;
        Ok(is_doubtful)
    }

    fn intake<R: AsyncRead + Unpin + Send>(
        &self,
        source: R,
        base: Option<&DocumentBase>,
        keeps_comments: bool,
    ) -> Intake<S::Reader<R>> {
        let reader = S::reader(source, &self.budget, base, keeps_comments);
        Intake::new(reader, &self.budget)
    }

    async fn names(&self) -> Result<Names, FormatError> {
        let limit = self.budget.name_bytes();
        Ok(Names {
            prefixes: PrefixCollector::open(&self.sorter, limit, S::SYNTAX)
                .await?,
            limits:   self.limits,
            ontology: None,
        })
    }

    /// Read the document called `name`, and add the namespaces that it uses to
    /// `survey`. The files of `project` count for it.
    pub(crate) async fn survey(
        &self,
        source: impl AsyncRead + Unpin + Send,
        name: &Path,
        project: &ProjectPrefixes,
        survey: &mut NamespacesSurvey,
    ) -> Result<(), FormatError> {
        let mut intake = self.intake(source, None, false);
        let mut declarations = Declarations::new(0, S::STANDARD);
        let mut names = self.names().await?;
        while let Some(entry) = intake.next().await? {
            match entry.item {
                Item::Prefix { name, namespace } => {
                    declarations.add(name, namespace, entry.comments)?;
                },
                Item::Part(part) => names.observe(&part).await?,
                Item::End => {},
            }
        }
        let declared = declarations.bindings();
        let used = names.prefixes.used_in(&declared, project).await?;
        survey.add(name, used, &declared, project)
    }

    /// Read the document, put its axioms in order, and choose its prefixes.
    async fn arrange(
        &self,
        source: impl AsyncRead + Unpin + Send,
        project: &ProjectPrefixes,
        options: OntologyOptions,
    ) -> Result<Arranged, FormatError> {
        let OntologyOptions { base, comments, precedence } = options;
        let keeps_comments = comments != Comments::Remove;
        let limit = self.budget.comment_bytes().get();
        let mut intake = self.intake(source, base.as_ref(), keeps_comments);
        let mut stage = OrderingStage::open(&self.sorter, self.limits).await?;
        let mut declarations = Declarations::new(limit, S::STANDARD);
        let mut names = self.names().await?;
        let mut above_end = PartComments::default();
        let mut generated = S::Generated::default();
        let mut parts = 0;
        let mut directed = DirectedComments::NONE;
        let mut look_at = |comments: &[Comment]| {
            for it in comments {
                directed.add(DirectedComments::of(it.text(), it.position()));
            }
        };
        while let Some(mut entry) = intake.next().await? {
            if comments == Comments::ToNotes {
                generated.sift(&mut entry.comments.above);
            }
            let mut start = intake.take_start();
            for comments in
                [&start, &entry.comments.above, &entry.comments.beside]
            {
                look_at(comments);
            }
            declarations.start.append(&mut start);
            match entry.item {
                Item::Prefix { name, namespace } => {
                    declarations.add(name, namespace, entry.comments)?;
                },
                Item::Part(part) => {
                    parts += 1;
                    names.observe(&part).await?;
                    stage
                        .insert_at(part, entry.comments, entry.position)
                        .await?;
                },
                Item::End => above_end = entry.comments,
            }
        }
        let mut below = intake.take_end();
        if keeps_comments {
            Self::refuse_losses(intake.reader())?;
        }
        if comments == Comments::ToNotes {
            generated.sift_end(&mut below);
        }
        look_at(&below);
        let document = declarations.bindings();
        let chosen = names
            .prefixes
            .resolve(document, project, precedence)
            .await?;
        declarations.choose(&chosen.resolution);
        Ok(Arranged {
            declarations,
            chosen,
            ontology: stage.finish().await?,
            above_end,
            below,
            parts,
            comments: intake.comments(),
            generated: generated.left_out(),
            directed,
            remark: intake.reader().remark(),
        })
    }

    /// Refuse a document that has what the new one would lose.
    fn refuse_losses(reader: &impl OntologyReader) -> Result<(), FormatError> {
        let omissions = reader.lost();
        match omissions.first() {
            Some(first) => Err(FormatError::Omissions { omissions, first }),
            None => Ok(()),
        }
    }

    /// Write the document to a store.
    async fn print(
        &self,
        arranged: &mut Arranged,
    ) -> Result<(Store, Printed), FormatError> {
        let none = Declarations::new(0, S::STANDARD);
        let declarations = std::mem::replace(&mut arranged.declarations, none);
        let (mut text, rest) = tokio::io::duplex(Self::TEXT_BYTES);
        let above_end = std::mem::take(&mut arranged.above_end);
        let around_end = (above_end, arranged.below.as_slice());
        let ontology = &mut arranged.ontology;
        // The printer drops its end when it is done or fails.
        let printing = async {
            let opening = S::OPENING.as_bytes();
            text.write_all(opening).await.map_err(FormatError::Write)?;
            let writer = S::writer(text, &self.budget);
            Printer::new(writer, self.limits)
                .print(
                    declarations,
                    ontology,
                    around_end,
                    S::HAS_HEADER_FIRST,
                )
                .await
        };
        let storing = Store::filled(&self.scratch, rest, S::unreadable);
        let (outcome, stored) = tokio::join!(printing, storing);
        // If the store fails, the printer fails too, but it cannot tell why.
        let stored = stored?;
        Ok((stored, outcome?))
    }

    /// Read the new document, and sum up what it has.
    async fn sum_up(
        &self,
        document: &mut Store,
    ) -> Result<blake3::Hash, FormatError> {
        let mut intake = self.intake(document.read().await?, None, true);
        let mut digest = Digest::new(self.limits);
        while let Some(entry) = intake.next().await? {
            for comment in intake.take_start() {
                digest.comment(&comment);
            }
            digest.add(&entry.item, entry.comments.as_event_comments())?;
        }
        for comment in intake.take_end() {
            digest.comment(&comment);
        }
        Ok(digest.finish())
    }

    /// Find the first error for which [`Self::format`] refuses the document in
    /// `source`, and write nothing. The comments that can look different from
    /// what they say are added to `directed`, up to the first error, unless
    /// `comments` removes them.
    #[cfg(feature = "lsp")]
    pub(crate) async fn check(
        &self,
        source: impl AsyncRead + Unpin + Send,
        comments: Comments,
        directed: &mut DirectedComments,
    ) -> Result<(), FormatError> {
        let keeps_comments = comments != Comments::Remove;
        let mut intake = self.intake(source, None, keeps_comments);
        loop {
            let mut entry = intake.next().await;
            let mut comments = intake.take_rest();
            if let Ok(Some(entry)) = &mut entry {
                comments.append(&mut entry.comments.above);
                comments.append(&mut entry.comments.beside);
            }
            for it in comments {
                directed.add(DirectedComments::of(it.text(), it.position()));
            }
            if entry?.is_none() {
                return if keeps_comments {
                    Self::refuse_losses(intake.reader())
                } else {
                    Ok(())
                };
            }
        }
    }
}
