//! [`Intake`] — takes in the parts of a document.

use {
    super::{
        document_comments::DocumentComments,
        loose_comments::LooseComments,
    },
    crate::{
        FormatError,
        notes::{NoteTaker, Taken},
        prefixes::PrefixCollector,
    },
    rdf_canonical_form::{Comment, DocumentPlace, OrderingStage},
    rdf_structural_model::Triple,
    sort_governor::SorterHandle,
};

/// Sends the statements and comments of a document to where they wait.
pub(super) struct Intake {
    pub(super) held:     DocumentComments,
    pub(super) stage:    OrderingStage,
    pub(super) prefixes: PrefixCollector,
    /// Present if comments become notes.
    pub(super) notes:    Option<NoteTaker>,
}

impl Intake {
    pub(super) async fn statement(
        &mut self,
        triple: Triple,
    ) -> Result<(), FormatError> {
        if let Some(notes) = &mut self.notes {
            notes.see(&triple).await?;
        }
        self.insert(triple).await
    }

    async fn insert(&mut self, triple: Triple) -> Result<(), FormatError> {
        self.prefixes.observe(&triple).await?;
        Ok(self.stage.insert(triple).await?)
    }

    pub(super) async fn comment(
        &mut self,
        (place, comment): (DocumentPlace, Comment),
    ) -> Result<(), FormatError> {
        match &mut self.notes {
            // What those at the top are about is known at the end.
            Some(notes) if !matches!(place, DocumentPlace::Start) => {
                let taken = notes.take((place, comment)).await?;
                self.settle(taken).await
            },
            _ => self.held.add((place, comment), &mut self.stage).await,
        }
    }

    async fn settle(
        &mut self,
        taken: impl IntoIterator<Item = Taken>,
    ) -> Result<(), FormatError> {
        for taken in taken {
            match taken {
                Taken::Kept(comments) => {
                    for comment in comments {
                        self.held.add(comment, &mut self.stage).await?;
                    }
                },
                Taken::Note(note) => self.insert(*note).await?,
            }
        }
        Ok(())
    }

    /// The source has nothing more: decide about the comments at the top.
    /// Returns whether they can become notes about an ontology.
    pub(super) async fn top(
        &mut self,
        sorter: &SorterHandle,
    ) -> Result<bool, FormatError> {
        let Some(notes) = &mut self.notes else {
            return Ok(false);
        };
        let taken = notes.finish().await?;
        let has_ontology = notes.ontology().is_some();
        self.settle(taken).await?;
        if !has_ontology {
            return Ok(false);
        }
        let empty = LooseComments::new(sorter.clone());
        let start = std::mem::replace(&mut self.held.start, empty);
        let Some(mut start) = start.sorted().await? else {
            return Ok(true);
        };
        while let Some(comment) = start.next().await? {
            if let Some(notes) = &mut self.notes {
                let taken = notes.take_top(comment).await?;
                self.settle(taken).await?;
            }
        }
        start.close().await?;
        if let Some(notes) = &mut self.notes {
            match notes.finish().await? {
                Some(Taken::Kept(comments)) if notes.reads_turtle() => {
                    self.held.attach(comments, &mut self.stage).await?;
                },
                taken => self.settle(taken).await?,
            }
        }
        Ok(true)
    }
}
