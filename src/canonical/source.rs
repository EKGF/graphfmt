//! [`Source`] — the statements of a document.

use {
    crate::{FormatBudget, FormatError, Omissions, SourceError, Syntax},
    iri_namespace::{PrefixBinding, PrefixLabel},
    iri_rfc3987::IriRef,
    rdf_structural_model::{DatasetItem, Triple},
    rdf_turtle_codec::TurtleReader,
    rdf_xml_codec::RdfXmlReader,
    tokio::io::AsyncRead,
};

/// Reads the statements of a document.
pub(super) enum Source<R> {
    Turtle(Box<TurtleReader<R>>),
    RdfXml(Box<RdfXmlReader<R>>),
}

impl<R: AsyncRead + Unpin + Send> Source<R> {
    pub(super) fn new(
        source: R,
        syntax: Syntax,
        length: Option<u64>,
        budget: &FormatBudget,
    ) -> Self {
        match syntax {
            Syntax::Turtle => {
                Self::Turtle(Box::new(budget.turtle_reader(source, length)))
            },
            Syntax::RdfXml => {
                let config = budget.form_1_reader(length);
                Self::RdfXml(Box::new(RdfXmlReader::new(source, config)))
            },
        }
    }

    pub(super) async fn next(&mut self) -> Result<Option<Triple>, FormatError> {
        let (error, position) = match self {
            Self::Turtle(reader) => {
                loop {
                    match reader.next_item().await {
                        Ok(Some(DatasetItem::Quad(quad))) => {
                            return Ok(Some(quad.into_parts().0));
                        },
                        Ok(Some(_)) => {},
                        Ok(None) => return Ok(None),
                        Err(error) => {
                            let position = reader.error_position();
                            break (SourceError::Turtle(error), position);
                        },
                    }
                }
            },
            Self::RdfXml(reader) => {
                match reader.next_triple().await {
                    Ok(triple) => return Ok(triple),
                    Err(error) => {
                        (
                            SourceError::RdfXml(error),
                            reader.error_position(),
                        )
                    },
                }
            },
        };
        Err(FormatError::Read { error, position })
    }

    /// What the document has beside the statements.
    pub(super) const fn omissions(&self) -> Omissions {
        match self {
            Self::Turtle(reader) => {
                let comments = reader.comments();
                Omissions::new(comments.count(), 0, comments.first())
            },
            Self::RdfXml(reader) => {
                let found = reader.omissions();
                let (comments, instructions) =
                    (found.comments(), found.instructions());
                Omissions::new(comments, instructions, found.first())
            },
        }
    }

    /// The prefixes that the document declares.
    pub(super) fn prefixes(&self) -> Vec<PrefixBinding> {
        // bounded: by the reader, to the budget for names.
        match self {
            Self::Turtle(reader) => {
                reader
                    .prefixes()
                    .map(|(label, namespace)| {
                        let label = PrefixLabel::try_new(label.to_owned())
                            .expect("the reader accepts only prefixes");
                        let namespace =
                            IriRef::parse_owned(namespace.to_owned())
                                .expect("the reader accepts only IRIs");
                        PrefixBinding::new(label, namespace)
                    })
                    .collect()
            },
            Self::RdfXml(reader) => {
                reader
                    .declared_prefixes()
                    .map(|(label, namespace)| {
                        PrefixBinding::new(label.clone(), namespace.clone())
                    })
                    .collect()
            },
        }
    }
}
