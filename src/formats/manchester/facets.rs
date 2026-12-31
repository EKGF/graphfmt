//! [`FacetQuotes`] — whether the numbers in facets have quotes.

use {
    crate::SourceRemark,
    owl_manchester_codec::FacetNumber,
    rdf_structural_model::DocumentPosition,
    std::{
        num::NonZeroU64,
        sync::{Arc, Mutex, PoisonError},
    },
};

/// Whether the new document has `xsd:double[>= 5]` and not
/// `xsd:double[>= "5"^^xsd:integer]`.
///
/// The two are the same by the standard, but the OWL API reads a double and an
/// integer. So the document keeps what it has. It has one form for all, because
/// an axiom does not tell which of them it was written with: if any number has
/// no quotes, none has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BareFacetNumbers(pub(super) bool);

/// The numbers in facets of a document, which its reader finds.
#[derive(Debug, Clone, Default)]
pub(super) struct FacetQuotes(Arc<Mutex<Found>>);

#[derive(Debug, Default)]
struct Found {
    is_bare: bool,
    /// Where the first number with quotes is.
    first:   Option<DocumentPosition>,
    /// The first lines with such numbers.
    // bounded: `FacetQuotes::LINES` entries.
    lines: Vec<NonZeroU64>,
    /// The last such line, and how many are not in `lines`.
    last:    Option<NonZeroU64>,
    more:    u64,
}

impl FacetQuotes {
    /// The most lines that a message has.
    const LINES: usize = 20;

    fn with<T>(&self, see: impl FnOnce(&mut Found) -> T) -> T {
        see(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(super) fn add(&self, number: FacetNumber) {
        self.with(|found| {
            if !number.quoted {
                found.is_bare = true;
                return;
            }
            found.first.get_or_insert(number.position);
            let line = number.position.line();
            if found.last.replace(line) == Some(line) {
                return;
            }
            if found.lines.len() < Self::LINES {
                found.lines.push(line);
            } else {
                found.more += 1;
            }
        });
    }

    pub(super) fn bare(&self) -> BareFacetNumbers {
        BareFacetNumbers(self.with(|found| found.is_bare))
    }

    /// What a person should know: some numbers lose their quotes.
    pub(super) fn remark(&self) -> Option<SourceRemark> {
        self.with(|found| {
            let first = found.first.filter(|_| found.is_bare)?;
            Some(SourceRemark::UnquotedFacetNumbers {
                lines: found.lines.clone(),
                more: found.more,
                first,
            })
        })
    }
}
