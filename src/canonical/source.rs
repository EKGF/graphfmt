//! [`Source`] — the statements of a document.

use {
    super::{Comments, Omissions},
    crate::{FormatBudget, FormatError, SourceError, Syntax},
    iri_namespace::{PrefixBinding, PrefixLabel},
    iri_rfc3987::IriRef,
    rdf_canonical_form::{Comment, DocumentPlace},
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
        comments: Comments,
    ) -> Self {
        let is_kept = comments != Comments::Remove;
        let limit = budget.comment_bytes();
        match syntax {
            Syntax::Turtle => {
                let mut reader = budget.turtle_reader(source, length);
                if is_kept {
                    reader = reader.with_comments(limit);
                }
                Self::Turtle(Box::new(reader))
            },
            Syntax::RdfXml => {
                let config = budget.form_1_reader(length);
                let mut reader = RdfXmlReader::new(source, config);
                if is_kept {
                    reader = reader.with_comments(limit);
                }
                Self::RdfXml(Box::new(reader))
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

    /// The comments that were read since the last call and are to be kept.
    pub(super) fn take_comments(&mut self) -> Vec<(DocumentPlace, Comment)> {
        match self {
            Self::Turtle(reader) => reader.take_comments(),
            Self::RdfXml(reader) => reader.take_comments(),
        }
    }

    /// How many comments are to be kept, and what the new document will not
    /// have.
    pub(super) fn omissions(&self, comments: Comments) -> (u64, Omissions) {
        let omissions = match self {
            Self::Turtle(reader) => {
                let comments = reader.comments();
                Omissions::new(comments.count(), 0, comments.first())
            },
            Self::RdfXml(reader) => Omissions::from(reader.omissions()),
        };
        match (comments, self) {
            (Comments::Remove, _) => (0, omissions),
            (Comments::Keep | Comments::ToNotes, Self::Turtle(_)) => {
                (omissions.comments(), Omissions::default())
            },
            (Comments::Keep | Comments::ToNotes, Self::RdfXml(reader)) => {
                let first = reader.omissions().first_instruction();
                let instructions = omissions.instructions();
                let lost = Omissions::new(0, instructions, first);
                (omissions.comments(), lost)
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
