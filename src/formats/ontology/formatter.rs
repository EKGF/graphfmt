//! [`OntologyFormatter`] — formats an ontology in any syntax of OWL 2.

use {
    super::{
        declarations::Declarations,
        digest::Digest,
        entry::Item,
        frames::Frames,
        intake::Intake,
        names::ShownNames,
        printer::{Printed, Printer},
        repeats::Repeats,
        source::Source,
        syntax::{
            GeneratedComments,
            LookAhead,
            OntologyReader,
            OntologySyntax,
        },
        unframed::{Unframed, UnframedNames},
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
        RelativeIris,
        SourceRemark,
        formats::store::Store,
        prefixes::{ChosenPrefixes, PrefixCollector},
        tool::Reporter,
    },
    iri_namespace::{NameSyntax, PrefixBinding, PrefixOrigin},
    iri_rfc3987::Iri,
    owl_canonical_form::{
        OntologyPart,
        OrderedOntology,
        OrderingLimits,
        OrderingRules,
        OrderingStage,
        PartComments,
    },
    owl_structural_model::Comment,
    rdf_structural_model::DocumentPosition,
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
    pub(crate) base:          Option<DocumentBase>,
    pub(crate) comments:      Comments,
    pub(crate) precedence:    PrefixPrecedence,
    /// What the relative IRIs mean, if the caller says it.
    pub(crate) relative_iris: Option<RelativeIris>,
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
    /// Only for a syntax with frames, and to format a document.
    unframed: Option<UnframedNames>,
}

/// A document whose axioms are in their new order.
struct Arranged<T> {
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
    // bounded: one for each kind.
    remarks:      Vec<SourceRemark>,
    shape:        T,
}

/// What was written to a store.
struct Written {
    printed:      Printed,
    /// The declarations that the source has more than once.
    declarations: u64,
}

impl Names {
    async fn observe(
        &mut self,
        part: &OntologyPart,
        position: DocumentPosition,
        is_hidden: bool,
    ) -> Result<(), FormatError> {
        if let OntologyPart::Header(id) = part {
            self.ontology = id.ontology_iri().cloned();
        }
        let Self { prefixes, limits, ontology, unframed } = self;
        if let Some(unframed) = unframed {
            unframed.observe(part, position, is_hidden, *limits).await?;
        }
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
        let (mut result, written) = self.print(&mut arranged).await?;
        let Written { printed, declarations } = written;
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
        let summary = self
            .sum_up(&mut result)
            .await
            .map_err(FormatError::without_position)?;
        if summary != (printed.digest.finish(), arranged.shape) {
            return Err(FormatError::Changed { position: None });
        }
        reporter
            .source(&arranged.remarks)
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
            .repetitions(
                if S::HAS_FRAMES {
                    Repeats::in_frames(repetitions, declarations)
                } else {
                    Repeats::in_list(repetitions)
                },
            )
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
        ahead: S::Ahead,
    ) -> Intake<S::Reader<R>> {
        let reader =
            S::reader(source, &self.budget, base, keeps_comments, ahead);
        Intake::new(reader, &self.budget)
    }

    /// Read `source` for what the reader has to know, if anything, and keep it
    /// to read it again.
    async fn open<R: AsyncRead + Unpin + Send>(
        &self,
        source: R,
        relative_iris: Option<RelativeIris>,
    ) -> Result<(Source<R>, S::Ahead), FormatError> {
        if let Some(chosen) = S::chosen(relative_iris) {
            return Ok((Source::Direct(source), chosen));
        }
        if S::LOOKS_AHEAD == LookAhead::Never {
            return Ok((Source::Direct(source), S::Ahead::default()));
        }
        let mut store =
            Store::filled(&self.scratch, source, S::unreadable).await?;
        let ahead = if let LookAhead::End(count) = S::LOOKS_AHEAD {
            let end = store.end(count).await?;
            S::look_ahead(end.as_slice(), &self.budget).await?
        } else {
            S::look_ahead(store.read().await?, &self.budget).await?
        };
        let source = Box::new(store.into_reader().await?);
        Ok((Source::Kept(source), ahead))
    }

