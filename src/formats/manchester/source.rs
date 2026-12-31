//! [`ManchesterSource`] — reads a document in Manchester syntax.

use {
    super::{
        error::Unreadable,
        facets::FacetQuotes,
        opening::Opening,
        trailing::Trailing,
        wider::FoundForms,
    },
    crate::{
        FormatError,
        SourceRemark,
        formats::ontology::{Item, OntologyReader, ShownNames},
    },
    iri_namespace::{NameSyntax, PrefixBinding, PrefixLabel},
    owl_canonical_form::OntologyPart,
    owl_manchester_codec::{
        Comment,
        CommentPlace,
        DocumentEvent,
        ManchesterReader,
        ManchesterWriter,
    },
    owl_structural_model::Axiom,
    rdf_structural_model::DocumentPosition,
    tokio::io::{AsyncRead, Sink},
};

/// Reads a document. It knows the prefixes so far, for its messages.
pub(crate) struct ManchesterSource<R> {
    reader:   ManchesterReader<R>,
    names:    ShownNames,
    trailing: Trailing,
    forms:    FoundForms,
    quotes:   FacetQuotes,
    /// Never writes. It tells what the OWL API opens of what it would write.
    writer:   ManchesterWriter<Sink>,
}

impl<R: AsyncRead + Unpin + Send> ManchesterSource<R> {
    /// A source that reads with `reader`, which adds the forms that the
    /// standard does not have to `forms`, and the numbers in facets to
    /// `quotes`. `writer` has the options with which
    /// the new document is written.
    pub(super) fn new(
        reader: ManchesterReader<R>,
        forms: FoundForms,
        quotes: FacetQuotes,
        writer: ManchesterWriter<Sink>,
    ) -> Self {
        Self {
            reader,
            names: ShownNames::new(NameSyntax::OwlManchester, []),
            trailing: Trailing::default(),
            forms,
            quotes,
            writer,
        }
    }

    pub(super) const fn quotes(&self) -> &FacetQuotes { &self.quotes }

    /// Refuse a frame about a class expression that the OWL API does not open
    /// in any order.
    fn check(
        &self,
        axiom: &Axiom,
        position: DocumentPosition,
    ) -> Result<(), FormatError> {
        let opening = Opening(&self.writer);
        if Opening::<Sink>::subject(axiom)
            .is_some_and(|class| opening.arranged(class).is_none())
        {
            let position = self.forms.frame().unwrap_or(position);
            return Err(FormatError::UnopenedFrame { position });
        }
        Ok(())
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
        if let Some((form, position)) = self.forms.refused() {
            return Err(FormatError::WiderForm { form, position });
        }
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
        if let DocumentEvent::Axiom(axiom) = &event {
            self.check(axiom, position)?;
            self.forms.see(axiom, position);
        }
        Ok(Some((Item::from(event), position)))
    }

    fn take_comments(&mut self) -> Vec<(CommentPlace, Comment)> {
        let mut comments = self.reader.take_comments();
        self.trailing.place(&mut comments);
        comments
    }

    fn comments(&self) -> u64 { self.reader.comments().count() }

    fn remarks(&self) -> Vec<SourceRemark> {
        let mut remarks = self.forms.remarks();
        remarks.extend(self.quotes.remark());
        remarks
    }

    fn hides_its_name(&self, part: &OntologyPart) -> bool {
        matches!(part, OntologyPart::Axiom(axiom)
            if matches!(**axiom, Axiom::Declaration { .. }) &&
                !self.writer.opens_in_owl_api(axiom))
    }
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
