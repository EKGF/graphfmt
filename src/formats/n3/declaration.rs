//! [`Declaration`] — what a document declares about itself: its version, its
//! base or a prefix.

use {
    super::{codes::Codes, meaning::Meaning, renames::Renames, value::Value},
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
#[derive(Debug, Clone)]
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
        // Codes are no part of the grammar of IRIs.
        let value = Value::new(&self.value).decoded();
        let iri = value.trim_start_matches('<').trim_end_matches('>');
        !self.is_version() && Iri::parse(iri).is_err()
    }

    /// Whether both say the same. Characters can be written as codes.
    pub(super) fn says_as(&self, other: &Self) -> bool {
        self.topic == other.topic &&
            self.meaning == other.meaning &&
            Value::new(&self.value).says_as(Value::new(&other.value))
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
        let value = Codes::write(&self.value);
        match &self.topic {
            Topic::Version => format!("@version {value} ."),
            Topic::Base => format!("@base {value} ."),
            Topic::Prefix(label) => format!("@prefix {label}: {value} ."),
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