    async fn names(&self) -> Result<Names, FormatError> {
        let limit = self.budget.name_bytes();
        Ok(Names {
            prefixes: PrefixCollector::open(&self.sorter, limit, S::SYNTAX)
                .await?,
            limits:   self.limits,
            ontology: None,
            unframed: None,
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
        let (source, ahead) = self.open(source, survey.relative_iris()).await?;
        let mut intake = self.intake(source, None, false, ahead);
        let mut declarations = Declarations::new(0, S::STANDARD);
        let mut names = self.names().await?;
        while let Some(entry) = intake.next().await? {
            match entry.item {
                Item::Prefix { name, namespace } => {
                    declarations.add(name, namespace, entry.comments)?;
                },
                Item::Part(part) => {
                    names.observe(&part, entry.position, false).await?;
                },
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
    ) -> Result<Arranged<S::Shape>, FormatError> {
        let OntologyOptions { base, comments, precedence, relative_iris } =
            options;
        let keeps_comments = comments != Comments::Remove;
        let limit = self.budget.comment_bytes().get();
        let (source, ahead) = self.open(source, relative_iris).await?;
        let mut intake =
            self.intake(source, base.as_ref(), keeps_comments, ahead);
        let mut stage =
            OrderingStage::open_with(&self.sorter, self.limits, Self::rules())
                .await?;
        let mut declarations = Declarations::new(limit, S::STANDARD);
        let mut names = self.names().await?;
        if S::HAS_FRAMES {
            names.unframed = Some(UnframedNames::open(&self.sorter).await?);
        }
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
                    let is_hidden = intake.reader().hides_its_name(&part);
                    names.observe(&part, entry.position, is_hidden).await?;
                    if Self::is_implied(&part) {
                        stage.insert(part, entry.comments).await?;
                    } else {
                        stage
                            .insert_at(part, entry.comments, entry.position)
                            .await?;
                    }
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
        let mut remarks = intake.reader().remarks();
        if let Some(names) = names.unframed {
            remarks.extend(Self::unframed(names, &document).await?);
        }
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
            remarks,
            shape: S::shape(intake.reader()),
        })
    }

    /// The order of the axioms.
    fn rules() -> OrderingRules {
        if S::HAS_FRAMES {
            OrderingRules::new()
                .with_pairs_by_declaration()
                .with_keys_among_classes()
                .with_disjoint_unions_first()
        } else {
            OrderingRules::new()
        }
    }

    /// Whether `part` follows from the start of a frame. Such a declaration is
    /// no repetition for a person, so its position does not count.
    fn is_implied(part: &OntologyPart) -> bool {
        S::HAS_FRAMES && Frames::is_plain_declaration(part)
    }

    /// What to say about the names without a frame, and those with only a frame
    /// that hides them, in a document that declares `prefixes`.
    async fn unframed(
        names: UnframedNames,
        prefixes: &[PrefixBinding],
    ) -> Result<impl Iterator<Item = SourceRemark>, FormatError> {
        let Unframed { unframed, hidden } = names.finish().await?;
        let prefixes = prefixes.iter().cloned();
        let mut names = ShownNames::new(NameSyntax::OwlManchester, prefixes);
        let unframed = unframed.map(|found| {
            SourceRemark::UnframedNames {
                name:  names.show(&found.first).into(),
                count: found.count,
                first: found.position,
            }
        });
        let hidden = hidden.and_then(|found| {
            Some(SourceRemark::HiddenNames {
                name:  names.show(&found.first).into(),
                kind:  found.kind?,
                count: found.count,
                first: found.position,
            })
        });
        Ok(unframed.into_iter().chain(hidden))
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
        arranged: &mut Arranged<S::Shape>,
    ) -> Result<(Store, Written), FormatError> {
        let none = Declarations::new(0, S::STANDARD);
        let declarations = std::mem::replace(&mut arranged.declarations, none);
        let (mut text, rest) = tokio::io::duplex(Self::TEXT_BYTES);
        let above_end = std::mem::take(&mut arranged.above_end);
        let around_end = (above_end, arranged.below.as_slice());
        let shape = &arranged.shape;
        let mut frames = Frames::new(&mut arranged.ontology, S::HAS_FRAMES);
        // The printer drops its end when it is done or fails.
        let printing = async {
            let opening = S::OPENING.as_bytes();
            text.write_all(opening).await.map_err(FormatError::Write)?;
            let writer = S::writer(text, &self.budget, shape);
            Printer::new(writer, self.digest())
                .print(
                    declarations,
                    &mut frames,
                    around_end,
                    S::HAS_HEADER_FIRST,
                )
                .await
        };
        let storing = Store::filled(&self.scratch, rest, S::unreadable);
        let (outcome, stored) = tokio::join!(printing, storing);
        // If the store fails, the printer fails too, but it cannot tell why.
        let stored = stored?;
        let written = Written {
            printed:      outcome?,
            declarations: frames.repeated_declarations(),
        };
        Ok((stored, written))
    }

    fn digest(&self) -> Digest { Digest::new(self.limits, S::HAS_FRAMES) }

    /// Read the new document, and sum up what it has. Its shape is not in the
    /// digest, which has only parts.
    async fn sum_up(
        &self,
        document: &mut Store,
    ) -> Result<(blake3::Hash, S::Shape), FormatError> {
        let ahead = if S::LOOKS_AHEAD == LookAhead::Everything {
            S::look_ahead(document.read().await?, &self.budget).await?
        } else {
            S::Ahead::default()
        };
        let source = document.read().await?;
        let mut intake = self.intake(source, None, true, ahead);
        let mut digest = self.digest();
        while let Some(entry) = intake.next().await? {
            for comment in intake.take_start() {
                digest.comment(&comment);
            }
            digest.add(&entry.item, entry.comments.as_event_comments())?;
        }
        for comment in intake.take_end() {
            digest.comment(&comment);
        }
        Ok((digest.finish(), S::shape(intake.reader())))
    }

    /// Find the first error for which [`Self::format`] refuses the document in
    /// `source`, and write nothing. The comments that can look different from
    /// what they say are added to `directed`, up to the first error, unless
    /// `comments` removes them.
    #[cfg(feature = "lsp")]
    pub(crate) async fn check(
        &self,
        source: impl AsyncRead + Unpin + Send,
        (comments, relative_iris): (Comments, Option<RelativeIris>),
        directed: &mut DirectedComments,
    ) -> Result<(), FormatError> {
        let keeps_comments = comments != Comments::Remove;
        let (source, ahead) = self.open(source, relative_iris).await?;
        let mut intake = self.intake(source, None, keeps_comments, ahead);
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
