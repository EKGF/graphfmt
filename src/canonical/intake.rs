//! [`Intake`] — takes in the parts of a document.

use {
    super::{
        document_comments::DocumentComments,
        loose_comments::LooseComments,
    },
    crate::{
        FormatError,
        Syntax,
        notes::{NoteTaker, Taken},
        prefixes::PrefixCollector,
    },
    rdf_canonical_form::{Comment, DocumentPlace, OrderingStage},
    rdf_structural_model::{DatasetItem, GraphName, Triple},
};

/// Sends the statements and comments of a document to where they wait.
pub(super) struct Intake {
    pub(super) held:     DocumentComments,
    /// The format to write.
    pub(super) syntax:   Syntax,
    pub(super) stage:    OrderingStage,
    pub(super) prefixes: PrefixCollector,
    /// Those at the top. They wait until it is known whether the document
    /// has an ontology.
    pub(super) top:      LooseComments,
    /// Present if comments become notes.
    pub(super) notes:    Option<NoteTaker>,
}

impl Intake {
    /// The statement in `item`, if it has one.
    pub(super) fn triple(
        &self,
        item: DatasetItem,
    ) -> Result<Option<Triple>, FormatError> {
        Self::triple_in(self.syntax, item)
    }

    fn triple_in(
        syntax: Syntax,
        item: DatasetItem,
    ) -> Result<Option<Triple>, FormatError> {
        let (triple, graph) = match item {
            DatasetItem::Quad(quad) => {
                let (triple, graph) = quad.into_parts();
                (Some(triple), graph)
            },
            DatasetItem::Graph(graph) => (None, graph),
        };
        if graph != GraphName::Default && !syntax.format().has_named_graphs {
            let graph = Box::new(graph);
            return Err(FormatError::NamedGraph { graph, syntax });
        }
        Ok(triple)
    }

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

#[cfg(test)]
mod tests {
    use {
        super::Intake,
        crate::{ExitCode, Syntax},
        clap::ValueEnum,
        iri_rfc3987::Iri,
        rdf_structural_model::{DatasetItem, GraphName},
    };

    /// No graph is dropped, not even an empty one.
    #[test]
    fn a_named_graph_is_refused_by_a_format_without_them() {
        for syntax in Syntax::value_variants() {
            if syntax.format().has_named_graphs {
                continue;
            }
            let item = DatasetItem::Graph(GraphName::Default);
            assert!(matches!(
                Intake::triple_in(*syntax, item),
                Ok(None)
            ));
            let name = Iri::parse_owned("urn:g".to_owned()).unwrap();
            let item = DatasetItem::Graph(GraphName::Iri(name));
            let error = Intake::triple_in(*syntax, item).unwrap_err();
            assert_eq!(error.exit_code(), ExitCode::Form);
            let expected = format!(
                "the document has the graph <urn:g>, and {syntax} has no \
                 named graphs"
            );
            assert_eq!(error.to_string(), expected);
        }
    }
}
