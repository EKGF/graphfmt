//! [`UnmappedNames`] — the names that a context says nothing about.

use {
    rdf_structural_model::DocumentPosition,
    std::{collections::BTreeMap, fmt},
};

/// The names in a document that its context gives no meaning.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnmappedNames {
    /// The first ones, in the order of the document.
    // bounded: `UnmappedSearch::SHOWN` names, which the reader cuts off.
    shown: Vec<String>,
    count:   usize,
    is_more: bool,
}

/// Collects them.
#[derive(Debug, Default)]
pub(super) struct UnmappedSearch {
    /// Where each is for the first time.
    // bounded: `Self::MOST` names, which the reader cuts off.
    known: BTreeMap<String, Option<DocumentPosition>>,
    is_more: bool,
}

impl UnmappedSearch {
    /// More than a person wants to read.
    const MOST: usize = 1000;
    const SHOWN: usize = 5;

    pub(super) fn add(&mut self, name: &str, place: Option<DocumentPosition>) {
        if let Some(known) = self.known.get_mut(name) {
            if Self::key(place) < Self::key(*known) {
                *known = place;
            }
        } else if self.known.len() < Self::MOST {
            self.known.insert(name.to_owned(), place);
        } else {
            self.is_more = true;
        }
    }

    /// There are names that the reader did not tell.
    pub(super) const fn and_more(&mut self) { self.is_more = true; }

    fn key(place: Option<DocumentPosition>) -> u64 {
        place.map_or(u64::MAX, DocumentPosition::byte_offset)
    }

    /// All of them, and where the first one is.
    pub(super) fn finish(self) -> (UnmappedNames, Option<DocumentPosition>) {
        let count = self.known.len();
        let mut names: Vec<_> = self.known.into_iter().collect();
        names.sort_by_key(|(_, place)| Self::key(*place));
        names.truncate(Self::SHOWN);
        let first = names.first().and_then(|(_, place)| *place);
        let shown = names.into_iter().map(|(name, _)| name).collect();
        (
            UnmappedNames { shown, count, is_more: self.is_more },
            first,
        )
    }
}

impl UnmappedNames {
    /// How many there are, at least.
    #[must_use]
    pub const fn count(&self) -> usize { self.count }
}

impl fmt::Display for UnmappedNames {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rest = self.count - self.shown.len();
        for (at, name) in self.shown.iter().enumerate() {
            let is_last = at + 1 == self.shown.len();
            let before = match at {
                0 => "",
                _ if is_last && rest == 0 && !self.is_more => " and ",
                _ => ", ",
            };
            write!(f, "{before}{name:?}")?;
        }
        match (rest, self.is_more) {
            (0, false) => Ok(()),
            (0, true) => f.write_str(" and others"),
            (rest, false) => write!(f, " and {rest} more"),
            (rest, true) => write!(f, " and more than {rest} others"),
        }
    }
}

#[cfg(test)]
mod tests {
    use {
        super::{DocumentPosition, UnmappedSearch},
        std::num::NonZeroU64,
    };

    #[test]
    fn the_first_names_are_shown_and_the_others_counted() {
        let of = |count: u64| {
            let mut search = UnmappedSearch::default();
            for at in (0..count).rev() {
                let place = DocumentPosition::new(at, NonZeroU64::MIN);
                let later = DocumentPosition::new(at + 9999, NonZeroU64::MIN);
                search.add(&format!("n{at}"), Some(later));
                search.add(&format!("n{at}"), Some(place));
            }
            let (names, first) = search.finish();
            assert!(first.is_some());
            names.to_string()
        };
        assert_eq!(of(1), r#""n0""#);
        assert_eq!(of(2), r#""n0" and "n1""#);
        assert_eq!(of(5), r#""n0", "n1", "n2", "n3" and "n4""#);
        assert_eq!(
            of(7),
            r#""n0", "n1", "n2", "n3", "n4" and 2 more"#
        );
        assert!(of(2000).ends_with("and more than 995 others"));
    }
}
