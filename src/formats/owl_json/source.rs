//! [`OwlJsonSource`] — gives the parts of a document one by one.

use {
    super::{codec::OwlJsonSyntax, error::unreadable, shape::Shape},
    crate::{
        FormatError,
        formats::ontology::{Item, OntologyReader, OntologySyntax},
    },
    iri_namespace::PrefixBinding,
    iri_rfc3987::Iri,
    owl_canonical_form::OntologyPart,
    owl_json_codec::{Header, OwlJsonReader},
    owl_structural_model::{Comment, CommentPlace},
    rdf_structural_model::DocumentPosition,
    std::collections::VecDeque,
    tokio::io::AsyncRead,
};

/// Reads a document. The header is one value in the codec, so its parts wait
/// here, and all have the position where it starts.
pub(crate) struct OwlJsonSource<R> {
    reader: OwlJsonReader<R>,
    // bounded: by the header, which the reader limits.
    header: VecDeque<Item>,
    shape:  Shape,
    stage:  Stage,
}

/// What comes next.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Header,
    Axioms,
    Done,
}

impl<R: AsyncRead + Unpin + Send> OwlJsonSource<R> {
    pub(super) fn new(reader: OwlJsonReader<R>) -> Self {
        Self {
            reader,
            header: VecDeque::new(),
            shape: Shape::default(),
            stage: Stage::Header,
        }
    }

    /// The form and the locations, which are known after the first part.
    pub(super) const fn shape(&self) -> &Shape { &self.shape }

    async fn open(&mut self) -> Result<(), FormatError> {
        let header = self.reader.header().await.map_err(unreadable)?;
        self.header = Self::parts(header);
        for entry in header.imports() {
            self.shape.add(entry);
        }
        self.shape.form = self.reader.form().unwrap_or(self.shape.form);
        self.stage = Stage::Axioms;
        Ok(())
    }

    fn parts(header: &Header) -> VecDeque<Item> {
        let prefixes = header.prefixes().as_map().iter();
        let prefixes = prefixes
            .filter(|it| Self::is_declared(it.label().as_str()))
            .map(Self::prefix);
        let imports = header.imports().iter();
        let annotations = header.annotations().iter();
        let parts = [OntologyPart::Header(header.ontology_id().clone())]
            .into_iter()
            .chain(imports.map(|it| OntologyPart::Import(it.iri().clone())))
            .chain(
                annotations
                    .map(|it| OntologyPart::Annotation(Box::new(it.clone()))),
            );
        prefixes.chain(parts.map(Item::Part)).collect()
    }

    /// Whether a document needs a declaration for the prefix. The map has the
    /// others too, always with their own namespaces.
    fn is_declared(label: &str) -> bool {
        OwlJsonSyntax::STANDARD.iter().all(|it| it.label() != label)
    }

    fn prefix(binding: &PrefixBinding) -> Item {
        let namespace = binding.namespace().as_str().to_owned();
        Item::Prefix {
            name:      binding.label().as_str().to_owned(),
            namespace: Iri::parse_owned(namespace)
                .expect("the reader accepts no other namespace"),
        }
    }
}

impl<R: AsyncRead + Unpin + Send> OntologyReader for OwlJsonSource<R> {
    async fn next(
        &mut self,
    ) -> Result<Option<(Item, DocumentPosition)>, FormatError> {
        if self.stage == Stage::Header {
            self.open().await?;
        }
        let item = match self.header.pop_front() {
            Some(item) => item,
            None if self.stage == Stage::Done => return Ok(None),
            None => {
                let entry =
                    self.reader.next_axiom().await.map_err(unreadable)?;
                entry.map_or_else(
                    || {
                        self.stage = Stage::Done;
                        Item::End
                    },
                    |entry| {
                        let axiom = Box::new(entry.into_axiom());
                        Item::Part(OntologyPart::Axiom(axiom))
                    },
                )
            },
        };
        let position = self
            .reader
            .event_position()
            .unwrap_or(DocumentPosition::START);
        Ok(Some((item, position)))
    }

    /// JSON has none.
    fn take_comments(&mut self) -> Vec<(CommentPlace, Comment)> { Vec::new() }

    fn comments(&self) -> u64 { 0 }
}
