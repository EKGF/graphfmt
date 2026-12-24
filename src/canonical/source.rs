//! [`TurtleSource`] — the statements of a Turtle document.

use {
    crate::{FormatBudget, FormatError, SourceError},
    iri_namespace::{PrefixBinding, PrefixLabel},
    iri_rfc3987::IriRef,
    rdf_structural_model::{DatasetItem, Triple},
    rdf_turtle_codec::{Comments, TurtleReader},
    tokio::io::AsyncRead,
};

/// Reads the statements of a Turtle document.
pub(super) struct TurtleSource<R>(TurtleReader<R>);

impl<R: AsyncRead + Unpin + Send> TurtleSource<R> {
    pub(super) fn new(
        source: R,
        length: Option<u64>,
        budget: &FormatBudget,
    ) -> Self {
        Self(budget.turtle_reader(source, length))
    }

    pub(super) async fn next(&mut self) -> Result<Option<Triple>, FormatError> {
        loop {
            match self.0.next_item().await {
                Ok(Some(DatasetItem::Quad(quad))) => {
                    return Ok(Some(quad.into_parts().0));
                },
                Ok(Some(_)) => {},
                Ok(None) => return Ok(None),
                Err(error) => {
                    let position = self.0.error_position();
                    let error = SourceError::Turtle(error);
                    return Err(FormatError::Read { error, position });
                },
            }
        }
    }

    pub(super) const fn comments(&self) -> Comments { self.0.comments() }

    /// The prefixes that the document declares.
    pub(super) fn prefixes(&self) -> impl Iterator<Item = PrefixBinding> {
        self.0.prefixes().map(|(label, namespace)| {
            let label = PrefixLabel::try_new(label.to_owned())
                .expect("the reader accepts only prefixes");
            let namespace = IriRef::parse_owned(namespace.to_owned())
                .expect("the reader accepts only IRIs");
            PrefixBinding::new(label, namespace)
        })
    }
}
