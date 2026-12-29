//! [`FunctionalFormatter`] — formats the functional-style syntax of OWL 2.

use {
    super::{
        declarations::Declarations,
        digest::Digest,
        entry::Item,
        generated::GeneratedComments,
        intake::Intake,
        printer::{Printed, Printer},
    },
    crate::{
        Comments,
        DirectedComments,
        DocumentSink,
        FormatBudget,
        FormatError,
        LeftOutComments,
        formats::store::Store,
        tool::Reporter,
    },
    owl_canonical_form::{
        OrderedOntology,
        OrderingLimits,
        OrderingStage,
        PartComments,
    },
    owl_functional_codec::{Comment, ReadError},
    sort_governor::SorterHandle,
    std::path::PathBuf,
    tokio::io::AsyncRead,
};

/// Formats an ontology in functional-style syntax.
pub(crate) struct FunctionalFormatter {
    sorter:  SorterHandle,
    scratch: PathBuf,
    budget:  FormatBudget,
    limits:  OrderingLimits,
}

/// A document whose axioms are in their new order.
struct Arranged {
    declarations: Declarations,
    ontology:     OrderedOntology,
    above_end:    PartComments,
    below:        Vec<Comment>,
    /// The axioms, imports and annotations in the source.
    parts:        u64,
    /// The comments in the source.
    comments:     u64,
    generated:    LeftOutComments,
    directed:     DirectedComments,
}

impl FunctionalFormatter {
    /// The text that may wait before it is stored.
    const TEXT_BYTES: usize = 64 * 1024;

    /// A formatter that keeps long documents in the folder `scratch`.
    pub(crate) fn new(
        sorter: SorterHandle,
        scratch: PathBuf,
        budget: FormatBudget,
    ) -> Self {
        let limits = OrderingLimits::default();
        Self { sorter, scratch, budget, limits }
    }

    /// Write the document in `source` to `sink`. Nothing is written before it
    /// is certain that the new document says the same.
    pub(crate) async fn format(
        &self,
        source: impl AsyncRead + Unpin + Send,
        comments: Comments,
        reporter: &mut impl Reporter,
        sink: &mut impl DocumentSink,
    ) -> Result<(), FormatError> {
        let mut arranged = self.arrange(source, comments).await?;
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
        result.send(sink).await
    }

    /// Read the document, and put its axioms in order.
    async fn arrange(
        &self,
        source: impl AsyncRead + Unpin + Send,
        comments: Comments,
    ) -> Result<Arranged, FormatError> {
        let keeps_comments = comments != Comments::Remove;
        let limit = self.budget.comment_bytes().get();
        let mut intake = Intake::new(source, &self.budget, keeps_comments);
        let mut stage = OrderingStage::open(&self.sorter, self.limits).await?;
        let mut declarations = Declarations::new(limit);
        let mut above_end = PartComments::default();
        let mut generated = GeneratedComments::new();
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
                    stage
                        .insert_at(part, entry.comments, entry.position)
                        .await?;
                },
                Item::End => above_end = entry.comments,
            }
        }
        let below = intake.take_end();
        look_at(&below);
        Ok(Arranged {
            declarations,
            ontology: stage.finish().await?,
            above_end,
            below,
            parts,
            comments: intake.comments(),
            generated: generated.left_out(),
            directed,
        })
    }

    /// Write the document to a store.
    async fn print(
        &self,
        arranged: &mut Arranged,
    ) -> Result<(Store, Printed), FormatError> {
        let none = Declarations::new(0);
        let declarations = std::mem::replace(&mut arranged.declarations, none);
        let (text, rest) = tokio::io::duplex(Self::TEXT_BYTES);
        let printer = Printer::new(text, &self.budget, self.limits);
        // The printer drops its end when it is done or fails.
        let printing = printer.print(
            declarations,
            &mut arranged.ontology,
            std::mem::take(&mut arranged.above_end),
            &arranged.below,
        );
        let storing = Store::filled(&self.scratch, rest, |error| {
            ReadError::Io(error).into()
        });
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
        let mut intake =
            Intake::new(document.read().await?, &self.budget, true);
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
        let mut intake = Intake::new(source, &self.budget, keeps_comments);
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
                return Ok(());
            }
        }
    }
}
