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
};

/// Sends the statements and comments of a document to where they wait.
pub(super) struct Intake {
    pub(super) held:     DocumentComments,
    pub(super) stage:    OrderingStage,
    pub(super) prefixes: PrefixCollector,
    /// Those at the top. They wait until it is known whether the document
    /// has an ontology.
    pub(super) top:      LooseComments,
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
            Some(_) if matches!(place, DocumentPlace::Start) => {
                self.top.add(&comment).await
            },
            Some(notes) => {
                let taken = notes.take((place, comment)).await?;
                self.settle(taken).await
            },
            None => self.held.add((place, comment), &mut self.stage).await,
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
    pub(super) async fn finish_top(&mut self) -> Result<bool, FormatError> {
        let Some(notes) = &mut self.notes else {
            return Ok(false);
        };
        let taken = notes.finish().await?;
        let has_ontology = notes.ontology().is_some();
        self.settle(taken).await?;
        if let Some(mut top) = self.top.take().sorted().await? {
            while let Some(comment) = top.next().await? {
                if let Some(notes) = &mut self.notes {
                    let taken =
                        notes.take((DocumentPlace::Start, comment)).await?;
                    self.settle(taken).await?;
                }
            }
            top.close().await?;
        }
        if let Some(notes) = &mut self.notes {
            for taken in notes.finish().await? {
                match taken {
                    Taken::Kept(comments) if has_ontology => {
                        self.held.attach(comments, &mut self.stage).await?;
                    },
                    other => self.settle([other]).await?,
                }
            }
        }
        Ok(has_ontology)
    }
}
