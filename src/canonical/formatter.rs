//! [`CanonicalFormatter`] — canonical form 1.

use {
    super::{
        CanonicalOptions,
        Comments,
        PreparedDocument,
        document_comments::DocumentComments,
        graph_names::GraphNames,
        intake::Intake,
        lines::LineSorter,
        loose_comments::LooseComments,
        parts::Parts,
    },
    crate::{
        EditorialNotes,
        FormatBudget,
        FormatError,
        LeftOutComments,
        NamespacesSurvey,
        ProjectPrefixes,
        SourceRemark,
        Syntax,
        formats::{
            ReadSettings,
            Reader,
            Source,
            functional::FunctionalFormatter,
            jsonld::JsonLdFormatter,
            manchester::ManchesterFormatter,
            owl_json::OwlJsonFormatter,
            owl_xml::OwlXmlFormatter,
        },
        notes::NoteTaker,
        prefixes::{ChosenPrefixes, PrefixCollector},
    },
    rdf_canonical_form::{DocumentOrder, OrderingStage},
    rdf_jsonld_codec::IriSchemes,
    rdf_turtle_codec::RdfVersion,
    sort_governor::SorterHandle,
    std::path::{Path, PathBuf},
    tokio::io::AsyncRead,
};

/// Formats documents of every [`Syntax`] in canonical form 1, except
/// [`Syntax::N3`]: for now, only the command and the language server format
/// that. The same goes for a document in [`Syntax::JsonLd`] that stays
/// JSON-LD, because it keeps the shape of its author.
///
/// The text depends on the graph, on the prefixes that the document declares,
/// on the `.namespaces` files of the project, and on the comments with what
/// they belong to. It does not depend on the order of the statements or on the
/// labels of blank nodes, and no literal is changed.
#[derive(Clone)]
pub struct CanonicalFormatter {
    pub(super) sorter:  SorterHandle,
    pub(super) scratch: PathBuf,
    pub(super) budget:  FormatBudget,
}

impl CanonicalFormatter {
    /// A formatter whose sorts share the budget of `sorter`, and that keeps
    /// long documents in the folder `scratch` until they are complete.
    #[must_use]
    pub const fn new(
        sorter: SorterHandle,
        scratch: PathBuf,
        budget: FormatBudget,
    ) -> Self {
        Self { sorter, scratch, budget }
    }

    /// Read the document in `source`, which is in the syntax `from` and has
    /// about `length` bytes if known, and choose the prefixes for a document
    /// in the syntax `to`. Nothing is written yet, so there is
    /// time to report what the new document will not have.
    ///
    /// # Errors
    ///
    /// [`FormatError`].
    pub async fn prepare(
        &self,
        source: impl AsyncRead + Unpin + Send,
        length: Option<u64>,
        (from, to): (Syntax, Syntax),
        project: &ProjectPrefixes,
        options: CanonicalOptions,
    ) -> Result<PreparedDocument, FormatError> {
        // The formats with this layout have one meaning for a relative IRI.
        let CanonicalOptions {
            precedence,
            comments,
            base,
            needs_keyword,
            relative_iris: _,
        } = options;
        if !to.format().is_writable {
            return Err(FormatError::ReadOnly(to));
        }
        if base.is_some() && !from.format().takes_base() {
            return Err(FormatError::UnusedBase(from));
        }
        Syntax::refuse_conversion((from, to))?;
        let budget = &self.budget;
        let settings = ReadSettings {
            length,
            budget,
            comments,
            base: base.as_ref(),
            project,
            sorter: &self.sorter,
            scratch: &self.scratch,
            needs_keyword,
        };
        let mut source = Source::open(source, from, settings).await?;
        let intake = self.intake((from, to), comments);
        let mut intake = Box::pin(intake).await?;
        let read = Self::read(&mut source, &mut intake);
        let version = Box::pin(read).await?;
        let has_ontology = Box::pin(intake.finish_top()).await?;
        let Intake { held, stage, prefixes, schemes, graphs, notes, .. } =
            intake;
        let (converted, notes, generated) = match notes {
            Some(notes) => notes.close().await?,
            None => (0, EditorialNotes::NONE, LeftOutComments::NONE),
        };
        let (read, omissions) = if settings.keeps_comments() {
            (source.omissions().comments(), source.lost())
        } else {
            (0, source.omissions())
        };
        let ChosenPrefixes { resolution, renames } = prefixes
            .resolve(source.prefixes(), project, precedence)
            .await?;
        let mut remarks = source.remarks();
        // Another format has no first line that names the encoding.
        remarks.retain(|remark| {
            to == from || !matches!(remark, SourceRemark::DeclaredEncoding(_))
        });
        if let Some(graphs) = graphs {
            graphs.refuse_empty(to).await?;
        }
        Ok(PreparedDocument {
            parts: Box::pin(stage.finish()).await?,
            prefixes: resolution,
            renames,
            version,
            omissions,
            remarks,
            kept: read -
                converted -
                generated.count() -
                held.carrier.lost().count(),
            generated,
            lost: held.carrier.lost(),
            comments: held,
            notes,
            has_ontology,
            syntax: to,
            scratch: self.scratch.clone(),
            schemes,
            layout: (to == Syntax::JsonLd).then(|| {
                let (sorter, scratch) =
                    (self.sorter.clone(), self.scratch.clone());
                JsonLdFormatter::new(sorter, scratch, self.budget)
            }),
        })
    }

