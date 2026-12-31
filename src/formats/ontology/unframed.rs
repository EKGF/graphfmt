//! [`UnframedNames`] — the names that have no frame in their document.

use {
    crate::{
        FormatError,
        prefixes::{FullIris, StandardName},
    },
    futures_util::TryStreamExt,
    iri_rfc3987::Iri,
    owl_canonical_form::{IriRole, OntologyPart, OrderingLimits},
    owl_structural_model::{Axiom, EntityKind},
    rdf_structural_model::DocumentPosition,
    sort_governor::{SortSession, SortSpec, SorterHandle},
    std::{collections::HashMap, num::NonZeroU64},
};

/// How a name is there. The first of these that a name has decides, so a row
/// with a frame comes before its other rows.
#[repr(u8)]
#[derive(Clone, Copy)]
enum Sight {
    /// It has a frame.
    Frame,
    /// It has a frame in which the OWL API does not find it.
    HiddenFrame,
    Use,
}

/// A name, a [`Sight`], the kind of a frame, and the byte and line of what is
/// no plain frame.
type Row = (String, u8, u8, Option<(u64, NonZeroU64)>);

/// Finds the names that an ontology uses and has no frame for, and the names
/// that have only a frame in which the OWL API does not find them. A frame can
/// come after the use, and there can be as many names as there are axioms, so
/// they are sorted, on disk when there are many.
///
/// Protégé and other programs with the OWL API do not open a file with such a
/// name, unless an ontology that they import declares it. So nothing is found
/// in a document with imports.
pub(super) struct UnframedNames {
    rows:        SortSession<Row, Row>,
    /// Names that were seen, and what was sorted of them: a bit for each kind
    /// of plain frame, and [`Self::USED`].
    // bounded: `RECENT` entries.
    recent: HashMap<Iri<String>, u8>,
    has_imports: bool,
}

/// What was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Unframed {
    /// Names without any frame.
    pub(super) unframed: Option<FoundNames>,
    /// Names with only a frame that hides them.
    pub(super) hidden:   Option<FoundNames>,
}

/// Names of one sort.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FoundNames {
    /// The first name in the document.
    pub(super) first:    Iri<String>,
    /// The kind of its frame. A name without a frame has none.
    pub(super) kind:     Option<EntityKind>,
    pub(super) position: DocumentPosition,
    /// How many names there are.
    pub(super) count:    u64,
}

/// The names so far, and the first of them.
#[derive(Default)]
struct Tally {
    count: u64,
    first: Option<((u64, NonZeroU64), Option<EntityKind>, String)>,
}

impl Tally {
    fn add(
        &mut self,
        name: &str,
        kind: Option<EntityKind>,
        place: (u64, NonZeroU64),
    ) {
        self.count += 1;
        if self.first.as_ref().is_none_or(|(at, ..)| place < *at) {
            self.first = Some((place, kind, name.to_owned()));
        }
    }

    fn found(self) -> Option<FoundNames> {
        let ((byte, line), kind, name) = self.first?;
        Some(FoundNames {
            first: Iri::parse_owned(name).expect("it was an IRI before"),
            kind,
            position: DocumentPosition::new(byte, line),
            count: self.count,
        })
    }
}

impl UnframedNames {
    /// What a row takes beside its text.
    const OVERHEAD: usize = 128;
    /// A name that is seen again within this number is not sorted twice.
    const RECENT: usize = 16 * 1024;
    /// The bit of a name that is used. The six kinds of frames are before it.
    const USED: u8 = 1 << 6;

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

    /// See a part that starts at `position`. If it `is_hidden`, it is a frame
    /// in which the OWL API does not find the name.
    pub(super) async fn observe(
        &mut self,
        part: &OntologyPart,
        position: DocumentPosition,
        is_hidden: bool,
        limits: OrderingLimits,
    ) -> Result<(), FormatError> {
        self.has_imports |= matches!(part, OntologyPart::Import(_));
        // All imports come before the first axiom.
        if self.has_imports {
            return Ok(());
        }
        let place = (position.byte_offset(), position.line());
        if let OntologyPart::Axiom(axiom) = part &&
            let Axiom::Declaration { entity, annotations } = &**axiom
        {
            let kind = Self::kind(entity.kind());
            if is_hidden {
                let sight = Sight::HiddenFrame;
                self.add(entity.iri(), sight, kind, Some(place)).await?;
            } else if self.is_new(entity.iri(), 1 << kind) {
                self.add(entity.iri(), Sight::Frame, kind, None).await?;
            }
            if annotations.is_empty() {
                return Ok(());
            }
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
        for iri in used {
            if self.is_new(iri, Self::USED) {
                self.add(iri, Sight::Use, 0, Some(place)).await?;
            }
        }
        Ok(())
    }

    /// The number of `kind` in a row.
    const fn kind(kind: EntityKind) -> u8 {
        match kind {
            EntityKind::Class => 0,
            EntityKind::Datatype => 1,
            EntityKind::ObjectProperty => 2,
            EntityKind::DataProperty => 3,
            EntityKind::AnnotationProperty => 4,
            EntityKind::NamedIndividual => 5,
        }
    }

    /// The kind that has this number in a row.
    fn kind_of(number: u8) -> Option<EntityKind> {
        [
            EntityKind::Class,
            EntityKind::Datatype,
            EntityKind::ObjectProperty,
            EntityKind::DataProperty,
            EntityKind::AnnotationProperty,
            EntityKind::NamedIndividual,
        ]
        .into_iter()
        .find(|it| Self::kind(*it) == number)
    }

    /// Whether `bit` of this name says something that is not sorted yet, as
    /// far as that is still known.
    fn is_new(&mut self, iri: &Iri<String>, bit: u8) -> bool {
        if let Some(seen) = self.recent.get_mut(iri) {
            let before = *seen;
            *seen |= bit;
            // A use says nothing new about a name that was seen.
            return bit != Self::USED && before & bit == 0;
        }
        if self.recent.len() == Self::RECENT {
            self.recent.clear();
        }
        self.recent.insert(iri.clone(), bit);
        true
    }

    async fn add(
        &mut self,
        iri: &Iri<String>,
        sight: Sight,
        kind: u8,
        place: Option<(u64, NonZeroU64)>,
    ) -> Result<(), FormatError> {
        let row = (iri.as_str().to_owned(), sight as u8, kind, place);
        let bytes = 2 * iri.as_str().len() + Self::OVERHEAD;
        Ok(self.rows.push_with_size(row.clone(), row, bytes).await?)
    }

    pub(super) async fn finish(mut self) -> Result<Unframed, FormatError> {
        let mut rows = self.rows.finish().await?;
        let mut unframed = Tally::default();
        let mut hidden = Tally::default();
        let mut last = String::new();
        // The kinds of plain frames of the last name, and whether it is
        // counted already.
        let (mut frames, mut is_counted) = (0_u8, false);
        while !self.has_imports &&
            let Some((name, sight, kind, place)) = rows.try_next().await?
        {
            let is_first = name != last;
            if is_first {
                (frames, is_counted) = (0, false);
            }
            match place {
                None => frames |= 1 << kind,
                Some(place) if sight == Sight::HiddenFrame as u8 => {
                    if !is_counted && frames & (1 << kind) == 0 {
                        hidden.add(&name, Self::kind_of(kind), place);
                        is_counted = true;
                    }
                },
                // The first row of a name tells whether it has a frame.
                Some(place) if is_first => unframed.add(&name, None, place),
                Some(_) => {},
            }
            last = name;
        }
        rows.close().await?;
        Ok(Unframed {
            unframed: unframed.found(),
            hidden:   hidden.found(),
        })
    }
}
