//! [`Declaration`] — what a document declares about itself: its version, its
//! base or a prefix.

use {
    super::{meaning::Meaning, renames::Renames},
    iri_namespace::PrefixLabel,
    iri_rfc3987::Iri,
    std::cmp::Ordering,
};

/// What a declaration is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Topic {
    Version,
    Base,
    Prefix(PrefixLabel<String>),
}

/// A version, a base or a prefix that a document declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Declaration {
    topic:   Topic,
    /// The IRI with its angle brackets, or the version with its quotes, as it
    /// is written.
    value:   String,
    /// What a prefix or a base stands for. Of a base this is only known if it
    /// is absolute.
    meaning: Option<Meaning>,
}

impl Declaration {
    pub(super) const fn new(
        topic: Topic,
        value: String,
        meaning: Option<Meaning>,
    ) -> Self {
        Self { topic, value, meaning }
    }

    pub(super) const fn topic(&self) -> &Topic { &self.topic }

    pub(super) const fn meaning(&self) -> Option<&Meaning> {
        self.meaning.as_ref()
    }

    pub(super) const fn is_version(&self) -> bool {
        matches!(self.topic, Topic::Version)
    }

    /// Take the new prefix, if there is one.
    pub(super) fn rename(&mut self, renames: &Renames) {
        if let (Topic::Prefix(own), Some(meaning)) =
            (&mut self.topic, &self.meaning) &&
            let Some(label) = renames.get(meaning)
        {
            *own = label.clone();
        }
    }

    /// Whether what it stands for depends on the base.
    pub(super) fn is_relative(&self) -> bool {
        let iri = self.value.trim_start_matches('<').trim_end_matches('>');
        // With an escape in it this can be wrong. Then a declaration stays
        // where it is without need.
        !self.is_version() && Iri::parse(iri).is_err()
    }

    /// Whether both declare the same prefix for the same namespace.
    pub(super) fn repeats(&self, other: &Self) -> bool {
        matches!(self.topic, Topic::Prefix(_)) &&
            self.topic == other.topic &&
            self.meaning == other.meaning
    }

    /// The order at the top of a document: the version, which says how to read
    /// the rest, the base, and then the prefixes.
    pub(super) fn order(&self, other: &Self) -> Ordering {
        match (&self.topic, &other.topic) {
            (Topic::Prefix(one), Topic::Prefix(other)) => {
                one.block_order(other)
            },
            (one, other) => one.rank().cmp(&other.rank()),
        }
    }

    /// The form that every N3 reader knows. Some do not know `PREFIX`.
    pub(super) fn text(&self) -> String {
        match &self.topic {
            Topic::Version => format!("@version {} .", self.value),
            Topic::Base => format!("@base {} .", self.value),
            Topic::Prefix(label) => {
                format!("@prefix {label}: {} .", self.value)
            },
        }
    }
}

impl Topic {
    const fn rank(&self) -> u8 {
        match self {
            Self::Version => 0,
            Self::Base => 1,
            Self::Prefix(_) => 2,
        }
    }
}
