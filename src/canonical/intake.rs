//! [`Intake`] — takes in the parts of a document.

use {
    super::{
        document_comments::DocumentComments,
        graph_names::GraphNames,
        loose_comments::LooseComments,
        parts::Parts,
    },
    crate::{
        FormatError,
        Syntax,
        formats::Reader,
        notes::{NoteTaker, Taken},
        prefixes::PrefixCollector,
    },
    rdf_canonical_form::{Comment, DocumentPlace},
    rdf_jsonld_codec::IriSchemes,
    rdf_structural_model::{DatasetItem, GraphName, Quad, Subject},
};

/// Sends the statements and comments of a document to where they wait.
pub(super) struct Intake {
    pub(super) held:     DocumentComments,
    /// The format to write.
    pub(super) syntax:   Syntax,
    pub(super) stage:    Parts,
    pub(super) prefixes: PrefixCollector,
    /// The schemes of the IRIs, if JSON-LD is written: there a prefix cannot
    /// be one of them.
    pub(super) schemes:  IriSchemes,
    /// The graphs, if the source can have an empty one and the new document
    /// cannot. They have the names of the source: later they have others.
    pub(super) graphs:   Option<GraphNames>,
    /// Those at the top. They wait until it is known whether the document
    /// has an ontology.
    pub(super) top:      LooseComments,
    /// Present if comments become notes.
    pub(super) notes:    Option<NoteTaker>,
}

impl Intake {
    /// Take in a statement or a graph that the format can have.
    pub(super) async fn item(
        &mut self,
        item: DatasetItem,
    ) -> Result<(), FormatError> {
        match item {
            DatasetItem::Quad(quad) => {
                if let Some(notes) = &mut self.notes {
                    notes.see(&quad).await?;
                }
                self.insert(quad).await
            },
            DatasetItem::Graph(graph) => {
                if let Some(graphs) = &mut self.graphs {
                    graphs.add(&graph, false).await?;
                }
                self.prefixes.observe_graph(&graph).await?;
                self.note_graph(&graph);
                self.stage.declare_graph(graph).await
            },
        }
    }

    async fn insert(&mut self, quad: Quad) -> Result<(), FormatError> {
        if let Some(graphs) = &mut self.graphs {
            graphs.add(quad.graph(), true).await?;
        }
        self.prefixes.observe(quad.triple()).await?;
        self.prefixes.observe_graph(quad.graph()).await?;
        if self.syntax == Syntax::JsonLd {
            self.schemes.observe(quad.triple());
            self.note_graph(quad.graph());
        }
        self.stage.insert(quad).await
    }

    fn note_graph(&mut self, graph: &GraphName) {
        if self.syntax == Syntax::JsonLd &&
            let GraphName::Iri(iri) = graph
        {
            self.schemes.observe_graph(&Subject::Iri(iri.clone()));
        }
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
        let has_ontology = notes.has_ontology();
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

impl Syntax {
    /// No graph is dropped, not even an empty one: refuse it in a format that
    /// has only the default graph.
    pub(super) async fn refuse_graph(
        self,
        graph: &GraphName,
        source: &mut impl Reader,
    ) -> Result<(), FormatError> {
        if *graph == GraphName::Default || self.format().has_named_graphs {
            return Ok(());
        }
        let (graph, position) = source.graph(graph).await?;
        Err(FormatError::NamedGraph { graph, syntax: self, position })
    }
}

#[cfg(test)]
mod tests {
    use {
        crate::{ExitCode, FormatError, Omissions, Syntax, formats::Reader},
        clap::ValueEnum,
        iri_namespace::PrefixBinding,
        iri_rfc3987::Iri,
        rdf_canonical_form::{Comment, DocumentPlace},
        rdf_structural_model::{DatasetItem, GraphName},
    };

    struct NoDocument;

    impl Reader for NoDocument {
        fn next(
            &mut self,
        ) -> impl Future<Output = Result<Option<DatasetItem>, FormatError>> + Send
        {
            std::future::ready(Ok(None))
        }

        fn take_comments(&mut self) -> Vec<(DocumentPlace, Comment)> {
            Vec::new()
        }

        fn omissions(&self) -> Omissions { Omissions::default() }

        fn prefixes(&self) -> Vec<PrefixBinding> { Vec::new() }
    }

    /// No graph is dropped, not even an empty one.
    #[tokio::test]
    async fn a_named_graph_is_refused_by_a_format_without_them() {
        for syntax in Syntax::value_variants() {
            let default = GraphName::Default;
            let taken = syntax.refuse_graph(&default, &mut NoDocument).await;
            assert!(taken.is_ok());
            let name = Iri::parse_owned("urn:g".to_owned()).unwrap();
            let name = GraphName::Iri(name);
            let refused = syntax.refuse_graph(&name, &mut NoDocument).await;
            if syntax.format().has_named_graphs {
                assert!(refused.is_ok());
                continue;
            }
            let error = refused.unwrap_err();
            assert_eq!(error.exit_code(), ExitCode::Form);
            let expected = format!(
                "the document has the graph <urn:g>, and {syntax} has no \
                 named graphs"
            );
            assert_eq!(error.to_string(), expected);
        }
    }
}
