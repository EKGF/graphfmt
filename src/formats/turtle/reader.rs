//! Reads Turtle.

use {
    crate::{
        FormatError,
        Omissions,
        SourceError,
        formats::{ReadSettings, Reader},
    },
    iri_namespace::{PrefixBinding, PrefixLabel},
    iri_rfc3987::IriRef,
    rdf_canonical_form::{Comment, DocumentPlace},
    rdf_structural_model::DatasetItem,
    rdf_turtle_codec::{Syntax, TurtleReader},
    tokio::io::AsyncRead,
};

pub(in crate::formats) fn open<R: AsyncRead + Unpin>(
    source: R,
    settings: ReadSettings<'_>,
) -> TurtleReader<R> {
    let ReadSettings { length, budget, .. } = settings;
    let reader = budget.turtle_reader(source, Syntax::Turtle, length);
    if settings.keeps_comments() {
        reader.with_comments(budget.comment_bytes())
    } else {
        reader
    }
}

impl<R: AsyncRead + Unpin + Send> Reader for TurtleReader<R> {
    async fn next(&mut self) -> Result<Option<DatasetItem>, FormatError> {
        self.next_item().await.map_err(|error| {
            FormatError::Read {
                error:    SourceError::Turtle(error),
                position: self.error_position(),
            }
        })
    }

    fn take_comments(&mut self) -> Vec<(DocumentPlace, Comment)> {
        Self::take_comments(self)
    }

    fn omissions(&self) -> Omissions {
        let comments = self.comments();
        Omissions::new(comments.count(), 0, comments.first())
    }

    fn prefixes(&self) -> Vec<PrefixBinding> {
        // bounded: by the reader, to the budget for names.
        Self::prefixes(self)
            .map(|(label, namespace)| {
                let label = PrefixLabel::try_new(label.to_owned())
                    .expect("the reader accepts only prefixes");
                let namespace = IriRef::parse_owned(namespace.to_owned())
                    .expect("the reader accepts only IRIs");
                PrefixBinding::new(label, namespace)
            })
            .collect()
    }
}