    /// Where the parts of a document wait. It is a function of its own, as
    /// [`Self::read`] is, so that the stack that they need is small.
    async fn intake(
        &self,
        (from, to): (Syntax, Syntax),
        comments: Comments,
    ) -> Result<Intake, FormatError> {
        let needs_statements = from.has_empty_graphs() &&
            !to.has_empty_graphs() &&
            to.format().has_named_graphs;
        let graphs = if needs_statements {
            Some(GraphNames::open(&self.sorter).await?)
        } else {
            None
        };
        Ok(Intake {
            graphs,
            held: DocumentComments::new(
                &self.sorter,
                self.budget.name_bytes(),
                (from, to),
            ),
            syntax: to,
            top: LooseComments::new(self.sorter.clone()),
            stage: self.stage(to).await?,
            prefixes: PrefixCollector::open(
                &self.sorter,
                self.budget.name_bytes(),
                to,
            )
            .await?,
            schemes: IriSchemes::default(),
            notes: (comments == Comments::ToNotes &&
                !(from.has_lines() && to.has_lines()))
            .then(|| NoteTaker::new(self.sorter.clone(), (from, to))),
        })
    }

    /// The sorts of one graph, or of a whole dataset if `to` has them.
    async fn stage(&self, to: Syntax) -> Result<Parts, FormatError> {
        let (sorter, limits) = (self.sorter.clone(), self.budget.ordering());
        if to.has_lines() {
            let lines = LineSorter::open(&sorter, limits, to);
            return Ok(Parts::Lines(Box::new(Box::pin(lines).await?)));
        }
        let stage = if to.format().has_named_graphs {
            OrderingStage::open_dataset(sorter, limits).await?
        } else {
            let order = DocumentOrder::Form1;
            OrderingStage::open(sorter, order, limits).await?
        };
        Ok(Parts::Subjects(Box::new(stage)))
    }

    /// Read the whole document. Returns the version of RDF that it needs.
    async fn read(
        source: &mut impl Reader,
        intake: &mut Intake,
    ) -> Result<RdfVersion, FormatError> {
        let mut version = RdfVersion::V11;
        while let Some(item) = source.next().await? {
            if let Some(triple) = item.triple() &&
                RdfVersion::of_triple(triple) == RdfVersion::V12
            {
                version = RdfVersion::V12;
            }
            intake.syntax.refuse_graph(item.graph(), source).await?;
            intake.item(item).await?;
            for comment in source.take_comments() {
                intake.comment(comment).await?;
            }
        }
        for comment in source.take_comments() {
            intake.comment(comment).await?;
        }
        Ok(version)
    }

    /// A survey that keeps the namespaces of many documents in memory, within
    /// the budget of one document.
    #[must_use]
    pub const fn new_survey(&self) -> NamespacesSurvey {
        NamespacesSurvey::new(self.budget.name_bytes())
    }

    /// Read the document called `name` and add the namespaces that it uses to
    /// `survey`. The files of `project` count for it. A namespace counts as
    /// used if the document in Turtle or TriG would write a name in it.
    ///
    /// # Errors
    ///
    /// [`FormatError`].
    pub async fn survey(
        &self,
        source: impl AsyncRead + Unpin + Send,
        length: Option<u64>,
        syntax: Syntax,
        name: &Path,
        project: &ProjectPrefixes,
        survey: &mut NamespacesSurvey,
    ) -> Result<(), FormatError> {
        if syntax == Syntax::OwlFunctional {
            let (sorter, scratch) = (self.sorter.clone(), self.scratch.clone());
            return FunctionalFormatter::new(sorter, scratch, self.budget)
                .survey(source, name, project, survey)
                .await;
        }
        if syntax == Syntax::OwlXml {
            let (sorter, scratch) = (self.sorter.clone(), self.scratch.clone());
            return OwlXmlFormatter::new(sorter, scratch, self.budget)
                .survey(source, name, project, survey)
                .await;
        }
        if syntax == Syntax::OwlManchester {
            let (sorter, scratch) = (self.sorter.clone(), self.scratch.clone());
            return ManchesterFormatter::new(sorter, scratch, self.budget)
                .survey(source, name, project, survey)
                .await;
        }
        if syntax == Syntax::OwlJson {
            let (sorter, scratch) = (self.sorter.clone(), self.scratch.clone());
            return OwlJsonFormatter::new(sorter, scratch, self.budget)
                .survey(source, name, project, survey)
                .await;
        }
        let settings = ReadSettings {
            length,
            budget: &self.budget,
            comments: Comments::Remove,
            base: None,
            project,
            sorter: &self.sorter,
            scratch: &self.scratch,
            needs_keyword: false,
        };
        let mut source = Source::open(source, syntax, settings).await?;
        let limit = self.budget.name_bytes();
        let mut prefixes =
            PrefixCollector::open(&self.sorter, limit, Syntax::Turtle).await?;
        while let Some(item) = source.next().await? {
            // The namespaces of all graphs count.
            prefixes.observe_graph(item.graph()).await?;
            if let Some(triple) = item.triple() {
                prefixes.observe(triple).await?;
            }
        }
        let declared = source.prefixes();
        let used = prefixes.used_in(&declared, project).await?;
        survey.add(name, used, &declared, project)
    }
}
