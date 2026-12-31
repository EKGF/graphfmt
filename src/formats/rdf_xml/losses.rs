//! What an RDF/XML document says and its graph does not have.

use {
    crate::{FormatError, SourceRemark},
    rdf_structural_model::DocumentPosition,
    rdf_xml_codec::{LossKind, LostData, RdfXmlReader},
    std::fmt,
};

/// A part of RDF 1.2 that counts only in a document that says that it is
/// RDF 1.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum VersionedPart {
    /// A property with `rdf:parseType="Triple"`.
    TripleTerm,
    /// A base direction: `its:dir`.
    Direction,
}

impl VersionedPart {
    /// Every one, with its kind.
    const ALL: [(Self, LossKind); 2] = [
        (Self::TripleTerm, LossKind::TripleTerm),
        (Self::Direction, LossKind::Direction),
    ];

    fn of(kind: LossKind) -> Option<Self> {
        let found = Self::ALL.iter().find(|(_, it)| *it == kind);
        found.map(|(part, _)| *part)
    }
}

impl fmt::Display for VersionedPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TripleTerm => "a triple term (`rdf:parseType=\"Triple\"`)",
            Self::Direction => "a base direction (`its:dir`)",
        })
    }
}

/// Asks a reader after each triple what it left out. It refuses what a new
/// version of the document would bring back, and remembers the rest.
#[derive(Default)]
pub(super) struct Losses {
    first: Option<(DocumentPosition, Box<str>)>,
}

impl Losses {
    /// Look at what `reader` left out since the last call.
    pub(super) fn observe<R>(
        &mut self,
        reader: &mut RdfXmlReader<R>,
    ) -> Result<(), FormatError> {
        while let Some(lost) = reader.next_loss() {
            if let Some(part) = VersionedPart::of(lost.kind()) {
                let position = Some(lost.position());
                return Err(FormatError::NeedsVersion { part, position });
            }
            if self.first.is_none() {
                self.first = Some((lost.position(), Self::describe(&lost)));
            }
        }
        if reader.unreported_losses() == 0 {
            return Ok(());
        }
        // The reader keeps no more than some of them, and counts them all.
        match VersionedPart::ALL
            .into_iter()
            .find(|(_, kind)| reader.losses_of(*kind) > 0)
        {
            Some((part, _)) => {
                Err(FormatError::NeedsVersion { part, position: None })
            },
            None => Ok(()),
        }
    }

    /// What to say about what is left out, if anything is.
    pub(super) fn remark<R>(
        &self,
        reader: &RdfXmlReader<R>,
    ) -> Option<SourceRemark> {
        let (first, what) = self.first.clone()?;
        let count = LossKind::ALL.iter().map(|kind| reader.losses_of(*kind));
        Some(SourceRemark::LostAttributes { what, count: count.sum(), first })
    }

    fn describe(lost: &LostData) -> Box<str> {
        let text = lost.text();
        match lost.kind() {
            LossKind::DirectionWithoutLanguage => {
                format!("`its:dir=\"{text}\"` on a text without a language")
            },
            LossKind::LanguageOfTypedLiteral => {
                format!("`xml:lang=\"{text}\"` on a value with a datatype")
            },
            LossKind::ReservedAttribute => format!("`{text}`"),
            _ => lost.to_string(),
        }
        .into()
    }
}
