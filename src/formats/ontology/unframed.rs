//! [`UnframedNames`] — the names that have no frame in their document.

use {
    crate::{
        FormatError,
        prefixes::{FullIris, StandardName},
    },
    futures_util::TryStreamExt,
    iri_rfc3987::Iri,
    owl_canonical_form::{IriRole, OntologyPart, OrderingLimits},
    owl_structural_model::Axiom,
    rdf_structural_model::DocumentPosition,
    sort_governor::{SortSession, SortSpec, SorterHandle},
    std::{collections::HashMap, num::NonZeroU64},
};

/// Where a name is: in its frame, or used at this byte and line. Frames come
/// first.
type Place = Option<(u64, NonZeroU64)>;
/// A name and where it is.
type Row = (String, Place);

/// Finds the names that an ontology uses and has no frame for. A frame can come
/// after the use, and there can be as many names as there are axioms, so they
/// are sorted, on disk when there are many.
///
/// Protégé and other programs with the OWL API do not open a file with such a
/// name, unless an ontology that they import declares it. So nothing is found
/// in a document with imports.
pub(super) struct UnframedNames {
    rows:        SortSession<Row, Row>,
    /// Names that were seen, and whether that was in a frame.
    // bounded: `RECENT` entries.
    recent: HashMap<Iri<String>, bool>,
    has_imports: bool,
}

/// What was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Unframed {
    /// The first name in the document.
    pub(super) first:    Iri<String>,
    pub(super) position: DocumentPosition,
    /// How many names there are.
    pub(super) count:    u64,
}

impl UnframedNames {
    /// What a row takes beside its text.
    const OVERHEAD: usize = 128;
    /// A name that is seen again within this number is not sorted twice.
    const RECENT: usize = 16 * 1024;

    pub(super) async fn open(
        sorter: &SorterHandle,
    ) -> Result<Self, FormatError> {
        let spec = SortSpec::new(0, 0).with_dedup(true).labelled("names");
        Ok(Self {
            rows:        sorter.submit(spec).await?.into_session(true),
            recent:      HashMap::new(),
            has_imports: false,
        })
    }

    /// See a part that starts at `position`.
    pub(super) async fn observe(
        &mut self,
        part: &OntologyPart,
        position: DocumentPosition,
        limits: OrderingLimits,
    ) -> Result<(), FormatError> {
        self.has_imports |= matches!(part, OntologyPart::Import(_));
        // All imports come before the first axiom.
        if self.has_imports {
            return Ok(());
        }
        if let OntologyPart::Axiom(axiom) = part &&
            let Axiom::Declaration { entity, .. } = &**axiom
        {
            return self.add(entity.iri(), None).await;
        }
        // bounded: the IRIs of one part.
        let mut used = Vec::new();
        let full = FullIris::of(part);
        part.iris(limits, |role, iri| {
            let needs_frame =
                matches!(role, IriRole::Term | IriRole::LiteralDatatype);
            if needs_frame && !full.has(role, iri) && !StandardName::is(iri) {
                used.push(iri);
            }
        })?;
        let place = Some((position.byte_offset(), position.line()));
        for iri in used {
            self.add(iri, place).await?;
        }
        Ok(())
    }

    async fn add(
        &mut self,
        iri: &Iri<String>,
        place: Place,
    ) -> Result<(), FormatError> {
        let is_framed = place.is_none();
        match self.recent.get_mut(iri) {
            Some(was_framed) if *was_framed || !is_framed => return Ok(()),
            Some(was_framed) => *was_framed = true,
            None => {
                if self.recent.len() == Self::RECENT {
                    self.recent.clear();
                }
                self.recent.insert(iri.clone(), is_framed);
            },
        }
        let row = (iri.as_str().to_owned(), place);
        let bytes = 2 * iri.as_str().len() + Self::OVERHEAD;
        Ok(self.rows.push_with_size(row.clone(), row, bytes).await?)
    }

    pub(super) async fn finish(
        mut self,
    ) -> Result<Option<Unframed>, FormatError> {
        let mut rows = self.rows.finish().await?;
        let mut first: Option<((u64, NonZeroU64), String)> = None;
        let mut count = 0;
        let mut last = None;
        while !self.has_imports &&
            let Some((name, place)) = rows.try_next().await?
        {
            // The first row of a name tells whether it has a frame.
            if last.as_ref() == Some(&name) {
                continue;
            }
            if let Some(place) = place {
                count += 1;
                if first.as_ref().is_none_or(|(at, _)| place < *at) {
                    first = Some((place, name.clone()));
                }
            }
            last = Some(name);
        }
        rows.close().await?;
        Ok(first.map(|((byte, line), name)| {
            Unframed {
                first: Iri::parse_owned(name).expect("it was an IRI before"),
                position: DocumentPosition::new(byte, line),
                count,
            }
        }))
    }
}
