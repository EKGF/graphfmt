//! [`ManchesterSource`] — reads a document in Manchester syntax.

use {
    super::{error::Unreadable, trailing::Trailing},
    crate::{
        FormatError,
        formats::ontology::{Item, OntologyReader, ShownNames},
    },
    iri_namespace::{NameSyntax, PrefixBinding, PrefixLabel},
    owl_canonical_form::OntologyPart,
    owl_manchester_codec::{
        Comment,
        CommentPlace,
        DocumentEvent,
        ManchesterReader,
    },
    rdf_structural_model::DocumentPosition,
    tokio::io::AsyncRead,
};

/// Reads a document. It knows the prefixes so far, for its messages.
pub(crate) struct ManchesterSource<R> {
    reader:   ManchesterReader<R>,
    names:    ShownNames,
    trailing: Trailing,
}

impl<R: AsyncRead + Unpin + Send> ManchesterSource<R> {
    pub(super) fn new(reader: ManchesterReader<R>) -> Self {
        Self {
            reader,
            names: ShownNames::new(NameSyntax::OwlManchester, []),
            trailing: Trailing::default(),
        }
    }
}

impl<R: AsyncRead + Unpin + Send> OntologyReader for ManchesterSource<R> {
    async fn next(
        &mut self,
    ) -> Result<Option<(Item, DocumentPosition)>, FormatError> {
        let event = self
            .reader
            .next_event()
            .await
            .map_err(|failure| failure.into_error(&mut self.names))?;
        let Some(event) = event else {
            return Ok(None);
        };
        if let DocumentEvent::Prefix { name, namespace } = &event &&
            let Ok(label) = PrefixLabel::try_new(name.clone())
        {
            let prefix = PrefixBinding::new(label, namespace.clone());
            self.names.declare(prefix);
        }
        self.trailing.see(&event);
        let position = self.reader.event_position();
        let position = position.unwrap_or(DocumentPosition::START);
        Ok(Some((Item::from(event), position)))
    }

    fn take_comments(&mut self) -> Vec<(CommentPlace, Comment)> {
        let mut comments = self.reader.take_comments();
        self.trailing.place(&mut comments);
        comments
    }

    fn comments(&self) -> u64 { self.reader.comments().count() }
}

impl From<DocumentEvent> for Item {
    fn from(event: DocumentEvent) -> Self {
        Self::Part(match event {
            DocumentEvent::Prefix { name, namespace } => {
                return Self::Prefix { name, namespace };
            },
            DocumentEvent::End => return Self::End,
            DocumentEvent::Ontology(id) => OntologyPart::Header(id),
            DocumentEvent::Import(iri) => OntologyPart::Import(iri),
            DocumentEvent::OntologyAnnotation(it) => {
                OntologyPart::Annotation(it)
            },
            DocumentEvent::Axiom(axiom) => OntologyPart::Axiom(axiom),
        })
    }
}

impl From<Item> for DocumentEvent {
    fn from(item: Item) -> Self {
        match item {
            Item::Prefix { name, namespace } => {
                Self::Prefix { name, namespace }
            },
            Item::End => Self::End,
            Item::Part(OntologyPart::Header(id)) => Self::Ontology(id),
            Item::Part(OntologyPart::Import(iri)) => Self::Import(iri),
            Item::Part(OntologyPart::Annotation(it)) => {
                Self::OntologyAnnotation(it)
            },
            Item::Part(OntologyPart::Axiom(axiom)) => Self::Axiom(axiom),
        }
    }
}
